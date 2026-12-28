//! 五類彈層仲裁器、焦點／捲動鎖引用計數與 12 候選有界定位求解器（INV-37..48）。
//!
//! 整合 MUI（同目標遮罩保護）、Vuetify（三種捲動策略與翻轉上限）、Element Plus（焦點隔離）、
//! Ant Design Mobile（同輸入自我關閉保護）與 TDesign（按識別精確移除而非盲目 pop 頂層）。

// 跨視窗移交使用全域識別。單純定位和彈層規格不需要執行期與原子計數器。
#[cfg(feature = "full")]
pub mod dialog;
#[cfg(feature = "full")]
pub mod geometry;

use bricks_tokens::{
    BricksError, Direction, DismissGeneration, GeometryRevision, IdAllocator, InputId, MountId,
    OpenIncarnation, OverlayId, PointerSerial, ScopeId,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayKind {
    Dialog,
    Drawer,
    Popover,
    Tooltip,
    Menu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modality {
    Modal,
    NonModal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusScope {
    Trap,
    RestoreOnly,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DismissPolicy {
    pub escape: bool,
    pub outside_pointer: bool,
    pub interceptable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollPolicy {
    BlockBackground,
    Reposition,
    CloseOnScroll,
    Ignore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayerClass {
    Popover,
    Menu,
    Drawer,
    Dialog,
    Tooltip,
    Toast,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DismissReason {
    Escape,
    BackdropClick,
    OutsidePointer,
    Programmatic,
    ForceUnmount,
    Back,
    ScrollThreshold,
    Cancel,
}

impl DismissReason {
    /// 僅依賴幾何命中／遮擋的關閉原因會因幾何版次過期而拒收（INV-40）。
    pub const fn is_geometry_dependent(self) -> bool {
        matches!(
            self,
            Self::BackdropClick | Self::OutsidePointer | Self::ScrollThreshold
        )
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Escape => 1,
            Self::BackdropClick => 2,
            Self::OutsidePointer => 3,
            Self::Programmatic => 4,
            Self::ForceUnmount => 5,
            Self::Back => 6,
            Self::ScrollThreshold => 7,
            Self::Cancel => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenOverlayRequest {
    pub overlay_id: OverlayId,
    pub kind: OverlayKind,
    pub source_scope: Option<ScopeId>,
    pub trigger_mount: Option<MountId>,
    pub modality: Modality,
    pub focus_scope: FocusScope,
    pub dismiss: DismissPolicy,
    pub scroll: ScrollPolicy,
    pub layer: LayerClass,
    pub opening_input: Option<InputId>,
    pub geometry_revision: GeometryRevision,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenTicket {
    pub overlay_id: OverlayId,
    pub incarnation: OpenIncarnation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayRecord {
    pub ticket: OpenTicket,
    pub kind: OverlayKind,
    pub source_scope: Option<ScopeId>,
    pub trigger_mount: Option<MountId>,
    pub modality: Modality,
    pub focus_scope: FocusScope,
    pub dismiss: DismissPolicy,
    pub scroll: ScrollPolicy,
    pub layer: LayerClass,
    pub opening_input: Option<InputId>,
    pub geometry_revision: GeometryRevision,
    pub dismiss_generation: DismissGeneration,
    pub close_pending: bool,
    pub backdrop_down_serial: Option<PointerSerial>,
}

/// <summary>保留跨輪回覆與幾何依賴。欄位與公開紀錄分開，舊呼叫端仍可照原結構讀取。</summary>
#[derive(Clone, Copy, Debug, Default)]
struct DecisionState {
    first_sent: bool,
    needs_generation: bool,
    geometric: bool,
}

/// <summary>單一視窗彈層堆疊與輸入仲裁器（固定陣列 0GC，滿載不影響既有讀取與關閉，INV-47）。</summary>
#[derive(Debug)]
pub struct OverlayArbiter<const MAX_OVERLAYS: usize> {
    incarnation_alloc: IdAllocator,
    dismiss_alloc: IdAllocator,
    stack: [Option<OverlayRecord>; MAX_OVERLAYS],
    // 只在定位器掛接時發號。與堆疊並排以維持公開紀錄的欄位相容性。
    anchor_bindings: [u64; MAX_OVERLAYS],
    decisions: [DecisionState; MAX_OVERLAYS],
    len: usize,
    scroll_lock_count: u32,
    last_escape: Option<InputId>,
}

impl<const MAX_OVERLAYS: usize> OverlayArbiter<MAX_OVERLAYS> {
    pub const fn new() -> Self {
        Self {
            incarnation_alloc: IdAllocator::new(),
            dismiss_alloc: IdAllocator::new(),
            stack: [None; MAX_OVERLAYS],
            anchor_bindings: [0; MAX_OVERLAYS],
            decisions: [DecisionState {
                first_sent: false,
                needs_generation: false,
                geometric: false,
            }; MAX_OVERLAYS],
            len: 0,
            scroll_lock_count: 0,
            last_escape: None,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn scroll_lock_count(&self) -> u32 {
        self.scroll_lock_count
    }

    pub fn top(&self) -> Option<&OverlayRecord> {
        if self.len == 0 {
            None
        } else {
            self.stack[self.len - 1].as_ref()
        }
    }

    pub fn get(&self, id: OverlayId) -> Option<&OverlayRecord> {
        self.stack[..self.len]
            .iter()
            .flatten()
            .find(|r| r.ticket.overlay_id == id)
    }

    /// 開啟彈層並配發唯一 `OpenIncarnation`：禁止重複 `OverlayId`（INV-37、INV-38）。
    pub fn open(&mut self, req: OpenOverlayRequest) -> Result<OpenTicket, BricksError> {
        if self.get(req.overlay_id).is_some() {
            return Err(BricksError::invalid("overlay.duplicate_id"));
        }
        if self.len >= MAX_OVERLAYS {
            return Err(BricksError::quota("overlay.stack_full"));
        }
        let record = self.make_record(req)?;
        self.activate_record(record);
        Ok(record.ticket)
    }

    /// <summary>預留開啟世代及首次關閉編號。量測完成前不進入互動堆疊。</summary>
    fn make_record(&mut self, req: OpenOverlayRequest) -> Result<OverlayRecord, BricksError> {
        if !req.overlay_id.is_valid()
            || !req.geometry_revision.is_valid()
            || req.trigger_mount.is_some_and(|id| !id.is_valid())
            || req.source_scope.is_some_and(|id| !id.is_valid())
            || req.opening_input.is_some_and(|id| !id.is_valid())
        {
            return Err(BricksError::invalid("overlay.identity"));
        }
        let incarnation = OpenIncarnation::from_raw(self.incarnation_alloc.next_raw()?)
            .ok_or_else(|| BricksError::quota("overlay.incarnation_exhausted"))?;
        let dismiss_gen = DismissGeneration::from_raw(self.dismiss_alloc.next_raw()?)
            .ok_or_else(|| BricksError::quota("overlay.dismiss_gen_exhausted"))?;
        let ticket = OpenTicket {
            overlay_id: req.overlay_id,
            incarnation,
        };
        Ok(OverlayRecord {
            ticket,
            kind: req.kind,
            source_scope: req.source_scope,
            trigger_mount: req.trigger_mount,
            modality: req.modality,
            focus_scope: req.focus_scope,
            dismiss: req.dismiss,
            scroll: req.scroll,
            layer: req.layer,
            opening_input: req.opening_input,
            geometry_revision: req.geometry_revision,
            dismiss_generation: dismiss_gen,
            close_pending: false,
            backdrop_down_serial: None,
        })
    }

    /// <summary>呼叫端已預留堆疊容量。互動就緒才取得捲動鎖。</summary>
    fn activate_record(&mut self, record: OverlayRecord) {
        if record.modality == Modality::Modal {
            // 上層接手時終止原先的背景手勢，不讓舊放開穿透新模態的整個壽命。
            for active in self.stack[..self.len].iter_mut().flatten() {
                active.backdrop_down_serial = None;
            }
        }
        self.stack[self.len] = Some(record);
        self.len += 1;
        if record.scroll == ScrollPolicy::BlockBackground {
            self.scroll_lock_count = self.scroll_lock_count.saturating_add(1);
        }
    }

    /// 記錄遮罩按下指標序號（MUI / Element Plus 同目標按下＋放開保護）。
    pub fn record_backdrop_down(&mut self, ticket: OpenTicket, serial: PointerSerial) -> bool {
        let Some(index) = self.find_index(ticket) else {
            return false;
        };
        // 下層不能在遮蔽或等待攔截決定時預先取得下一次放開的資格。
        if !serial.is_valid() || self.blocked_by_higher_modal(index) {
            return false;
        }
        let Some(rec) = self.stack[index].as_mut() else {
            return false;
        };
        if rec.close_pending {
            return false;
        }
        rec.backdrop_down_serial = Some(serial);
        true
    }

    /// 推進單一彈層的幾何版次（純換色不應呼叫本方法）。
    pub fn advance_geometry(&mut self, ticket: OpenTicket, next_rev: GeometryRevision) -> bool {
        let Some(idx) = self.find_index(ticket) else {
            return false;
        };
        let Some(rec) = self.stack[idx].as_mut() else {
            return false;
        };
        if !next_rev.is_valid() || next_rev <= rec.geometry_revision {
            return false;
        }
        rec.backdrop_down_serial = None;
        // 依賴命中區的判斷不能跨重排。退出和明確命令仍可等待原應用回覆。
        if self.decisions[idx].geometric {
            rec.close_pending = false;
        }
        rec.geometry_revision = next_rev;
        true
    }

    /// 查詢最頂層彈層之焦點範圍與觸發掛載（供 FocusManager 執行焦點陷阱與關閉還原）。
    pub fn topmost_focus_scope(
        &self,
    ) -> Option<(OpenTicket, FocusScope, Option<MountId>, Modality)> {
        // 純提示可接走退出鍵，但不得遮蔽父模態的焦點限制。模態本身是不可穿透的邊界。
        self.stack[..self.len]
            .iter()
            .rev()
            .flatten()
            .find(|r| r.modality == Modality::Modal || r.focus_scope != FocusScope::None)
            .map(|r| (r.ticket, r.focus_scope, r.trigger_mount, r.modality))
    }

    /// 判斷背景頁面對互動是否應視為惰性（存在任何作用中 `Modality::Modal` 彈層）。
    pub fn has_modal_barrier(&self) -> bool {
        self.stack[..self.len]
            .iter()
            .flatten()
            .any(|r| r.modality == Modality::Modal)
    }

    /// 判斷索引為 `idx` 的彈層是否被其上方之 `Modality::Modal` 屏障阻擋。
    fn blocked_by_higher_modal(&self, idx: usize) -> bool {
        self.stack[(idx + 1)..self.len]
            .iter()
            .flatten()
            .any(|r| r.modality == Modality::Modal)
    }

    /// <summary>已確認的背景捲動套用捲動政策。可攔截者只進入等待，不跳過應用回覆。回報實際移除與需要重排的數量。</summary>
    pub fn on_scroll(&mut self) -> (usize, usize) {
        let mut closed = 0usize;
        let mut reposition = 0usize;
        let mut i = 0;
        while i < self.len {
            match self.stack[i].map(|r| r.scroll) {
                Some(ScrollPolicy::CloseOnScroll) => {
                    let Some(record) = self.stack[i] else {
                        break;
                    };
                    if record.close_pending || record.dismiss.interceptable {
                        if !record.close_pending && !self.blocked_by_higher_modal(i) {
                            // 舊入口沒有錯誤通道。取號用盡仍保留互動及既有的清理資格。
                            let _ = self.pending(i, true);
                        }
                        i += 1;
                        continue;
                    }
                    self.remove_at(i);
                    closed += 1;
                }
                Some(ScrollPolicy::Reposition) => {
                    reposition += 1;
                    i += 1;
                }
                _ => {
                    i += 1;
                }
            }
        }
        (closed, reposition)
    }

    /// 請求關閉彈層：
    /// - 拒絕舊世代 `OpenIncarnation`（INV-37）
    /// - 若上方存在 `Modality::Modal` 屏障，阻擋下層彈層的使用者關閉輸入，程式關閉與強制卸載仍可執行
    /// - 退出鍵應交付視窗內遞增的輸入識別，含等待攔截也只受理一次。缺少識別時由宿主負責停止傳遞。
    /// - 拒絕與開啟同一個 `InputId` 的自我關閉（INV-39）
    /// - 驗證遮罩點擊的 `PointerSerial` 一致性
    /// - 幾何過期僅阻擋幾何依賴關閉，不丟棄 Escape／強制關閉（INV-40）
    /// - 可攔截關閉時推進 `DismissGeneration` 防過期決定重放
    /// - 精確移除目標 `OverlayId` 並成對釋放捲動鎖（INV-38、INV-43）
    pub fn request_dismiss(
        &mut self,
        ticket: OpenTicket,
        reason: DismissReason,
        input_id: Option<InputId>,
        pointer_serial: Option<PointerSerial>,
        observed_geometry: GeometryRevision,
        composing: bool,
    ) -> Result<bool, BricksError> {
        if !self.prepare_dismiss(
            ticket,
            reason,
            input_id,
            pointer_serial,
            observed_geometry,
            composing,
        )? {
            return Ok(false);
        }
        if let Some(idx) = self.find_index(ticket) {
            self.remove_at(idx);
            return Ok(true);
        }
        Ok(false)
    }

    /// <summary>同步與分階段關閉共用輸入仲裁。是否保留鎖到焦點交接，由擁有者決定。</summary>
    fn prepare_dismiss(
        &mut self,
        ticket: OpenTicket,
        reason: DismissReason,
        input_id: Option<InputId>,
        pointer_serial: Option<PointerSerial>,
        observed_geometry: GeometryRevision,
        composing: bool,
    ) -> Result<bool, BricksError> {
        let Some(idx) = self.find_index(ticket) else {
            return Ok(false);
        };

        // 強制卸載不受任何攔截、模態屏障、組字或幾何版次阻擋
        if reason == DismissReason::ForceUnmount {
            return Ok(true);
        }

        // 放開會終結該次指標捕捉。即使稍後因上層遮蔽、同一輸入或舊幾何拒絕，也不能重用它。
        let down_serial = if reason == DismissReason::BackdropClick {
            self.stack[idx]
                .as_mut()
                // 舊版面的另一個指標可能在新按下之後才放開，只消耗同一捕捉。
                .filter(|record| record.backdrop_down_serial == pointer_serial)
                .and_then(|record| record.backdrop_down_serial.take())
        } else {
            None
        };

        // 上方存在模態彈層時，阻擋針對底層彈層的使用者關閉輸入
        if reason != DismissReason::Programmatic && self.blocked_by_higher_modal(idx) {
            return Ok(false);
        }

        let Some(rec) = self.stack[idx].as_mut() else {
            return Ok(false);
        };

        // 中文組字期間的 Escape 交給輸入法，不視為關閉彈層
        // 先確認最上層資格。提示退出後仍須攔住同一次按鍵向父層冒泡。
        let exit_key = matches!(
            reason,
            DismissReason::Escape | DismissReason::Back | DismissReason::Cancel
        );
        if exit_key
            && (composing
                || idx + 1 != self.len
                || input_id.is_some_and(|id| {
                    !id.is_valid() || self.last_escape.is_some_and(|last| id.raw() <= last.raw())
                }))
        {
            return Ok(false);
        }

        // 同一個開啟輸入不得自我關閉（INV-39）
        if input_id.is_some_and(|id| !id.is_valid())
            || (input_id.is_some() && rec.opening_input == input_id)
        {
            return Ok(false);
        }

        // 檢查政策資格
        match reason {
            DismissReason::Back if input_id.is_none() => return Ok(false),
            DismissReason::ScrollThreshold if rec.scroll != ScrollPolicy::CloseOnScroll => {
                return Ok(false);
            }
            DismissReason::Escape if !rec.dismiss.escape => return Ok(false),
            DismissReason::BackdropClick | DismissReason::OutsidePointer
                if !rec.dismiss.outside_pointer =>
            {
                return Ok(false);
            }
            _ => {}
        }

        // 幾何過期僅阻擋幾何依賴關閉（INV-40）
        if reason.is_geometry_dependent() && observed_geometry != rec.geometry_revision {
            return Ok(false);
        }

        // 遮罩點擊必須按下與放開同一 PointerSerial
        if reason == DismissReason::BackdropClick {
            match (down_serial, pointer_serial) {
                (Some(down), Some(up)) if down.is_valid() && down == up => {}
                _ => return Ok(false),
            }
        }

        if rec.close_pending {
            return Ok(false);
        }

        // 配額耗盡尚未受理，不先消費輸入。進入攔截時就要消費，否則延後批准會穿透父層。
        let pending = rec.dismiss.interceptable && reason != DismissReason::Programmatic;
        if pending {
            self.pending(idx, reason.is_geometry_dependent())?;
        }
        if exit_key && input_id.is_some() {
            self.last_escape = input_id;
        }
        Ok(!pending)
    }

    /// <summary>在唯一的判斷槽登記一次關閉。從第二次起，缺少判斷世代的回覆無法確定來源。</summary>
    fn pending(&mut self, idx: usize, geometric: bool) -> Result<(), BricksError> {
        let rec = self.stack[idx]
            .as_mut()
            .ok_or_else(|| BricksError::stale("overlay.closed"))?;
        if rec.close_pending {
            return Err(BricksError::action_busy("overlay.pending"));
        }
        let next = self.dismiss_alloc.next_id::<DismissGeneration>()?;
        let state = &mut self.decisions[idx];
        state.needs_generation = state.first_sent;
        state.first_sent = true;
        state.geometric = geometric;
        rec.backdrop_down_serial = None;
        rec.dismiss_generation = next;
        rec.close_pending = true;
        Ok(())
    }

    /// 應用回覆可攔截關閉的決定（核對最新 `DismissGeneration` 防跨輪重放，INV-39）。
    pub fn resolve_pending_dismiss_checked(
        &mut self,
        ticket: OpenTicket,
        dismiss_generation: DismissGeneration,
        allow: bool,
    ) -> bool {
        let Some(idx) = self.find_index(ticket) else {
            return false;
        };
        let Some(rec) = self.stack[idx].as_mut() else {
            return false;
        };
        if !rec.close_pending || rec.dismiss_generation != dismiss_generation {
            return false;
        }
        if allow {
            self.remove_at(idx);
        } else {
            rec.close_pending = false;
        }
        true
    }

    /// <summary>相容首次關閉決定（允許或拒絕），重複回覆零效果（INV-39）。重試必須交回帶世代的原判斷。</summary>
    pub fn resolve_pending_dismiss(&mut self, ticket: OpenTicket, allow: bool) -> bool {
        let Some(idx) = self.find_index(ticket) else {
            return false;
        };
        if self.decisions[idx].needs_generation {
            return false;
        }
        let Some(rec) = self.stack[idx].as_mut() else {
            return false;
        };
        if !rec.close_pending {
            return false;
        }
        if allow {
            self.remove_at(idx);
        } else {
            rec.close_pending = false;
        }
        true
    }

    /// 來源作用域卸載時同步清理所有歸屬該作用域的彈層並成對釋放捲動鎖（INV-43、INV-44）。
    pub fn close_by_scope(&mut self, scope: ScopeId) -> usize {
        let mut removed = 0;
        let mut i = 0;
        while i < self.len {
            let matches_scope = self.stack[i].is_some_and(|r| r.source_scope == Some(scope));
            if matches_scope {
                self.remove_at(i);
                removed += 1;
            } else {
                i += 1;
            }
        }
        removed
    }

    fn find_index(&self, ticket: OpenTicket) -> Option<usize> {
        self.stack[..self.len]
            .iter()
            .position(|slot| matches!(slot, Some(r) if r.ticket == ticket))
    }

    /// <summary>僅完整執行期的對話框交接需改寫彈層紀錄，按需引用的定位與仲裁不需要此入口。</summary>
    #[cfg(feature = "full")]
    fn find_mut(&mut self, ticket: OpenTicket) -> Option<&mut OverlayRecord> {
        let idx = self.find_index(ticket)?;
        self.stack[idx].as_mut()
    }

    fn remove_at(&mut self, idx: usize) {
        if self.stack[idx].is_some_and(|removed| removed.scroll == ScrollPolicy::BlockBackground) {
            self.scroll_lock_count = self.scroll_lock_count.saturating_sub(1);
        }
        for i in idx..self.len.saturating_sub(1) {
            self.stack[i] = self.stack[i + 1];
            self.anchor_bindings[i] = self.anchor_bindings[i + 1];
            self.decisions[i] = self.decisions[i + 1];
        }
        self.len = self.len.saturating_sub(1);
        self.stack[self.len] = None;
        self.anchor_bindings[self.len] = 0;
        self.decisions[self.len] = DecisionState::default();
    }
}

impl<const MAX_OVERLAYS: usize> Default for OverlayArbiter<MAX_OVERLAYS> {
    fn default() -> Self {
        Self::new()
    }
}

/* ---------- 十二候選有界確定性定位求解器（INV-41，0GC） ---------- */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn right(self) -> i32 {
        self.x.saturating_add(self.width)
    }

    pub const fn bottom(self) -> i32 {
        self.y.saturating_add(self.height)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    BottomStart,
    BottomCenter,
    BottomEnd,
    TopStart,
    TopCenter,
    TopEnd,
    RightStart,
    RightCenter,
    RightEnd,
    LeftStart,
    LeftCenter,
    LeftEnd,
}

impl Placement {
    /// 固定十二個基本候選方位，確保求解工作量恆為常數 O(1)。
    pub const ALL_TWELVE: [Self; 12] = [
        Self::BottomStart,
        Self::BottomCenter,
        Self::BottomEnd,
        Self::TopStart,
        Self::TopCenter,
        Self::TopEnd,
        Self::RightStart,
        Self::RightCenter,
        Self::RightEnd,
        Self::LeftStart,
        Self::LeftCenter,
        Self::LeftEnd,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacementCandidate {
    pub placement: Placement,
    pub rect: Rect,
    pub overflow_area: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PositionInput {
    pub geometry_revision: GeometryRevision,
    pub anchor: Rect,
    pub viewport: Rect,
    pub content_width: i32,
    pub content_height: i32,
    pub offset: i32,
    pub preferred: Placement,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PositionPlan {
    pub geometry_revision: GeometryRevision,
    pub placement: Placement,
    pub rect: Rect,
    pub fits_without_overflow: bool,
}

/// <summary>評估 12 個基本候選方位並選出溢出面積最小者；優先保留偏好方位（0GC）。</summary>
pub fn solve_placement(input: PositionInput) -> PositionPlan {
    let best = select_candidate(input, 0, true, true, Direction::Ltr, None);
    // 若十二候選皆有輕微溢出，平移約束進可視視口（不改變錨點）
    let clamped = clamp_to_viewport(best.rect, input.viewport);
    PositionPlan {
        geometry_revision: input.geometry_revision,
        placement: best.placement,
        rect: clamped,
        fits_without_overflow: best.overflow_area == 0
            && input.geometry_revision.is_valid()
            && input.content_width > 0
            && input.content_height > 0
            && input.anchor.width > 0
            && input.anchor.height > 0,
    }
}

impl Placement {
    /// <summary>只有水平的起始與結束對齊受閱讀方向影響。面板所在的實際邊及垂直起始點保持不變。</summary>
    pub const fn physical(self, direction: Direction) -> Self {
        if matches!(direction, Direction::Ltr) {
            return self;
        }
        match self {
            Self::BottomStart => Self::BottomEnd,
            Self::BottomEnd => Self::BottomStart,
            Self::TopStart => Self::TopEnd,
            Self::TopEnd => Self::TopStart,
            _ => self,
        }
    }
}

/// <summary>每個方向只評一次。比較平移後的可見面積，同分依偏好、鏡像、移動距離、前次實際方向與固定目錄決定。</summary>
fn select_candidate(
    input: PositionInput,
    cross: i32,
    flip: bool,
    shift: bool,
    direction: Direction,
    previous: Option<Placement>,
) -> PlacementCandidate {
    let preferred = input.preferred.physical(direction);
    let opposite = preferred.flip_opposite();
    let (mut best, _) = evaluate_candidate(input, preferred, cross, shift);
    if !flip || best.overflow_area == 0 {
        return best;
    }
    let (mirror, _) = evaluate_candidate(input, opposite, cross, shift);
    if mirror.overflow_area < best.overflow_area {
        best = mirror;
        if best.overflow_area == 0 {
            return best;
        }
    }
    // 偏好及鏡像在面積相同時優先。其他候選先比較沿交叉軸實際平移了多少。
    let mut score = (best.overflow_area, 0, 0, false);
    for logical in Placement::ALL_TWELVE {
        let placement = logical.physical(direction);
        if placement == preferred || placement == opposite {
            continue;
        }
        let (candidate, cost) = evaluate_candidate(input, placement, cross, shift);
        let rank = (
            candidate.overflow_area,
            1,
            cost,
            previous != Some(placement),
        );
        if rank < score {
            best = candidate;
            score = rank;
        }
    }
    best
}

/// <summary>保留平移前的矩形供宿主判斷是否移位。包含外距的座標及面積比較都先以寬整數運算。</summary>
fn evaluate_candidate(
    input: PositionInput,
    placement: Placement,
    cross: i32,
    shift: bool,
) -> (PlacementCandidate, i64) {
    let a = input.anchor;
    let vp = input.viewport;
    let w = i64::from(input.content_width.max(0));
    let h = i64::from(input.content_height.max(0));
    let gap = i64::from(input.offset);
    let x = i64::from(a.x);
    let y = i64::from(a.y);
    let aw = i64::from(a.width);
    let ah = i64::from(a.height);
    let vertical = matches!(placement.side(), FloatingSide::Top | FloatingSide::Bottom);
    let delta = if vertical { aw - w } else { ah - h };
    let align = i64::from(cross)
        + match placement {
            Placement::BottomStart
            | Placement::TopStart
            | Placement::LeftStart
            | Placement::RightStart => 0,
            Placement::BottomCenter
            | Placement::TopCenter
            | Placement::LeftCenter
            | Placement::RightCenter => delta / 2,
            _ => delta,
        };
    let (raw_x, raw_y) = match placement.side() {
        FloatingSide::Top => (x + align, y - h - gap),
        FloatingSide::Bottom => (x + align, y + ah + gap),
        FloatingSide::Left => (x - w - gap, y + align),
        FloatingSide::Right => (x + aw + gap, y + align),
    };
    // 視口與錨點可分居有號座標的兩端，以較寬的差值比較候選，最後才縮回宿主座標。
    let left = i64::from(vp.x);
    let top = i64::from(vp.y);
    let right = i64::from(vp.right());
    let bottom = i64::from(vp.bottom());
    let (mut px, mut py) = (raw_x, raw_y);
    // 當啟用 shift 時，flip 優先解決主軸溢出（保留使用者偏好之對齊方向，交由 shift 平移橫軸）
    if shift {
        if vertical {
            px = px.clamp(left, (right - w).max(left));
        } else {
            py = py.clamp(top, (bottom - h).max(top));
        }
    }
    // 以調整 cross_axis 後的矩形重算相對於 safe_vp 的溢出面積
    let visible_width = ((px + w).min(right) - px.max(left)).max(0);
    let visible_height = ((py + h).min(bottom) - py.max(top)).max(0);
    let narrow = |v: i64| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    (
        PlacementCandidate {
            placement,
            rect: Rect {
                x: narrow(raw_x),
                y: narrow(raw_y),
                width: w as i32,
                height: h as i32,
            },
            overflow_area: w * h - visible_width * visible_height,
        },
        (raw_x - px).abs() + (raw_y - py).abs(),
    )
}

/// <summary>保留舊介面的受限矩形。若連主軸也不足，呼叫端仍須核對可用寬高，決定縮小或行內回退。</summary>
fn clamp_to_viewport(rect: Rect, vp: Rect) -> Rect {
    let vp_w = vp.width.max(0);
    let vp_h = vp.height.max(0);
    let clamped_w = rect.width.max(0).min(vp_w);
    let clamped_h = rect.height.max(0).min(vp_h);
    let max_x = vp.right().saturating_sub(clamped_w).max(vp.x);
    let max_y = vp.bottom().saturating_sub(clamped_h).max(vp.y);
    Rect {
        x: rect.x.clamp(vp.x, max_x),
        y: rect.y.clamp(vp.y, max_y),
        width: clamped_w,
        height: clamped_h,
    }
}

/* ---------- Floating UI 風格中介軟體管線（offset / flip / shift / arrow / size / hide，0GC） ---------- */

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloatingSide {
    Top,
    Bottom,
    Left,
    Right,
}

impl Placement {
    pub const fn side(self) -> FloatingSide {
        match self {
            Self::TopStart | Self::TopCenter | Self::TopEnd => FloatingSide::Top,
            Self::BottomStart | Self::BottomCenter | Self::BottomEnd => FloatingSide::Bottom,
            Self::LeftStart | Self::LeftCenter | Self::LeftEnd => FloatingSide::Left,
            Self::RightStart | Self::RightCenter | Self::RightEnd => FloatingSide::Right,
        }
    }

    pub const fn flip_opposite(self) -> Self {
        match self {
            Self::BottomStart => Self::TopStart,
            Self::BottomCenter => Self::TopCenter,
            Self::BottomEnd => Self::TopEnd,
            Self::TopStart => Self::BottomStart,
            Self::TopCenter => Self::BottomCenter,
            Self::TopEnd => Self::BottomEnd,
            Self::RightStart => Self::LeftStart,
            Self::RightCenter => Self::LeftCenter,
            Self::RightEnd => Self::LeftEnd,
            Self::LeftStart => Self::RightStart,
            Self::LeftCenter => Self::RightCenter,
            Self::LeftEnd => Self::RightEnd,
        }
    }
}

/// <summary>箭頭指示器相對於浮動面板的精確座標與偏移（對應 Floating UI `arrow` 中介軟體）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrowPlan {
    pub attached_side: FloatingSide,
    pub offset_px: i32,
    pub center_offset_px: i32,
}

/// <summary>錨點或浮動層超出可視區狀態（對應 Floating UI `hide` 中介軟體）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HideStatus {
    pub reference_hidden: bool,
    pub escaped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloatingMiddlewareInput {
    pub geometry_revision: GeometryRevision,
    pub anchor: Rect,
    pub viewport: Rect,
    pub content_width: i32,
    pub content_height: i32,
    pub main_axis_offset: i32,
    pub cross_axis_offset: i32,
    pub viewport_padding: i32,
    pub arrow_size: i32,
    pub arrow_padding: i32,
    pub preferred: Placement,
    pub enable_flip: bool,
    pub enable_shift: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloatingPlan {
    pub geometry_revision: GeometryRevision,
    pub placement: Placement,
    pub rect: Rect,
    pub arrow: ArrowPlan,
    pub available_width: i32,
    pub available_height: i32,
    pub hide: HideStatus,
    pub flipped: bool,
    pub shifted: bool,
}

impl FloatingPlan {
    /// <summary>動畫原點採用最終投影後的箭頭中心，座標相對面板左上角。翻轉與平移後不再使用原偏好方向。</summary>
    pub fn origin(&self, arrow_size: i32) -> [i32; 2] {
        let offset = self
            .arrow
            .offset_px
            .saturating_add(arrow_size.max(0) / 2)
            .max(0);
        let w = self.rect.width.max(0);
        let h = self.rect.height.max(0);
        match self.arrow.attached_side {
            FloatingSide::Top => [offset.min(w), 0],
            FloatingSide::Bottom => [offset.min(w), h],
            FloatingSide::Left => [0, offset.min(h)],
            FloatingSide::Right => [w, offset.min(h)],
        }
    }
}

/// <summary>執行 Floating UI 完整中介軟體管線（offset → flip → shift → size → arrow → hide），嚴格 0GC。</summary>
pub fn compute_floating_position(input: FloatingMiddlewareInput) -> FloatingPlan {
    compute_oriented(input, Direction::Ltr, None)
}

/// <summary>依邏輯方向產生候選，回傳實際方向。前一個已確認方向只在面積和移動成本相同時打破平手。</summary>
pub fn compute_oriented(
    input: FloatingMiddlewareInput,
    direction: Direction,
    previous: Option<Placement>,
) -> FloatingPlan {
    let pad = input.viewport_padding.max(0);
    let safe_vp = Rect {
        x: input.viewport.x.saturating_add(pad),
        y: input.viewport.y.saturating_add(pad),
        width: input
            .viewport
            .width
            .saturating_sub(pad.saturating_mul(2))
            .max(0),
        height: input
            .viewport
            .height
            .saturating_sub(pad.saturating_mul(2))
            .max(0),
    };

    let chosen = select_candidate(
        PositionInput {
            geometry_revision: input.geometry_revision,
            anchor: input.anchor,
            viewport: safe_vp,
            content_width: input.content_width,
            content_height: input.content_height,
            offset: input.main_axis_offset,
            preferred: input.preferred,
        },
        input.cross_axis_offset,
        input.enable_flip,
        input.enable_shift,
        direction,
        previous,
    );
    let flipped = chosen.placement != input.preferred.physical(direction);

    let mut rect = chosen.rect;
    let mut shifted = false;
    if input.enable_shift {
        let clamped = clamp_to_viewport(rect, safe_vp);
        if clamped != rect {
            shifted = true;
            rect = clamped;
        }
    }

    // size 中介軟體：計算此方位下不溢出安全視口之最大可用寬高
    let space = |end: i32, start: i32, limit: i32| {
        (i64::from(end) - i64::from(start) - i64::from(input.main_axis_offset.max(0)))
            .clamp(0, i64::from(limit)) as i32
    };
    let (available_width, available_height) = match chosen.placement.side() {
        FloatingSide::Top => (
            safe_vp.width,
            space(input.anchor.y, safe_vp.y, safe_vp.height),
        ),
        FloatingSide::Bottom => (
            safe_vp.width,
            space(safe_vp.bottom(), input.anchor.bottom(), safe_vp.height),
        ),
        FloatingSide::Left => (
            space(input.anchor.x, safe_vp.x, safe_vp.width),
            safe_vp.height,
        ),
        FloatingSide::Right => (
            space(safe_vp.right(), input.anchor.right(), safe_vp.width),
            safe_vp.height,
        ),
    };

    // arrow 中介軟體：對齊錨點中心，並以 arrow_padding 約束於面板圓角之內
    let arrow_sz = input.arrow_size.max(0);
    let arrow_pad = input.arrow_padding.max(0);
    let center = |start: i32, size: i32, origin: i32| {
        i64::from(start) + i64::from(size) / 2 - i64::from(origin) - i64::from(arrow_sz) / 2
    };
    let (attached_side, ideal_offset, span) = match chosen.placement.side() {
        FloatingSide::Bottom => (
            FloatingSide::Top,
            center(input.anchor.x, input.anchor.width, rect.x),
            rect.width,
        ),
        FloatingSide::Top => (
            FloatingSide::Bottom,
            center(input.anchor.x, input.anchor.width, rect.x),
            rect.width,
        ),
        FloatingSide::Right => (
            FloatingSide::Left,
            center(input.anchor.y, input.anchor.height, rect.y),
            rect.height,
        ),
        FloatingSide::Left => (
            FloatingSide::Right,
            center(input.anchor.y, input.anchor.height, rect.y),
            rect.height,
        ),
    };
    // 箭頭本身比面板大時偏移為零。邊距放不下時對稱縮減，保留可用的箭頭範圍。
    let travel = (span - arrow_sz).max(0);
    let min_arrow = arrow_pad.min(travel / 2);
    let max_arrow = travel - min_arrow;
    let clamped_arrow = ideal_offset.clamp(i64::from(min_arrow), i64::from(max_arrow)) as i32;
    let arrow = ArrowPlan {
        attached_side,
        offset_px: clamped_arrow,
        center_offset_px: (ideal_offset - i64::from(clamped_arrow))
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
    };

    // hide 中介軟體：檢查錨點與浮動層是否完全脫離視口
    let empty = |rect: Rect| rect.width <= 0 || rect.height <= 0;
    let reference_hidden = empty(input.viewport)
        || empty(input.anchor)
        || input.anchor.right() <= input.viewport.x
        || input.anchor.x >= input.viewport.right()
        || input.anchor.bottom() <= input.viewport.y
        || input.anchor.y >= input.viewport.bottom();
    let escaped = !input.geometry_revision.is_valid()
        || empty(safe_vp)
        || empty(rect)
        || rect.right() <= input.viewport.x
        || rect.x >= input.viewport.right()
        || rect.bottom() <= input.viewport.y
        || rect.y >= input.viewport.bottom();

    FloatingPlan {
        geometry_revision: input.geometry_revision,
        placement: chosen.placement,
        rect,
        arrow,
        available_width,
        available_height,
        hide: HideStatus {
            reference_hidden,
            escaped,
        },
        flipped,
        shifted,
    }
}
