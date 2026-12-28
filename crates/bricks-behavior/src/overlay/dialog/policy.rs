//! 五種呈現使用相同身分、仲裁和退場槽。實體容器只提供量測空間，不能改寫來源主題。
use super::*;

/// <summary>同一視窗沿用原對話框堆疊，舊入口仍只接受模態提問。</summary>
pub type OverlayStack<T, const N: usize> = DialogStack<T, N>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Authority {
    #[default]
    Native,
    Web,
}

/// <summary>內容只在申請時借用，不放入任何可列印的事件或回覆。</summary>
#[derive(Clone, Copy)]
pub enum Content<'a> {
    Empty,
    Text(&'a str),
    Number(i64),
    Present,
    Interactive,
}

impl std::fmt::Debug for Content<'_> {
    /// <summary>文字和數值可能包含個人資料，診斷不顯示原文或長度。</summary>
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Content(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    pub source: MountId,
    pub parent: Option<DialogTicket>,
    pub explicit: Option<MountId>,
    pub scoped: Option<MountId>,
    pub window: Option<MountId>,
    pub authority: Authority,
    pub keyboard_trigger: bool,
}

impl Origin {
    /// <summary>只有來源與根容器的原生視窗。提示必須另外明確聲明鍵盤入口可用。</summary>
    pub const fn native(source: MountId, window: MountId) -> Self {
        Self {
            source,
            parent: None,
            explicit: None,
            scoped: None,
            window: Some(window),
            authority: Authority::Native,
            keyboard_trigger: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route {
    pub source: MountId,
    pub scope: Option<ScopeId>,
    pub container: MountId,
    pub parent: Option<DialogTicket>,
    pub authority: Authority,
    pub kind: OverlayKind,
}

/// <summary>命中來自同一輪實體量測。未知或過期的命中不得推定在外部。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Surface(DialogTicket),
    Trigger(MountId),
    Outside,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FocusChoices {
    pub parent: Option<MountId>,
    pub flow: Option<MountId>,
    pub window: Option<MountId>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restore {
    Target(MountId),
    Moved,
    NoCandidate,
    Superseded,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subscription {
    Observer,
    Timer,
    Back,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollEvent {
    Inside,
    Background { position: [i32; 2] },
    Viewport,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollEffect {
    Ignored,
    Reflow,
    Blocked,
    Dismiss(DismissOutcome),
}

/// <summary>掛載世代的初始捲動位置與原先樣式識別，最後一個持有者才可取用。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Background {
    pub mount: MountId,
    pub position: [i32; 2],
    pub gutter: u16,
    pub style: u64,
}
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Session {
    route: Option<Route>,
    subscriptions: [bool; 3],
    scroll: Option<([i32; 2], u32)>,
    pub(super) reflow: Option<GeometryRevision>,
    lock: Option<Background>,
    restore: Option<Background>,
}
impl Session {
    /// <summary>傳統原生提問無須容器遷移。</summary>
    pub(super) fn authority(self) -> Authority {
        self.route.map_or(Authority::Native, |r| r.authority)
    }
    /// <summary>原生物件尚未拆除或仍有待恢復背景時，拒絕宣告清理完成。</summary>
    pub(super) fn clean(self) -> bool {
        self.subscriptions == [false; 3] && self.restore.is_none() && self.lock.is_none()
    }
}
impl<T: Copy, const N: usize> DialogStack<T, N> {
    /// <summary>先核對內容、鍵盤入口、父鏈、容器與焦點資格，成功才取號。空字串與數值零分開處理。</summary>
    pub fn prepare_overlay(
        &mut self,
        req: OpenOverlayRequest,
        origin: Origin,
        content: Content<'_>,
    ) -> Result<DialogTicket, BricksError> {
        if matches!(content, Content::Empty)
            || matches!(content,Content::Text(t) if t.trim().is_empty())
        {
            return Err(BricksError::invalid("overlay.empty"));
        }
        let modal = req.modality == Modality::Modal;
        if !origin.source.is_valid()
            || [origin.explicit, origin.scoped, origin.window]
                .into_iter()
                .flatten()
                .any(|id| !id.is_valid())
            || modal != (req.focus_scope == FocusScope::Trap)
            || (!modal && req.scroll == ScrollPolicy::BlockBackground)
            || (req.kind == OverlayKind::Tooltip
                && (req.focus_scope != FocusScope::None
                    || !origin.keyboard_trigger
                    || req.trigger_mount.is_none()
                    || matches!(content, Content::Interactive)))
        {
            return Err(BricksError::invalid("overlay.policy"));
        }
        let parent = if let Some(t) = origin.parent {
            if !self.accepts(t) || self.phase(t) != Some(DialogPhase::Open) {
                return Err(BricksError::stale("overlay.parent"));
            }
            self.route(t).map(|r| r.container)
        } else {
            None
        };
        let container = origin
            .explicit
            .or(parent)
            .or(origin.scoped)
            .or(origin.window)
            .ok_or_else(|| BricksError::invalid("overlay.container"))?;
        let route = Route {
            source: origin.source,
            scope: req.source_scope,
            container,
            parent: origin.parent,
            authority: origin.authority,
            kind: req.kind,
        };
        self.reserve(
            req,
            Session {
                route: Some(route),
                ..Session::default()
            },
        )
    }

    /// <summary>呈現期間保留來源身分，關閉後不允許由舊票重新查詢。</summary>
    pub fn route(&self, t: DialogTicket) -> Option<Route> {
        let s = self.slots[self.index(t)?].as_ref()?;
        if matches!(s.phase, DialogPhase::Closed(_) | DialogPhase::Exiting) {
            return None;
        }
        s.policy.route
    }

    /// <summary>入場動畫期間父層可能已關閉或被新互動接手，不能憑舊的準備結果跨越屏障。</summary>
    pub(super) fn can_activate(&self, t: DialogTicket) -> bool {
        if self.closing || self.phase(t) != Some(DialogPhase::Entering) {
            return false;
        }
        if let Some(route) = self.route(t) {
            if let Some(p) = route.parent {
                return self.top() == Some(p) && self.phase(p) == Some(DialogPhase::Open);
            }
            if self.arbiter.has_modal_barrier()
                && !self
                    .slots
                    .iter()
                    .flatten()
                    .any(|s| s.ticket == t && s.record.modality == Modality::Modal)
            {
                return false;
            }
        }
        true
    }

    /// <summary>只由頂層受理使用者動作。返回訂閱與退出鍵權限分開。穿過較高層的程式命令仍須精確指定原世代。</summary>
    pub(super) fn admits(&mut self, t: DialogTicket, input: DialogDismiss) -> bool {
        if input.reason == DismissReason::Programmatic {
            return true;
        }
        if self.top() != Some(t) {
            return false;
        }
        if input.reason == DismissReason::Back && !self.subscribed(t, Subscription::Back) {
            return false;
        }
        if matches!(
            input.reason,
            DismissReason::OutsidePointer | DismissReason::BackdropClick
        ) && input
            .input
            .is_some_and(|id| self.last_outside.is_some_and(|last| id.raw() <= last.raw()))
        {
            if input.reason == DismissReason::BackdropClick
                && self
                    .arbiter
                    .top()
                    .is_some_and(|r| r.backdrop_down_serial == input.pointer)
            {
                self.backdrop(t, None);
            }
            return false;
        }
        true
    }

    /// <summary>分離掛載時沿邏輯父鏈判斷命中。已卸載的舊面板沒有關閉新面板的資格。</summary>
    pub fn outside(
        &mut self,
        t: DialogTicket,
        hit: Hit,
        input: InputId,
        geometry: GeometryRevision,
        value: T,
    ) -> Result<DismissOutcome, BricksError> {
        if !self.accepts(t) || !input.is_valid() {
            return Ok(DismissOutcome::Ignored);
        }
        match hit {
            Hit::Surface(target)
                if !matches!(
                    self.phase(target),
                    Some(DialogPhase::Open | DialogPhase::ClosePending)
                ) =>
            {
                return Ok(DismissOutcome::Ignored);
            }
            Hit::Trigger(id) if !id.is_valid() => return Ok(DismissOutcome::Ignored),
            _ => {}
        }
        let mut current = Some(t);
        while let Some(key) = current {
            let Some(s) = self.slots.iter().flatten().find(|s| s.ticket == key) else {
                return Ok(DismissOutcome::Ignored);
            };
            if hit == Hit::Surface(key)
                || matches!(hit,Hit::Trigger(m) if Some(m)==s.record.trigger_mount)
            {
                return Ok(DismissOutcome::Ignored);
            }
            current = s.policy.route.and_then(|r| r.parent);
        }
        self.request(
            t,
            DialogDismiss {
                reason: DismissReason::OutsidePointer,
                input: Some(input),
                pointer: None,
                geometry,
                composing: false,
            },
            value,
        )
    }

    /// <summary>查詢目前真正限制焦點的範圍。上層純提示和非模態子面板不會撤銷父層邊界。</summary>
    pub fn trap(&self) -> Option<DialogTicket> {
        let r = self.arbiter.stack[..self.arbiter.len()]
            .iter()
            .rev()
            .flatten()
            .find(|r| r.focus_scope == FocusScope::Trap)?;
        Some(DialogTicket {
            owner: self.owner,
            open: r.ticket,
        })
    }

    /// <summary>初始目標按明確指定、安全動作、首項排序。候選須已經由宿主核實資格，保留使用者或讀屏已建立的焦點。</summary>
    pub fn initial_focus(
        &self,
        t: DialogTicket,
        occupied: bool,
        candidates: [Option<MountId>; 3],
    ) -> Option<MountId> {
        if occupied
            || !self.accepts(t)
            || self.phase(t) != Some(DialogPhase::Open)
            || self.arbiter.top()?.focus_scope == FocusScope::None
        {
            return None;
        }
        candidates.into_iter().flatten().find(|id| id.is_valid())
    }

    /// <summary>宿主傳入經存活、範圍與可互動性檢查的目標。只消費此次交接，移焦和無回退的原因可單獨記錄。</summary>
    pub fn restore_focus(
        &mut self,
        t: DialogTicket,
        owned: bool,
        trigger_eligible: bool,
        choices: FocusChoices,
    ) -> Restore {
        let Some(handoff) = self.take_focus(t, true) else {
            return Restore::Superseded;
        };
        if !owned {
            return Restore::Moved;
        }
        [
            handoff.trigger.filter(|_| trigger_eligible),
            choices.parent,
            choices.flow,
            choices.window,
        ]
        .into_iter()
        .flatten()
        .find(|id| id.is_valid())
        .map_or(Restore::NoCandidate, Restore::Target)
    }

    /// <summary>父層終止時以預留陣列迭代清理後代，不依賴呼叫堆疊深度。保留已核准意圖和實體清理的原票。</summary>
    pub(super) fn retire_children(&mut self, index: usize) {
        let mut order = [0usize; N];
        order[0] = index;
        let mut len = 1;
        let mut cursor = 0;
        while cursor < len {
            let parent = self.slots[order[cursor]].map(|s| s.ticket);
            for (i, s) in self.slots.iter().enumerate() {
                if s.is_some_and(|s| {
                    !s.forced
                        && !s.released
                        // 已交接的子層不再屬於父鏈，保留原動畫憑據。整窗銷毀仍會逐票強制回收。
                        && !matches!(s.phase, DialogPhase::Exiting | DialogPhase::Closed(_))
                        && s.policy
                            .route
                            .is_some_and(|r| r.parent.is_some() && r.parent == parent)
                }) {
                    order[len] = i;
                    len += 1;
                }
            }
            cursor += 1;
        }
        for &i in order[1..len].iter().rev() {
            self.drop_lock(i);
            if let Some(child) = self.slots[i].as_mut() {
                child.forced = true;
                child.candidate = None;
                child.phase = DialogPhase::Exiting;
                if let Some(pos) = self.arbiter.find_index(child.ticket.open) {
                    self.arbiter.remove_at(pos);
                }
                if self.focus.is_some_and(|f| f.from == child.ticket) {
                    self.focus = None;
                }
            }
        }
    }

    /// <summary>只有宿主成功掛上對應資源後才登記，同一世代每類只有一份。</summary>
    pub fn subscribe(&mut self, t: DialogTicket, resource: Subscription) -> bool {
        if !matches!(
            self.phase(t),
            Some(DialogPhase::Preparing | DialogPhase::Entering | DialogPhase::Open)
        ) {
            return false;
        }
        let Some(s) = self.slots.iter_mut().flatten().find(|s| s.ticket == t) else {
            return false;
        };
        !std::mem::replace(&mut s.policy.subscriptions[resource as usize], true)
    }
    /// <summary>查詢原票尚未解除的資源。退出中的資源只可解除，不再分派輸入。</summary>
    pub fn subscribed(&self, t: DialogTicket, resource: Subscription) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|s| s.ticket == t && s.policy.subscriptions[resource as usize])
    }
    /// <summary>宿主已停止實體資源後回報。重複回報及其他世代不能釋放新資源。</summary>
    pub fn unsubscribed(&mut self, t: DialogTicket, resource: Subscription) -> bool {
        let Some(s) = self.slots.iter_mut().flatten().find(|s| s.ticket == t) else {
            return false;
        };
        std::mem::take(&mut s.policy.subscriptions[resource as usize])
    }
    /// <summary>只在開啟前保存起點，避免每次小捲動重置累計距離。</summary>
    pub fn scroll_origin(&mut self, t: DialogTicket, position: [i32; 2], threshold: u32) -> bool {
        let Some(s) = self.slots.iter_mut().flatten().find(|s| s.ticket == t) else {
            return false;
        };
        if !matches!(s.phase, DialogPhase::Preparing | DialogPhase::Entering)
            || s.record.scroll != ScrollPolicy::CloseOnScroll
            || s.policy.scroll.is_some()
        {
            return false;
        }
        s.policy.scroll = Some((position, threshold));
        true
    }
    /// <summary>同層內部捲動沒有背景副作用。視口改變時立即作廢舊命中，同一幀只保留最新重排。</summary>
    pub fn scroll_event(
        &mut self,
        t: DialogTicket,
        event: ScrollEvent,
        revision: GeometryRevision,
        value: T,
    ) -> Result<ScrollEffect, BricksError> {
        let Some(i) = self.index(t) else {
            return Ok(ScrollEffect::Ignored);
        };
        let Some(s) = self.slots[i].as_ref() else {
            return Ok(ScrollEffect::Ignored);
        };
        if !matches!(s.phase, DialogPhase::Open | DialogPhase::ClosePending)
            || event == ScrollEvent::Inside
            || !revision.is_valid()
            || revision < s.record.geometry_revision
        {
            return Ok(ScrollEffect::Ignored);
        }
        if let ScrollEvent::Background { position } = event {
            match s.record.scroll {
                ScrollPolicy::Ignore => return Ok(ScrollEffect::Ignored),
                ScrollPolicy::BlockBackground => return Ok(ScrollEffect::Blocked),
                ScrollPolicy::CloseOnScroll => {
                    let Some((start, threshold)) = s.policy.scroll else {
                        return Ok(ScrollEffect::Ignored);
                    };
                    if s.phase != DialogPhase::Open
                        || self.top() != Some(t)
                        || revision != s.record.geometry_revision
                        || start[0]
                            .abs_diff(position[0])
                            .max(start[1].abs_diff(position[1]))
                            <= threshold
                    {
                        return Ok(ScrollEffect::Ignored);
                    }
                    let input = DialogDismiss {
                        reason: DismissReason::ScrollThreshold,
                        input: None,
                        pointer: None,
                        geometry: revision,
                        composing: false,
                    };
                    return self.request(t, input, value).map(ScrollEffect::Dismiss);
                }
                ScrollPolicy::Reposition => {}
            }
        }
        if self.advance_geometry(t, revision)
            && let Some(slot) = self.slots[i].as_mut()
        {
            slot.policy.reflow = Some(revision);
            return Ok(ScrollEffect::Reflow);
        }
        Ok(ScrollEffect::Ignored)
    }

    /// <summary>宿主每幀開始時取走一次，退場後的排程沒有重新定位資格。</summary>
    pub fn take_reflow(&mut self, t: DialogTicket) -> Option<GeometryRevision> {
        if !matches!(
            self.phase(t),
            Some(DialogPhase::Open | DialogPhase::ClosePending)
        ) {
            return None;
        }
        self.slots[self.index(t)?].as_mut()?.policy.reflow.take()
    }

    /// <summary>由宿主提供鎖定前的快照，傳回是否需要首次鎖定。同掛載的巢狀持有者共用首份快照，尚未恢復時重開也接續它。</summary>
    pub fn activate_locked(&mut self, t: DialogTicket, original: Background) -> Option<bool> {
        let i = self.index(t)?;
        if !original.mount.is_valid()
            || self.slots[i].as_ref()?.record.scroll != ScrollPolicy::BlockBackground
            || !self.activate(t)
        {
            return None;
        }
        let mut prior = None;
        for slot in self.slots.iter_mut().flatten() {
            if let Some(held) = slot.policy.lock.filter(|b| b.mount == original.mount) {
                prior = Some(held);
                break;
            }
            if slot
                .policy
                .restore
                .is_some_and(|b| b.mount == original.mount)
            {
                prior = slot.policy.restore.take();
                break;
            }
        }
        self.slots[i].as_mut()?.policy.lock = Some(prior.unwrap_or(original));
        Some(prior.is_none())
    }
    /// <summary>只有最後的持有者取得恢復資格。原生宿主不可用目前捲動值取代首次保存值。</summary>
    pub(super) fn drop_lock(&mut self, i: usize) {
        let Some(saved) = self.slots[i].as_mut().and_then(|s| s.policy.lock.take()) else {
            return;
        };
        if !self
            .slots
            .iter()
            .flatten()
            .any(|s| s.policy.lock.is_some_and(|b| b.mount == saved.mount))
            && let Some(s) = self.slots[i].as_mut()
        {
            s.policy.restore = Some(saved);
        }
    }
    /// <summary>由宿主在同一次寫入中立即恢復。若背景已卸載或更換則只消耗資格，避免回寫新容器。</summary>
    pub fn take_background(
        &mut self,
        t: DialogTicket,
        current: Option<MountId>,
    ) -> Option<Background> {
        let i = self.index(t)?;
        self.slots[i]
            .as_mut()?
            .policy
            .restore
            .take()
            .filter(|b| Some(b.mount) == current && !self.closing)
    }
}
