//! 模態對話框、抽屜與錨定彈層。每次開啟預留一個清理位置，即使意圖未取走、原生退場未結束或攔截在途也不會被重用。
//! 所有操作由視窗的單一寫入者推進。核心只保存識別和可複製的業務值，從不在內部呼叫應用程式。
use super::*;
mod policy;
pub use policy::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_STACK: AtomicU64 = AtomicU64::new(1);

/// <summary>不同視窗的同號開啟與同一識別的重開，均不能共用回呼。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogTicket {
    owner: u64,
    open: OpenTicket,
}

impl DialogTicket {
    /// <summary>供宿主把呈現資源歸屬到指定開啟世代。</summary>
    pub const fn open(self) -> OpenTicket {
        self.open
    }
}

/// <summary>攔截回覆必須同時匹配視窗、開啟世代與這次請求。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DismissCheck {
    ticket: DialogTicket,
    generation: DismissGeneration,
}

impl DismissCheck {
    /// <summary>對外核對使用的請求識別。回覆仍須交回完整的攔截票。</summary>
    pub const fn generation(self) -> DismissGeneration {
        self.generation
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogPhase {
    Preparing,
    Entering,
    Open,
    ClosePending,
    Dismissing,
    Exiting,
    Closed(CloseStatus),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseStatus {
    NeverOpened,
    CloseCompleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DismissOutcome {
    Ignored,
    Pending(DismissCheck),
    Accepted,
}

/// <summary>查詢幾何過期與一般政策忽略有不同含義。過期輸入不可套用於重排後的新位置。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DismissReport {
    StaleGeometry,
    Current(DismissOutcome),
}

/// <summary>關閉時凍結的應用命令。消費後不會再被強制卸載或動畫回呼送出。</summary>
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DialogIntent<T: Copy> {
    pub ticket: DialogTicket,
    pub reason: DismissReason,
    pub value: T,
}

impl<T: Copy> std::fmt::Debug for DialogIntent<T> {
    /// <summary>診斷只顯示身分與關閉原因，不展開業務值。</summary>
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DialogIntent")
            .field("ticket", &self.ticket)
            .field("reason", &self.reason)
            .finish_non_exhaustive()
    }
}

/// <summary>只在目前接手範圍仍有效時交出一次。宿主須再驗證原生焦點和候選的可用性。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusHandoff {
    pub from: DialogTicket,
    pub generation: DismissGeneration,
    pub destination: Option<DialogTicket>,
    pub trigger: Option<MountId>,
}

#[derive(Debug, Clone, Copy)]
struct Slot<T: Copy> {
    policy: Session,
    ticket: DialogTicket,
    record: OverlayRecord,
    phase: DialogPhase,
    candidate: Option<DialogIntent<T>>,
    accepted: Option<DialogIntent<T>>,
    forced: bool,
    released: bool,
    opened: bool,
}

impl<T: Copy> Slot<T> {
    /// <summary>宿主清理和已接受意圖分開確認。兩者未齊時保持原槽。</summary>
    fn settle(&mut self) {
        if self.released && self.accepted.is_none() {
            self.phase = DialogPhase::Closed(if self.opened {
                CloseStatus::CloseCompleted
            } else {
                CloseStatus::NeverOpened
            });
        }
    }
}

/// <summary>每扇視窗持有一個固定容量的對話框集合。互動堆疊與仍需清理的世代分離。</summary>
pub struct DialogStack<T: Copy, const N: usize> {
    owner: u64,
    arbiter: OverlayArbiter<N>,
    slots: [Option<Slot<T>>; N],
    focus: Option<FocusHandoff>,
    closing: bool,
    authority: Option<Authority>,
    last_outside: Option<InputId>,
}

impl<T: Copy, const N: usize> std::fmt::Debug for DialogStack<T, N> {
    /// <summary>不展開按鍵、捲動位置、觸發和動作資料。宿主可按世代分別核對待清理項。</summary>
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DialogStack")
            .field("occupied", &self.occupied())
            .field("active", &self.depth())
            .field("locks", &self.locks())
            .field("closing", &self.closing)
            .finish_non_exhaustive()
    }
}

impl<T: Copy, const N: usize> DialogStack<T, N> {
    /// <summary>按容量掃描待清理世代。頁面重載或來源卸載後，原生端不必依賴已銷毀的控制項保留票據。</summary>
    pub fn retiring(&self) -> impl Iterator<Item = DialogTicket> + '_ {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.phase == DialogPhase::Exiting)
            .map(|s| s.ticket)
    }
    /// <summary>只在建立時配發視窗識別。強制卸載與資源確認不依賴新識別。</summary>
    pub fn new() -> Result<Self, BricksError> {
        let owner = NEXT_STACK
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| BricksError::quota("dialog.instances"))?;
        Ok(Self {
            owner,
            arbiter: OverlayArbiter::new(),
            slots: [None; N],
            focus: None,
            closing: false,
            authority: None,
            last_outside: None,
        })
    }

    /// <summary>以完整身分尋找仍有證據的世代。上一輪終態只保留到槽位重用。</summary>
    fn index(&self, key: DialogTicket) -> Option<usize> {
        self.slots
            .iter()
            .position(|slot| slot.is_some_and(|s| s.ticket == key))
    }

    /// <summary>已回收或不屬於本視窗的世代沒有可查狀態。</summary>
    pub fn phase(&self, key: DialogTicket) -> Option<DialogPhase> {
        self.slots[self.index(key)?].map(|s| s.phase)
    }

    /// <summary>包含正在交接但尚未解除屏障的頂層。是否允許新操作須再查 accepts。</summary>
    pub fn top(&self) -> Option<DialogTicket> {
        Some(DialogTicket {
            owner: self.owner,
            open: self.arbiter.top()?.ticket,
        })
    }

    /// <summary>只有頂層開啟或等待攔截時仍擁有互動資格。</summary>
    pub fn accepts(&self, key: DialogTicket) -> bool {
        !self.closing
            && self.top() == Some(key)
            && matches!(
                self.phase(key),
                Some(DialogPhase::Open | DialogPhase::ClosePending)
            )
    }

    /// <summary>目前堆疊深度，已交接但仍在退場的世代不列入。</summary>
    pub const fn depth(&self) -> usize {
        self.arbiter.len()
    }

    /// <summary>每個阻止背景捲動的彈層持有一份鎖，交接或強制卸載時釋放。</summary>
    pub const fn locks(&self) -> u32 {
        self.arbiter.scroll_lock_count()
    }

    /// <summary>含準備、等待交付及等待原生清理的全部位置。</summary>
    pub fn occupied(&self) -> usize {
        self.slots
            .iter()
            .flatten()
            .filter(|s| !matches!(s.phase, DialogPhase::Closed(_)))
            .count()
    }

    /// <summary>預留世代但不取得焦點或鎖。已離開互動堆疊的舊世代可和新開啟共存。</summary>
    pub fn prepare(&mut self, req: OpenOverlayRequest) -> Result<DialogTicket, BricksError> {
        if self.closing {
            return Err(BricksError::stale("dialog.closed"));
        }
        if !req.overlay_id.is_valid()
            || !req.geometry_revision.is_valid()
            || req.source_scope.is_some_and(|id| !id.is_valid())
            || req.trigger_mount.is_some_and(|id| !id.is_valid())
            || req.opening_input.is_some_and(|id| !id.is_valid())
            || !matches!(req.kind, OverlayKind::Dialog | OverlayKind::Drawer)
            || req.modality != Modality::Modal
            || req.focus_scope != FocusScope::Trap
            || !matches!(
                req.scroll,
                ScrollPolicy::BlockBackground | ScrollPolicy::Ignore
            )
        {
            return Err(BricksError::invalid("dialog.request"));
        }
        self.reserve(req, Session::default())
    }

    /// <summary>全部呈現共用一次預留。清理中的舊世代仍持有原宿主，不能同時改由另一套焦點機制接手。</summary>
    fn reserve(
        &mut self,
        req: OpenOverlayRequest,
        policy: Session,
    ) -> Result<DialogTicket, BricksError> {
        if self.closing {
            return Err(BricksError::stale("dialog.closed"));
        }
        if self
            .authority
            .is_some_and(|owner| owner != policy.authority())
            && self.occupied() != 0
        {
            return Err(BricksError::invalid("overlay.authority"));
        }
        if self.slots.iter().flatten().any(|s| {
            s.ticket.open.overlay_id == req.overlay_id
                && !matches!(s.phase, DialogPhase::Exiting | DialogPhase::Closed(_))
        }) {
            return Err(BricksError::invalid("overlay.duplicate_id"));
        }
        let index = self
            .slots
            .iter()
            .position(|s| s.is_none_or(|s| matches!(s.phase, DialogPhase::Closed(_))))
            .ok_or_else(|| BricksError::quota("dialog.full"))?;
        let record = self.arbiter.make_record(req)?;
        self.authority = Some(policy.authority());
        let ticket = DialogTicket {
            owner: self.owner,
            open: record.ticket,
        };
        self.slots[index] = Some(Slot {
            policy,
            ticket,
            record,
            phase: DialogPhase::Preparing,
            candidate: None,
            accepted: None,
            forced: false,
            released: false,
            opened: false,
        });
        Ok(ticket)
    }

    /// <summary>只接受當前幾何的定位確認，過期的量測不能使視窗可見。</summary>
    pub fn positioned(&mut self, key: DialogTicket, geometry: GeometryRevision) -> bool {
        let Some(s) = self.slots.iter_mut().flatten().find(|s| s.ticket == key) else {
            return false;
        };
        if s.phase != DialogPhase::Preparing || s.record.geometry_revision != geometry {
            return false;
        }
        s.phase = DialogPhase::Entering;
        true
    }

    /// <summary>宿主已準備好初始焦點才交出互動。任何尚未執行的舊復焦在此失效。</summary>
    pub fn activate(&mut self, key: DialogTicket) -> bool {
        if !self.can_activate(key) {
            return false;
        }
        let Some(s) = self.slots.iter_mut().flatten().find(|s| s.ticket == key) else {
            return false;
        };
        if s.phase != DialogPhase::Entering {
            return false;
        }
        if let Some(previous) = self.arbiter.top().map(|r| r.ticket)
            && let Some(active) = self.arbiter.find_mut(previous)
        {
            active.backdrop_down_serial = None;
        }
        self.arbiter.activate_record(s.record);
        s.opened = true;
        s.phase = DialogPhase::Open;
        self.focus = None;
        true
    }

    /// <summary>只有仍與來源相連的世代能接收量測。交接後的動畫只可歸還資源。</summary>
    pub fn geometry(&self, key: DialogTicket) -> Option<GeometryRevision> {
        let s = self.slots[self.index(key)?].as_ref()?;
        if matches!(
            s.phase,
            DialogPhase::Preparing
                | DialogPhase::Entering
                | DialogPhase::Open
                | DialogPhase::ClosePending
        ) {
            return Some(s.record.geometry_revision);
        }
        None
    }

    /// <summary>共享同一次仲裁，在任何政策變動前核對精確世代。只有依靠命中或捲動幾何的請求才可回報版次過期。</summary>
    pub fn request_checked(
        &mut self,
        key: DialogTicket,
        input: DialogDismiss,
        value: T,
    ) -> Result<DismissReport, BricksError> {
        let stale = input.reason.is_geometry_dependent()
            && self
                .geometry(key)
                .is_some_and(|current| current != input.geometry);
        // 仍經既有入口消耗匹配的放開事件，避免下一次誤用已失效的按下。
        let outcome = self.request(key, input, value)?;
        if stale {
            return Ok(DismissReport::StaleGeometry);
        }
        Ok(DismissReport::Current(outcome))
    }

    /// <summary>原生按鍵、遮罩、內容按鈕及程式關閉共用仲裁。外部強制卸載走 force。</summary>
    pub fn request(
        &mut self,
        key: DialogTicket,
        input: DialogDismiss,
        value: T,
    ) -> Result<DismissOutcome, BricksError> {
        if self.phase(key) != Some(DialogPhase::Open) || input.reason == DismissReason::ForceUnmount
        {
            return Ok(DismissOutcome::Ignored);
        }
        if !self.admits(key, input) {
            return Ok(DismissOutcome::Ignored);
        }
        let allowed = self.arbiter.prepare_dismiss(
            key.open,
            input.reason,
            input.input,
            input.pointer,
            input.geometry,
            input.composing,
        )?;
        let Some(s) = self.slots.iter_mut().flatten().find(|s| s.ticket == key) else {
            return Ok(DismissOutcome::Ignored);
        };
        let intent = DialogIntent {
            ticket: key,
            reason: input.reason,
            value,
        };
        if (allowed
            || self
                .arbiter
                .get(key.open.overlay_id)
                .is_some_and(|r| r.close_pending))
            && matches!(
                input.reason,
                DismissReason::OutsidePointer | DismissReason::BackdropClick
            )
            && input.input.is_some()
        {
            self.last_outside = input.input;
        }
        if allowed {
            s.accepted = Some(intent);
            s.phase = DialogPhase::Dismissing;
            return Ok(DismissOutcome::Accepted);
        }
        if let Some(r) = self.arbiter.get(key.open.overlay_id)
            && r.close_pending
        {
            s.phase = DialogPhase::ClosePending;
            s.candidate = Some(intent);
            s.record.dismiss_generation = r.dismiss_generation;
            return Ok(DismissOutcome::Pending(DismissCheck {
                ticket: key,
                generation: r.dismiss_generation,
            }));
        }
        Ok(DismissOutcome::Ignored)
    }

    /// <summary>重排必須推進幾何版次，舊遮罩按下的資格不能跨版次保留。</summary>
    pub fn advance_geometry(&mut self, key: DialogTicket, next: GeometryRevision) -> bool {
        let Some(i) = self.index(key) else {
            return false;
        };
        let Some(slot) = self.slots[i].as_mut() else {
            return false;
        };
        if !next.is_valid() || next <= slot.record.geometry_revision {
            return false;
        }
        // 首次顯示前尚無互動記錄。撤回先前的定位確認，使下一次啟動必須等待新版量測。
        match slot.phase {
            DialogPhase::Preparing | DialogPhase::Entering => {
                slot.phase = DialogPhase::Preparing;
            }
            DialogPhase::Open | DialogPhase::ClosePending => {
                if !self.arbiter.advance_geometry(key.open, next) {
                    return false;
                }
            }
            _ => return false,
        }
        slot.record.geometry_revision = next;
        slot.policy.reflow = None;
        if slot.phase == DialogPhase::ClosePending
            && self
                .arbiter
                .get(key.open.overlay_id)
                .is_some_and(|r| !r.close_pending)
        {
            slot.candidate = None;
            slot.phase = DialogPhase::Open;
        }
        true
    }

    /// <summary>背景按下只屬於當前頂層。拖進內容區時傳入空值清除按下資格。</summary>
    pub fn backdrop(&mut self, key: DialogTicket, serial: Option<PointerSerial>) -> bool {
        if self.top() != Some(key)
            || self.phase(key) != Some(DialogPhase::Open)
            || serial.is_some_and(|id| !id.is_valid())
        {
            return false;
        }
        if let Some(r) = self.arbiter.find_mut(key.open) {
            r.backdrop_down_serial = serial;
            return true;
        }
        false
    }

    /// <summary>拒絕回到原互動。允許只使公開操作失效，保留鎖直到交接。</summary>
    pub fn resolve(&mut self, check: DismissCheck, allow: bool) -> bool {
        let Some(s) = self
            .slots
            .iter_mut()
            .flatten()
            .find(|s| s.ticket == check.ticket)
        else {
            return false;
        };
        if s.phase != DialogPhase::ClosePending || s.record.dismiss_generation != check.generation {
            return false;
        }
        let Some(record) = self.arbiter.find_mut(check.ticket.open) else {
            return false;
        };
        if !record.close_pending || record.dismiss_generation != check.generation {
            return false;
        }
        record.close_pending = false;
        if allow {
            s.accepted = s.candidate.take();
            s.phase = DialogPhase::Dismissing;
        } else {
            s.candidate = None;
            s.phase = DialogPhase::Open;
        }
        true
    }

    /// <summary>取出即計一次交付。先結束借用再呼叫應用，重入和強制卸載均不重送。</summary>
    pub fn take_intent(&mut self, key: DialogTicket) -> Option<DialogIntent<T>> {
        let i = self.index(key)?;
        let s = self.slots[i].as_mut()?;
        let result = s.accepted.take();
        s.settle();
        result
    }

    /// <summary>下一個互動範圍就緒後釋放鎖。先有一般關閉時，必須已取走其意圖。</summary>
    pub fn handoff(&mut self, key: DialogTicket) -> bool {
        let Some(i) = self.index(key) else {
            return false;
        };
        if !self.slots[i]
            .is_some_and(|s| s.phase == DialogPhase::Dismissing && s.accepted.is_none())
        {
            return false;
        }
        self.detach(i);
        true
    }

    /// <summary>移除精確世代。只有失去頂層時才發起交接，非頂層退場不改變使用者焦點。</summary>
    fn detach(&mut self, index: usize) {
        self.retire_children(index);
        self.drop_lock(index);
        let Some(s) = self.slots[index].as_mut() else {
            return;
        };
        s.phase = DialogPhase::Exiting;
        if let Some(pos) = self.arbiter.find_index(s.ticket.open) {
            let was_top = pos + 1 == self.arbiter.len();
            self.arbiter.remove_at(pos);
            if was_top && !self.closing && s.record.focus_scope != FocusScope::None {
                self.focus = Some(FocusHandoff {
                    from: s.ticket,
                    generation: s.record.dismiss_generation,
                    destination: self.arbiter.top().map(|r| DialogTicket {
                        owner: self.owner,
                        open: r.ticket,
                    }),
                    trigger: s.record.trigger_mount,
                });
            }
        }
    }

    /// <summary>焦點離開來源或已由新視窗接手時丟棄交接。取出後不可再用於延遲復焦。</summary>
    pub fn take_focus(&mut self, key: DialogTicket, still_owned: bool) -> Option<FocusHandoff> {
        let pending = self.focus.filter(|f| f.from == key)?;
        self.focus = None;
        if !still_owned
            || self.closing
            || pending.destination != self.top()
            || pending.destination.is_some_and(|to| !self.accepts(to))
        {
            return None;
        }
        Some(pending)
    }

    /// <summary>強制卸載無須攔截或退場。已接受的意圖獨立保留，已排程的動畫確認失效。</summary>
    pub fn force(&mut self, key: DialogTicket) -> bool {
        let Some(i) = self.index(key) else {
            return false;
        };
        let Some(s) = self.slots[i].as_mut() else {
            return false;
        };
        if s.forced || s.released || matches!(s.phase, DialogPhase::Closed(_)) {
            return false;
        }
        s.forced = true;
        s.candidate = None;
        if self.focus.is_some_and(|f| f.from == key) {
            self.focus = None;
        }
        self.detach(i);
        true
    }

    /// <summary>只取消指定來源。呼叫者按舊票分別銷毀原生物件並確認。</summary>
    pub fn force_scope(&mut self, scope: ScopeId) -> usize {
        let mut count = 0;
        for i in 0..N {
            if let Some(slot) = self.slots[i]
                && slot.record.source_scope == Some(scope)
                && self.force(slot.ticket)
            {
                count += 1;
            }
        }
        count
    }

    /// <summary>父視窗關閉時不嘗試復焦，也不假設已收到任何原生清理證據。</summary>
    pub fn shutdown(&mut self) {
        self.closing = true;
        self.focus = None;
        for i in 0..N {
            if let Some(s) = self.slots[i] {
                self.force(s.ticket);
            }
        }
    }

    /// <summary>原生退場回呼必須先核對資格，再拆卸該世代的資源。</summary>
    pub fn awaits_exit(&self, key: DialogTicket) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|s| s.ticket == key && s.phase == DialogPhase::Exiting && !s.forced && !s.released)
    }

    /// <summary>一般退場與強制釋放必須使用不同的回覆。只有宿主已釋放對應資源才傳入此確認。</summary>
    pub fn released(&mut self, key: DialogTicket, route: ReleaseRoute) -> bool {
        let Some(s) = self.slots.iter_mut().flatten().find(|s| s.ticket == key) else {
            return false;
        };
        if !s.policy.clean()
            || s.released
            || s.phase != DialogPhase::Exiting
            || s.forced != (route == ReleaseRoute::Forced)
        {
            return false;
        }
        s.released = true;
        s.settle();
        if self.focus.is_some_and(|f| f.from == key) {
            self.focus = None;
        }
        true
    }
}

/// <summary>強制清理不能由舊的動畫完成回呼代替。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseRoute {
    Exit,
    Forced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogDismiss {
    pub reason: DismissReason,
    pub input: Option<InputId>,
    pub pointer: Option<PointerSerial>,
    pub geometry: GeometryRevision,
    pub composing: bool,
}
