//! 直接操作與幾何事務狀態機（拖曳排序、欄寬、分割器、滑桿、邊緣手勢，INV-49..56）。

use bricks_tokens::{
    BricksError, GeometryRevision, IdAllocator, InputId, ManipulationId, PointerSerial,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManipulationKind {
    DragReorder,
    ColumnResize,
    SplitPane,
    Slider,
    EdgeGesture,
    ExternalDrop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManipulationPhase {
    Idle,
    Armed,
    Active,
    DropAccepted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManipulationTerminal {
    Committed,
    Cancelled,
    Rejected,
    Abandoned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPosition {
    Before,
    Inside,
    After,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropProposal {
    pub manipulation: ManipulationId,
    pub source_key: u64,
    pub target_key: u64,
    pub position: DropPosition,
    pub geometry_revision: GeometryRevision,
}

/// <summary>單一視窗直接操作擁有者與手勢狀態機（0GC）。</summary>
#[derive(Clone, Copy, Debug)]
pub struct ManipulationEngine {
    id_alloc: IdAllocator,
    phase: ManipulationPhase,
    current_id: Option<ManipulationId>,
    kind: Option<ManipulationKind>,
    source_key: u64,
    input_id: Option<InputId>,
    pointer_serial: Option<PointerSerial>,
    start_x: i32,
    start_y: i32,
    threshold_px: i32,
    geometry_revision: GeometryRevision,
    suppressed_click: Option<(InputId, PointerSerial)>,
    pending_proposal: Option<DropProposal>,
}

impl ManipulationEngine {
    pub const fn new() -> Self {
        Self {
            id_alloc: IdAllocator::new(),
            phase: ManipulationPhase::Idle,
            current_id: None,
            kind: None,
            source_key: 0,
            input_id: None,
            pointer_serial: None,
            start_x: 0,
            start_y: 0,
            threshold_px: 6,
            geometry_revision: GeometryRevision::INVALID,
            suppressed_click: None,
            pending_proposal: None,
        }
    }

    pub const fn phase(&self) -> ManipulationPhase {
        self.phase
    }

    pub const fn current_id(&self) -> Option<ManipulationId> {
        self.current_id
    }

    pub const fn pending_proposal(&self) -> Option<DropProposal> {
        self.pending_proposal
    }

    /// 指標按下進入預備態（門檻前不顯示預覽、不發 DragStarted，INV-51）。
    #[allow(clippy::too_many_arguments)]
    pub fn arm(
        &mut self,
        kind: ManipulationKind,
        source_key: u64,
        input_id: InputId,
        pointer_serial: PointerSerial,
        x: i32,
        y: i32,
        threshold_px: i32,
        geometry_revision: GeometryRevision,
    ) -> Result<ManipulationId, BricksError> {
        if self.phase != ManipulationPhase::Idle {
            return Err(BricksError::new(
                bricks_tokens::ErrorKind::ActionBusy,
                "manip.already_owned",
            ));
        }
        let id = ManipulationId::from_raw(self.id_alloc.next_raw()?)
            .ok_or_else(|| BricksError::quota("manip.id_exhausted"))?;
        self.phase = ManipulationPhase::Armed;
        self.current_id = Some(id);
        self.kind = Some(kind);
        self.source_key = source_key;
        self.input_id = Some(input_id);
        self.pointer_serial = Some(pointer_serial);
        self.start_x = x;
        self.start_y = y;
        self.threshold_px = threshold_px.max(1);
        self.geometry_revision = geometry_revision;
        self.pending_proposal = None;
        Ok(id)
    }

    /// 指標移動：超過門檻才轉 `Active`；以 `i64` 差值計算杜絕極端座標溢位。
    pub fn pointer_move(&mut self, id: ManipulationId, x: i32, y: i32) -> bool {
        if self.current_id != Some(id) {
            return false;
        }
        if self.phase == ManipulationPhase::Armed {
            let dx = (i64::from(x) - i64::from(self.start_x)).abs();
            let dy = (i64::from(y) - i64::from(self.start_y)).abs();
            let thresh = i64::from(self.threshold_px);
            if dx >= thresh || dy >= thresh {
                self.phase = ManipulationPhase::Active;
                return true;
            }
        }
        false
    }

    /// 幾何版次前進時作廢舊目標提議，若正處於 `DropAccepted` 則退回 `Active` 避免提交過期提議（INV-56）。
    pub fn advance_geometry(&mut self, next_rev: GeometryRevision) {
        self.geometry_revision = next_rev;
        self.pending_proposal = None;
        if self.phase == ManipulationPhase::DropAccepted {
            self.phase = ManipulationPhase::Active;
        }
    }

    /// 放開指標：
    /// - 門檻前放開回 `Idle` 且不抑制後續 click（INV-51）
    /// - 拖曳中放開抑制同 `(InputId, PointerSerial)` 後續 click（INV-52）
    /// - 結構非法（來源自身、祖先／子節點或幾何版次過期）直接核心拒絕（INV-53、INV-56）
    pub fn pointer_up_drop(
        &mut self,
        id: ManipulationId,
        target_key: u64,
        position: DropPosition,
        is_ancestor_or_descendant: bool,
        observed_geometry: GeometryRevision,
    ) -> Result<Option<DropProposal>, ManipulationTerminal> {
        if self.current_id != Some(id) {
            return Err(ManipulationTerminal::Rejected);
        }
        if self.phase == ManipulationPhase::Armed {
            // 門檻前放開：不抑制 click，回到 Idle
            self.reset_idle();
            return Ok(None);
        }
        if self.phase != ManipulationPhase::Active {
            return Err(ManipulationTerminal::Rejected);
        }
        // 拖曳已啟動：登記同輸入 click 抑制（不依賴 setTimeout，INV-52）
        if let (Some(in_id), Some(serial)) = (self.input_id, self.pointer_serial) {
            self.suppressed_click = Some((in_id, serial));
        }

        // 結構非法或幾何過期由核心拒絕（INV-53、INV-56）
        if target_key == self.source_key
            || is_ancestor_or_descendant
            || observed_geometry != self.geometry_revision
        {
            self.reset_idle();
            return Err(ManipulationTerminal::Rejected);
        }

        let proposal = DropProposal {
            manipulation: id,
            source_key: self.source_key,
            target_key,
            position,
            geometry_revision: observed_geometry,
        };
        // DropAccepted 與 Committed 分開（INV-54）
        self.phase = ManipulationPhase::DropAccepted;
        self.pending_proposal = Some(proposal);
        Ok(Some(proposal))
    }

    /// 應用確認發布新順序後，操作才進入 `Committed` 終態並釋放擁有權（INV-49、INV-54）。
    pub fn commit(&mut self, id: ManipulationId) -> Result<ManipulationTerminal, BricksError> {
        if self.current_id != Some(id)
            || self.phase != ManipulationPhase::DropAccepted
            || self.pending_proposal.is_none()
        {
            return Err(BricksError::stale("manip.not_drop_accepted"));
        }
        self.reset_idle();
        Ok(ManipulationTerminal::Committed)
    }

    /// 非拖放直接操作（滑桿／分割器／欄寬）於 `Active` 放開並確認提交（0GC）。
    pub fn commit_continuous(
        &mut self,
        id: ManipulationId,
        observed_geometry: GeometryRevision,
    ) -> Result<ManipulationTerminal, BricksError> {
        if self.current_id != Some(id) || self.phase != ManipulationPhase::Active {
            return Err(BricksError::stale("manip.not_active"));
        }
        if matches!(
            self.kind,
            Some(ManipulationKind::DragReorder | ManipulationKind::ExternalDrop)
        ) {
            return Err(BricksError::invalid("manip.requires_drop_proposal"));
        }
        if observed_geometry != self.geometry_revision {
            self.reset_idle();
            return Ok(ManipulationTerminal::Rejected);
        }
        if let (Some(in_id), Some(serial)) = (self.input_id, self.pointer_serial) {
            self.suppressed_click = Some((in_id, serial));
        }
        self.reset_idle();
        Ok(ManipulationTerminal::Committed)
    }

    /// 視窗關閉或元件強制卸載時放棄進行中操作，明確進入 `Abandoned` 終態（INV-23）。
    pub fn abandon(&mut self) -> Option<ManipulationTerminal> {
        if self.phase == ManipulationPhase::Idle {
            return None;
        }
        self.reset_idle();
        Some(ManipulationTerminal::Abandoned)
    }

    /// Escape / pointercancel / 失焦 / 卸載統一取消路徑（INV-55）。
    pub fn cancel(&mut self, id: Option<ManipulationId>) -> Option<ManipulationTerminal> {
        if id.is_some_and(|expected| self.current_id != Some(expected)) {
            return None;
        }
        if self.phase == ManipulationPhase::Idle {
            return None;
        }
        if let (ManipulationPhase::Active, Some(in_id), Some(serial)) =
            (self.phase, self.input_id, self.pointer_serial)
        {
            self.suppressed_click = Some((in_id, serial));
        }
        self.reset_idle();
        Some(ManipulationTerminal::Cancelled)
    }

    /// 檢查拖曳後緊隨的 click 是否應被零效果吸收（INV-52）。
    pub fn should_suppress_click(&mut self, input_id: InputId, serial: PointerSerial) -> bool {
        if self.suppressed_click == Some((input_id, serial)) {
            self.suppressed_click = None;
            true
        } else {
            false
        }
    }

    fn reset_idle(&mut self) {
        self.phase = ManipulationPhase::Idle;
        self.current_id = None;
        self.kind = None;
        self.input_id = None;
        self.pointer_serial = None;
        self.pending_proposal = None;
    }
}

impl Default for ManipulationEngine {
    fn default() -> Self {
        Self::new()
    }
}

/* ---------- 雙欄分割器約束傳播與刻度滑桿吸附（純函式 0GC） ---------- */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitConstraints {
    pub total: i32,
    pub min_first: i32,
    pub max_first: i32,
    pub min_second: i32,
    pub max_second: i32,
}

/// <summary>求解雙欄分割器尺寸：兩側總和恆等於 `total`，最小值優先於最大值（防溢位）。</summary>
pub fn solve_split_pane(c: SplitConstraints, desired_first: i32) -> (i32, i32) {
    let total = i64::from(c.total.max(0));
    let min_first = i64::from(c.min_first).clamp(0, total);
    let min_second = i64::from(c.min_second).clamp(0, total);
    let max_first = i64::from(c.max_first);
    let max_second = i64::from(c.max_second).max(0);
    // 最小值優先：確保第二欄至少有 min_second（若兩者最小值總和大於 total 則按剩餘空間夾緊）
    let upper_from_second_min = (total - min_second).max(min_first);
    let upper = max_first.min(upper_from_second_min).max(min_first);
    let lower_from_second_max = (total - max_second).max(min_first);
    let lower = min_first.max(lower_from_second_max).min(upper);
    let first = i64::from(desired_first).clamp(lower, upper);
    (first as i32, (total - first) as i32)
}

pub use crate::slider::snap_slider_value;
