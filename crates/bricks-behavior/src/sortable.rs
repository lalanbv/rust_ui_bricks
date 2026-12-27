//! dnd-kit 風格雙感測器可排序拖曳引擎（0GC、碰撞策略與即時預覽位移）。
//!
//! 參考 `clauderic/dnd-kit` 架構：
//! - 同時支援指標感測器（門檻前不觸發拖曳）與鍵盤無障礙感測器（Space 拾起 → 方向鍵移動 → Space 放下／Esc 還原）。
//! - 內建三種 0GC 碰撞偵測策略：`ClosestCenter`、`ClosestCorners`、`PointerWithin`。
//! - 嚴格區分「即時預覽順序（`preview`）」與「已提交順序（`committed`）」，取消時零殘留原子還原。

use bricks_tokens::BricksError;

use crate::overlay::Rect;
use core::sync::atomic::{AtomicUsize, Ordering};

/// <summary>受控排序只把穩定鍵和相對位置交給應用。票號私有，不能由業務鍵偽造。</summary>
#[derive(Debug, PartialEq, Eq)]
pub struct SortProposal {
    serial: usize,
    source: u64,
    target: u64,
    after: bool,
}

impl SortProposal {
    /// <summary>回傳來源鍵、參照鍵及是否插入其後。應用不用猜測移除前後的索引。</summary>
    pub const fn placement(&self) -> (u64, u64, bool) {
        (self.source, self.target, self.after)
    }
}

/// <summary>複製畫面快照時不能同時複製應用回覆的發布權。</summary>
#[derive(Default, Debug)]
struct Pending(Option<(usize, usize, usize)>);

impl Clone for Pending {
    /// <summary>複本留在最後的已提交狀態，仍由原擁有者接收回覆。</summary>
    fn clone(&self) -> Self {
        Self(None)
    }
}

/// <summary>跨視窗只共用唯一號碼，操作和資料均留於各引擎。耗盡時拒發，絕不回繞。</summary>
fn proposal_serial() -> Result<usize, BricksError> {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    let mut id = NEXT.load(Ordering::Relaxed);
    loop {
        let next = id
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("sortable.exhausted"))?;
        match NEXT.compare_exchange_weak(id, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => {
                return Ok(id);
            }
            Err(actual) => {
                id = actual;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SortableSensor {
    Pointer,
    Keyboard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CollisionStrategy {
    ClosestCenter,
    ClosestCorners,
    PointerWithin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AxisLock {
    None,
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SortablePhase {
    Idle,
    Armed,
    Dragging,
    Committed,
    Cancelled,
}

/// <summary>固定容量 0GC 可排序拖曳集合引擎。</summary>
#[derive(Clone, Debug)]
pub struct SortableEngine<const MAX_ITEMS: usize> {
    committed: [u64; MAX_ITEMS],
    preview: [u64; MAX_ITEMS],
    len: usize,
    phase: SortablePhase,
    sensor: Option<SortableSensor>,
    pub strategy: CollisionStrategy,
    pub axis_lock: AxisLock,
    pub require_handle: bool,
    captured_strategy: CollisionStrategy,
    captured_axis: AxisLock,
    pending: Pending,
    active_id: Option<u64>,
    origin_index: usize,
    current_index: usize,
    start_x: i32,
    start_y: i32,
    delta_x: i32,
    delta_y: i32,
    threshold_px: i32,
}

impl<const MAX_ITEMS: usize> Default for SortableEngine<MAX_ITEMS> {
    fn default() -> Self {
        Self::new(CollisionStrategy::ClosestCenter, AxisLock::Vertical, true)
    }
}

impl<const MAX_ITEMS: usize> SortableEngine<MAX_ITEMS> {
    pub const fn new(
        strategy: CollisionStrategy,
        axis_lock: AxisLock,
        require_handle: bool,
    ) -> Self {
        Self {
            committed: [0; MAX_ITEMS],
            preview: [0; MAX_ITEMS],
            len: 0,
            phase: SortablePhase::Idle,
            sensor: None,
            strategy,
            axis_lock,
            require_handle,
            captured_strategy: strategy,
            captured_axis: axis_lock,
            pending: Pending(None),
            active_id: None,
            origin_index: 0,
            current_index: 0,
            start_x: 0,
            start_y: 0,
            delta_x: 0,
            delta_y: 0,
            threshold_px: 6,
        }
    }

    pub const fn phase(&self) -> SortablePhase {
        self.phase
    }

    /// <summary>宿主只可把結束事件交給原本的感測器。</summary>
    pub const fn sensor(&self) -> Option<SortableSensor> {
        self.sensor
    }

    /// <summary>受控放開後指標已釋放，仍可能等候應用確認。</summary>
    pub const fn awaiting_publication(&self) -> bool {
        self.pending.0.is_some()
    }

    pub const fn active_id(&self) -> Option<u64> {
        self.active_id
    }

    pub const fn active_index(&self) -> Option<usize> {
        if self.active_id.is_some() {
            Some(self.current_index)
        } else {
            None
        }
    }

    pub const fn delta(&self) -> (i32, i32) {
        (self.delta_x, self.delta_y)
    }

    pub fn committed_slice(&self) -> &[u64] {
        &self.committed[..self.len]
    }

    pub fn preview_slice(&self) -> &[u64] {
        &self.preview[..self.len]
    }

    /// <summary>只在預覽實際改變順序時繪製，方向取自移除來源前的兩個索引，鍵盤和指標共用。</summary>
    #[cfg(feature = "manipulation")]
    pub fn vertical_indicator(
        &self,
        bounds: crate::DropBounds,
    ) -> Option<crate::IndicatorGeometry> {
        if self.phase != SortablePhase::Dragging || self.current_index == self.origin_index {
            return None;
        }
        bounds.indicator(if self.current_index < self.origin_index {
            crate::DropPosition::Before
        } else {
            crate::DropPosition::After
        })
    }

    /// 發布受控項目識別清單（拒絕重複鍵與超額容量；同步重設預覽陣列）。
    pub fn set_items(&mut self, ids: &[u64]) -> Result<(), BricksError> {
        if ids.len() > MAX_ITEMS {
            return Err(BricksError::quota("sortable.capacity_exceeded"));
        }
        for i in 0..ids.len() {
            for j in (i + 1)..ids.len() {
                if ids[i] == ids[j] {
                    return Err(BricksError::invalid("sortable.duplicate_item_id"));
                }
            }
        }
        self.len = ids.len();
        for (i, &id) in ids.iter().enumerate() {
            self.committed[i] = id;
            self.preview[i] = id;
        }
        self.reset_session(SortablePhase::Idle);
        Ok(())
    }

    /// 指標感測器武裝：若 `require_handle = true` 且非從拖曳把手啟動則拒絕。
    pub fn pointer_arm(
        &mut self,
        item_id: u64,
        from_handle: bool,
        start_x: i32,
        start_y: i32,
        threshold_px: i32,
    ) -> Result<(), BricksError> {
        if self.awaiting_publication()
            || matches!(self.phase, SortablePhase::Armed | SortablePhase::Dragging)
        {
            return Err(BricksError::invalid("sortable.already_active"));
        }
        if self.require_handle && !from_handle {
            return Err(BricksError::invalid("sortable.handle_required"));
        }
        let idx = self.committed[..self.len]
            .iter()
            .position(|&id| id == item_id)
            .ok_or_else(|| BricksError::stale("sortable.unknown_item"))?;
        self.preview[..self.len].copy_from_slice(&self.committed[..self.len]);
        self.phase = SortablePhase::Armed;
        self.sensor = Some(SortableSensor::Pointer);
        self.captured_axis = self.axis_lock;
        self.captured_strategy = self.strategy;
        self.active_id = Some(item_id);
        self.origin_index = idx;
        self.current_index = idx;
        self.start_x = start_x;
        self.start_y = start_y;
        self.delta_x = 0;
        self.delta_y = 0;
        self.threshold_px = threshold_px.max(1);
        Ok(())
    }

    /// 指標移動：先套用軸向鎖定再判定拖曳門檻，全程防溢位並更新 `preview`（不改動 `committed`）。
    pub fn pointer_move(&mut self, x: i32, y: i32, item_rects: &[Rect]) -> Option<usize> {
        if self.sensor != Some(SortableSensor::Pointer) {
            return None;
        }
        let (x, y) = match self.captured_axis {
            AxisLock::None => (x, y),
            AxisLock::Vertical => (self.start_x, y),
            AxisLock::Horizontal => (x, self.start_y),
        };
        let dx = x.saturating_sub(self.start_x);
        let dy = y.saturating_sub(self.start_y);
        if self.phase == SortablePhase::Armed {
            if x.abs_diff(self.start_x).max(y.abs_diff(self.start_y)) <= self.threshold_px as u32 {
                return None;
            }
            self.phase = SortablePhase::Dragging;
        }
        if self.phase != SortablePhase::Dragging {
            return None;
        }
        self.delta_x = dx;
        self.delta_y = dy;

        if item_rects.len() < self.len
            || self.len == 0
            || item_rects[..self.len]
                .iter()
                .any(|r| r.width <= 0 || r.height <= 0)
        {
            self.clear_target();
            return None;
        }
        let origin_rect = item_rects[self.origin_index];
        let dragged_rect = Rect {
            x: origin_rect.x.saturating_add(dx),
            y: origin_rect.y.saturating_add(dy),
            width: origin_rect.width,
            height: origin_rect.height,
        };
        let Some(target) = self.detect_collision(x, y, dragged_rect, &item_rects[..self.len])
        else {
            self.clear_target();
            return None;
        };
        if target != self.current_index {
            self.relocate_preview(self.current_index, target);
            self.current_index = target;
        }
        Some(self.current_index)
    }

    /// 鍵盤感測器拾起（Space / Enter）。
    pub fn keyboard_pickup(&mut self, item_id: u64) -> Result<usize, BricksError> {
        if self.awaiting_publication()
            || matches!(self.phase, SortablePhase::Armed | SortablePhase::Dragging)
        {
            return Err(BricksError::invalid("sortable.already_active"));
        }
        let idx = self.committed[..self.len]
            .iter()
            .position(|&id| id == item_id)
            .ok_or_else(|| BricksError::stale("sortable.unknown_item"))?;
        self.preview[..self.len].copy_from_slice(&self.committed[..self.len]);
        self.phase = SortablePhase::Dragging;
        self.sensor = Some(SortableSensor::Keyboard);
        self.active_id = Some(item_id);
        self.origin_index = idx;
        self.current_index = idx;
        self.delta_x = 0;
        self.delta_y = 0;
        Ok(idx)
    }

    /// 鍵盤方向鍵移動預覽位置（-1 向上／左，+1 向下／右）。
    pub fn keyboard_step(&mut self, delta: isize) -> Option<usize> {
        if self.phase != SortablePhase::Dragging || self.sensor != Some(SortableSensor::Keyboard) {
            return None;
        }
        if self.len == 0 {
            return None;
        }
        let next = self
            .current_index
            .saturating_add_signed(delta)
            .min(self.len - 1);
        if next != self.current_index {
            self.relocate_preview(self.current_index, next);
            self.current_index = next;
        }
        Some(self.current_index)
    }

    /// <summary>移出有效區域只移除候選，保留當次指標擁有權，允許再移回。</summary>
    pub fn clear_target(&mut self) {
        if self.sensor == Some(SortableSensor::Pointer) && self.current_index != self.origin_index {
            self.relocate_preview(self.current_index, self.origin_index);
            self.current_index = self.origin_index;
        }
    }

    /// <summary>未過門檻、返回來源與命中消失一律不發布變更。</summary>
    fn release_changed(&mut self) -> Result<bool, BricksError> {
        if !matches!(self.phase, SortablePhase::Armed | SortablePhase::Dragging) {
            return Err(BricksError::stale("sortable.not_dragging"));
        }
        if self.phase == SortablePhase::Armed || self.current_index == self.origin_index {
            self.cancel();
            return Ok(false);
        }
        Ok(true)
    }

    /// <summary>受控放下時還原原順序，確認前不能拾起第二筆。發票失敗也釋放指標。</summary>
    pub fn propose_drop(&mut self) -> Result<Option<SortProposal>, BricksError> {
        if !self.release_changed()? {
            return Ok(None);
        }
        let (from, to) = (self.origin_index, self.current_index);
        self.preview[..self.len].copy_from_slice(&self.committed[..self.len]);
        self.reset_session(SortablePhase::Idle);
        let serial = proposal_serial()?;
        self.pending = Pending(Some((serial, from, to)));
        Ok(Some(SortProposal {
            serial,
            source: self.committed[from],
            target: self.committed[to],
            after: to > from,
        }))
    }

    /// <summary>只確認仍在等待的原始提議。重複、異窗或清單重新發布前的回覆均無效果。</summary>
    pub fn resolve_drop(
        &mut self,
        proposal: &SortProposal,
        accepted: bool,
    ) -> Result<bool, BricksError> {
        let Some((_, from, to)) = self.pending.0.filter(|p| p.0 == proposal.serial) else {
            return Err(BricksError::stale("sortable.stale_proposal"));
        };
        if accepted {
            self.relocate_preview(from, to);
            self.committed[..self.len].copy_from_slice(&self.preview[..self.len]);
            self.reset_session(SortablePhase::Committed);
        } else {
            self.reset_session(SortablePhase::Cancelled);
        }
        Ok(accepted)
    }

    /// 放下並原子提交預覽順序至 `committed`；若尚未過門檻則視為無變更取消。
    pub fn drop_commit(&mut self) -> Result<bool, BricksError> {
        if !self.release_changed()? {
            return Ok(false);
        }
        self.committed[..self.len].copy_from_slice(&self.preview[..self.len]);
        self.reset_session(SortablePhase::Committed);
        Ok(true)
    }

    /// 取消目前拖曳並原子還原 `preview = committed`（Escape 或視窗失焦）。
    pub fn cancel(&mut self) -> bool {
        if !self.awaiting_publication()
            && !matches!(self.phase, SortablePhase::Armed | SortablePhase::Dragging)
        {
            return false;
        }
        self.preview[..self.len].copy_from_slice(&self.committed[..self.len]);
        self.reset_session(SortablePhase::Cancelled);
        true
    }

    fn reset_session(&mut self, next_phase: SortablePhase) {
        self.pending = Pending(None);
        self.phase = next_phase;
        self.sensor = None;
        self.active_id = None;
        self.origin_index = 0;
        self.current_index = 0;
        self.delta_x = 0;
        self.delta_y = 0;
    }

    fn relocate_preview(&mut self, from: usize, to: usize) {
        if from >= self.len || to >= self.len || from == to {
            return;
        }
        let moved = self.preview[from];
        if from < to {
            for i in from..to {
                self.preview[i] = self.preview[i + 1];
            }
        } else {
            for i in (to..from).rev() {
                self.preview[i + 1] = self.preview[i];
            }
        }
        self.preview[to] = moved;
    }

    fn detect_collision(
        &self,
        pointer_x: i32,
        pointer_y: i32,
        dragged: Rect,
        rects: &[Rect],
    ) -> Option<usize> {
        match self.captured_strategy {
            CollisionStrategy::PointerWithin => rects.iter().position(|r| {
                pointer_x >= r.x
                    && pointer_x.abs_diff(r.x) < r.width as u32
                    && pointer_y >= r.y
                    && pointer_y.abs_diff(r.y) < r.height as u32
            }),
            CollisionStrategy::ClosestCenter => {
                let dcx = i128::from(dragged.x) * 2 + i128::from(dragged.width);
                let dcy = i128::from(dragged.y) * 2 + i128::from(dragged.height);
                let mut best_idx = None;
                let mut best_dist = i128::MAX;
                for (i, r) in rects.iter().enumerate() {
                    let rcx = i128::from(r.x) * 2 + i128::from(r.width);
                    let rcy = i128::from(r.y) * 2 + i128::from(r.height);
                    let dx = dcx - rcx;
                    let dy = dcy - rcy;
                    let dist = dx * dx + dy * dy;
                    if dist < best_dist {
                        best_dist = dist;
                        best_idx = Some(i);
                    }
                }
                best_idx
            }
            CollisionStrategy::ClosestCorners => {
                let mut best_idx = None;
                let mut best_dist = i128::MAX;
                for (i, r) in rects.iter().enumerate() {
                    let dist = corner_dist_sq(dragged.x, dragged.y, r.x, r.y)
                        + corner_dist_sq(dragged.right(), dragged.y, r.right(), r.y)
                        + corner_dist_sq(dragged.x, dragged.bottom(), r.x, r.bottom())
                        + corner_dist_sq(dragged.right(), dragged.bottom(), r.right(), r.bottom());
                    if dist < best_dist {
                        best_dist = dist;
                        best_idx = Some(i);
                    }
                }
                best_idx
            }
        }
    }
}

const fn corner_dist_sq(x1: i32, y1: i32, x2: i32, y2: i32) -> i128 {
    let dx = (x1 as i128) - (x2 as i128);
    let dy = (y1 as i128) - (y2 as i128);
    dx * dx + dy * dy
}
