//! 行動端觸控手勢與載入狀態機（Vant / Ant Design Mobile 原生 Rust 0GC 復刻）。
//!
//! - `PullRefreshEngine`：純整數阻尼下拉重新整理，單一在途守衛與過期 `RequestId` 拒絕。
//! - `SwipeCellEngine<N>`：滑動動作列，支援門檻遲滯與跨列互斥收合（展開 B 自動收合 A）。
//! - `InfiniteScrollEngine`：無限捲動載入，單一在途、失敗需明確重試、`CollectionRevision` 防過期。

#[cfg(any(feature = "pull_refresh", feature = "swipe_cell"))]
use bricks_tokens::BricksError;
#[cfg(feature = "infinite_scroll")]
use bricks_tokens::CollectionRevision;
#[cfg(any(feature = "infinite_scroll", feature = "pull_refresh"))]
use bricks_tokens::RequestId;

/* ==========================================================================
1. PullRefreshEngine（Vant PullRefresh / AntD Mobile PullToRefresh）
========================================================================== */

#[cfg(feature = "pull_refresh")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullRefreshPhase {
    Idle,
    Pulling,
    CanRelease,
    Refreshing(RequestId),
    Complete,
}

#[cfg(feature = "pull_refresh")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PullRefreshEngine {
    pub threshold_px: i32,
    pub max_pull_px: i32,
    pub effective_pull_px: i32,
    pub phase: PullRefreshPhase,
}

#[cfg(feature = "pull_refresh")]
impl PullRefreshEngine {
    pub const fn new(threshold_px: i32, max_pull_px: i32) -> Self {
        let safe_threshold = if threshold_px < 1 { 1 } else { threshold_px };
        // 阻尼公式 d = raw * max / (raw + max) 嚴格小於 max，故 max 必須大於 threshold 才能達到 CanRelease
        let safe_max = if max_pull_px <= safe_threshold {
            safe_threshold.saturating_add(1)
        } else {
            max_pull_px
        };
        Self {
            threshold_px: safe_threshold,
            max_pull_px: safe_max,
            effective_pull_px: 0,
            phase: PullRefreshPhase::Idle,
        }
    }

    /// 指標下拉更新（`at_scroll_top` 為假時讓出給捲動容器，不強搶手勢）。
    /// 使用純整數阻尼：`d_eff = raw * max / (raw + max)`，零浮點計算。
    pub fn on_pull(&mut self, raw_delta_y: i32, at_scroll_top: bool) -> PullRefreshPhase {
        if matches!(self.phase, PullRefreshPhase::Refreshing(_)) {
            return self.phase;
        }
        if !at_scroll_top || raw_delta_y <= 0 {
            self.effective_pull_px = 0;
            self.phase = PullRefreshPhase::Idle;
            return self.phase;
        }
        let max_p = self.max_pull_px.max(1) as i64;
        let raw = raw_delta_y as i64;
        let damped = (raw * max_p) / (raw + max_p);
        self.effective_pull_px = damped as i32;
        self.phase = if self.effective_pull_px >= self.threshold_px {
            PullRefreshPhase::CanRelease
        } else {
            PullRefreshPhase::Pulling
        };
        self.phase
    }

    /// 放開手勢：達門檻時進入單一在途 `Refreshing(req)`，未達門檻彈回 `Idle`。
    pub fn on_release(&mut self, request: RequestId) -> Result<bool, BricksError> {
        match self.phase {
            PullRefreshPhase::CanRelease => {
                self.phase = PullRefreshPhase::Refreshing(request);
                self.effective_pull_px = self.threshold_px;
                Ok(true)
            }
            PullRefreshPhase::Refreshing(_) => Err(BricksError::new(
                bricks_tokens::ErrorKind::ActionBusy,
                "pull_refresh.already_in_flight",
            )),
            _ => {
                self.effective_pull_px = 0;
                self.phase = PullRefreshPhase::Idle;
                Ok(false)
            }
        }
    }

    /// 完成重新整理：嚴格核對 `RequestId`，過期結果零效果。
    pub fn complete(&mut self, request: RequestId) -> bool {
        if self.phase != PullRefreshPhase::Refreshing(request) {
            return false;
        }
        self.phase = PullRefreshPhase::Complete;
        self.effective_pull_px = 0;
        true
    }

    /// 失敗或取消重新整理：僅核對在途 `RequestId`，安全回到 `Idle` 避免永久鎖死。
    pub fn fail_or_cancel(&mut self, request: RequestId) -> bool {
        if self.phase != PullRefreshPhase::Refreshing(request) {
            return false;
        }
        self.phase = PullRefreshPhase::Idle;
        self.effective_pull_px = 0;
        true
    }

    pub fn reset_idle(&mut self) {
        if !matches!(self.phase, PullRefreshPhase::Refreshing(_)) {
            self.phase = PullRefreshPhase::Idle;
            self.effective_pull_px = 0;
        }
    }

    /// 卸載緊急清理：無條件回到 `Idle` 釋放在途狀態。
    pub fn unmount(&mut self) {
        self.phase = PullRefreshPhase::Idle;
        self.effective_pull_px = 0;
    }
}

/* ==========================================================================
2. SwipeCellEngine（Vant SwipeCell / AntD Mobile SwipeAction 互斥展開）
========================================================================== */

#[cfg(feature = "swipe_cell")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeSide {
    Closed,
    LeftOpen,
    RightOpen,
}

#[cfg(feature = "swipe_cell")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwipeCellState {
    pub row_id: u64,
    pub side: SwipeSide,
    pub offset_px: i32,
}

#[cfg(feature = "swipe_cell")]
impl SwipeCellState {
    const EMPTY: Self = Self {
        row_id: 0,
        side: SwipeSide::Closed,
        offset_px: 0,
    };
}

#[cfg(feature = "swipe_cell")]
#[derive(Clone, Debug)]
pub struct SwipeCellEngine<const MAX_CELLS: usize> {
    cells: [SwipeCellState; MAX_CELLS],
    len: usize,
    pub action_width_px: i32,
    pub snap_threshold_px: i32,
    pub rtl: bool,
}

#[cfg(feature = "swipe_cell")]
impl<const MAX_CELLS: usize> SwipeCellEngine<MAX_CELLS> {
    pub const fn new(action_width_px: i32, snap_threshold_px: i32) -> Self {
        let safe_width = if action_width_px < 1 {
            1
        } else {
            action_width_px
        };
        let safe_thresh = if snap_threshold_px < 1 {
            1
        } else {
            snap_threshold_px
        };
        Self {
            cells: [SwipeCellState::EMPTY; MAX_CELLS],
            len: 0,
            action_width_px: safe_width,
            snap_threshold_px: safe_thresh,
            rtl: false,
        }
    }

    pub fn register_row(&mut self, row_id: u64) -> Result<usize, BricksError> {
        if let Some(existing) = self.cells[..self.len]
            .iter()
            .position(|c| c.row_id == row_id)
        {
            return Ok(existing);
        }
        if self.len >= MAX_CELLS {
            return Err(BricksError::quota("swipe_cell.capacity_exceeded"));
        }
        let idx = self.len;
        self.cells[idx] = SwipeCellState {
            row_id,
            side: SwipeSide::Closed,
            offset_px: 0,
        };
        self.len += 1;
        Ok(idx)
    }

    /// 移除指定列並緊縮釋放槽位（防止虛擬列表動態載入耗盡容量）。
    pub fn unregister_row(&mut self, row_id: u64) -> bool {
        let Some(pos) = self.cells[..self.len]
            .iter()
            .position(|c| c.row_id == row_id)
        else {
            return false;
        };
        for i in pos..self.len - 1 {
            self.cells[i] = self.cells[i + 1];
        }
        self.len -= 1;
        self.cells[self.len] = SwipeCellState::EMPTY;
        true
    }

    /// 結束水平拖曳並依遲滯門檻吸附；展開此列時自動收合其他已展開列（支援 RTL 鏡射）。
    pub fn finish_swipe(&mut self, row_id: u64, delta_x: i32) -> Result<SwipeSide, BricksError> {
        let Some(target) = self.cells[..self.len]
            .iter()
            .position(|c| c.row_id == row_id)
        else {
            return Err(BricksError::stale("swipe_cell.unknown_row"));
        };
        let threshold = self.snap_threshold_px.max(1);
        let eff_dx = if self.rtl {
            delta_x.saturating_neg()
        } else {
            delta_x
        };
        let side = if eff_dx >= threshold {
            SwipeSide::LeftOpen
        } else if eff_dx <= -threshold {
            SwipeSide::RightOpen
        } else {
            SwipeSide::Closed
        };
        if side != SwipeSide::Closed {
            for (i, c) in self.cells[..self.len].iter_mut().enumerate() {
                if i != target {
                    c.side = SwipeSide::Closed;
                    c.offset_px = 0;
                }
            }
        }
        self.cells[target].side = side;
        self.cells[target].offset_px = match side {
            SwipeSide::Closed => 0,
            SwipeSide::LeftOpen => self.action_width_px,
            SwipeSide::RightOpen => -self.action_width_px,
        };
        Ok(side)
    }

    pub fn state_of(&self, row_id: u64) -> Option<SwipeCellState> {
        self.cells[..self.len]
            .iter()
            .copied()
            .find(|c| c.row_id == row_id)
    }
}

/* ==========================================================================
3. InfiniteScrollEngine（AntD Mobile InfiniteScroll / Vant List）
========================================================================== */

#[cfg(feature = "infinite_scroll")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfiniteScrollPhase {
    Idle,
    Loading {
        request: RequestId,
        base_revision: CollectionRevision,
    },
    Failed {
        code: &'static str,
    },
    Exhausted,
}

#[cfg(feature = "infinite_scroll")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InfiniteScrollEngine {
    pub phase: InfiniteScrollPhase,
    pub has_more: bool,
}

#[cfg(feature = "infinite_scroll")]
impl Default for InfiniteScrollEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "infinite_scroll")]
impl InfiniteScrollEngine {
    pub const fn new() -> Self {
        Self {
            phase: InfiniteScrollPhase::Idle,
            has_more: true,
        }
    }

    /// 捲動到達底部門檻：只在 `Idle` 且 `has_more` 為真時發起單一請求；失敗態需明確 `retry`。
    pub fn on_reach_threshold(
        &mut self,
        request: RequestId,
        base_revision: CollectionRevision,
    ) -> bool {
        if !self.has_more || self.phase != InfiniteScrollPhase::Idle {
            return false;
        }
        self.phase = InfiniteScrollPhase::Loading {
            request,
            base_revision,
        };
        true
    }

    /// 失敗後明確手動重試（不因捲動抖動自動無限重試）。
    pub fn retry(&mut self, request: RequestId, base_revision: CollectionRevision) -> bool {
        if !matches!(self.phase, InfiniteScrollPhase::Failed { .. }) || !self.has_more {
            return false;
        }
        self.phase = InfiniteScrollPhase::Loading {
            request,
            base_revision,
        };
        true
    }

    /// 結案成功載入：嚴格核對 `RequestId` 與目前集合版次，過期結果零效果。
    /// 若集合版次已變更導致在途載入失效，請呼叫 `invalidate_revision()` 釋放 `Loading` 狀態。
    pub fn complete_success(
        &mut self,
        request: RequestId,
        current_revision: CollectionRevision,
        has_more: bool,
    ) -> bool {
        match self.phase {
            InfiniteScrollPhase::Loading {
                request: r,
                base_revision,
            } if r == request && base_revision == current_revision => {
                self.has_more = has_more;
                self.phase = if has_more {
                    InfiniteScrollPhase::Idle
                } else {
                    InfiniteScrollPhase::Exhausted
                };
                true
            }
            _ => false,
        }
    }

    /// 集合版次推進時主動使在途載入失效並回到 `Idle`，防止等待死鎖。
    pub fn invalidate_revision(&mut self) {
        if matches!(self.phase, InfiniteScrollPhase::Loading { .. }) {
            self.phase = if self.has_more {
                InfiniteScrollPhase::Idle
            } else {
                InfiniteScrollPhase::Exhausted
            };
        }
    }

    /// 重設引擎至初始可載入狀態（例如切換查詢條件或卸載重建）。
    pub fn reset(&mut self, has_more: bool) {
        self.has_more = has_more;
        self.phase = if has_more {
            InfiniteScrollPhase::Idle
        } else {
            InfiniteScrollPhase::Exhausted
        };
    }

    pub fn complete_failure(&mut self, request: RequestId, code: &'static str) -> bool {
        match self.phase {
            InfiniteScrollPhase::Loading { request: r, .. } if r == request => {
                self.phase = InfiniteScrollPhase::Failed { code };
                true
            }
            _ => false,
        }
    }
}
