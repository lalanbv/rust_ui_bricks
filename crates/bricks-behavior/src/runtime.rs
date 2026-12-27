//! 執行期、視窗會話、掛載表、固定容量意圖佇列與 Drop 緊急失效（INV-01..14、19、23）。

mod boundary;
mod close;
mod turn;
pub use boundary::guard as guard_host_callback;
pub use close::{
    CleanupKind, CleanupTicket, CloseProgress, EmergencyInbox, ShutdownMonitor, ShutdownReport,
};
use close::{HostLink, WindowCleanup};
pub use turn::{TurnBudget, WorkClass, WorkCounts};

use bricks_tokens::{
    ActionId, BricksError, Diagnostic, ErrorKind, IdAllocator, MountId, OverlayId, RequestId,
    RuntimeId, ScopeId, WindowId,
};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

// 每個執行期可以有自己的識別配置器。跨執行期持有的票另綁定程序內唯一世代。
static NEXT_RUNTIME: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeState {
    Creating,
    Running,
    Quiescing,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthState {
    Healthy,
    Degraded,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowLifecycle {
    Creating,
    Active,
    Closing,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountLifecycle {
    Live,
    Closing,
    Closed,
}

/// <summary>冷配置執行期預算，熱路徑不得自動擴容（INV-12、INV-19）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeBudget {
    pub max_windows: usize,
    pub max_mounts_per_window: usize,
    pub max_intents_per_window: usize,
    pub max_diagnostics: usize,
}

impl Default for RuntimeBudget {
    fn default() -> Self {
        Self {
            max_windows: 8,
            max_mounts_per_window: 256,
            max_intents_per_window: 128,
            max_diagnostics: 64,
        }
    }
}

/// <summary>透過單一 `IntentSink::dispatch` 交付的型別化無裝箱意圖（不配置 Box 閉包，§8 `#[non_exhaustive]`）。</summary>
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentIntent {
    ButtonActivated {
        window: WindowId,
        mount: MountId,
        action: ActionId,
        request: RequestId,
    },
    OverlayDismissed {
        window: WindowId,
        overlay: OverlayId,
        reason_code: u8,
    },
    FormSubmitted {
        window: WindowId,
        mount: MountId,
        action: ActionId,
        edit_revision: u64,
    },
    SelectionActionPrepared {
        window: WindowId,
        mount: MountId,
        target_count: u32,
        excluded_count: u32,
    },
    ManipulationCommitted {
        window: WindowId,
        mount: MountId,
        manipulation_raw: u64,
    },
    ValueProposed {
        window: WindowId,
        mount: MountId,
        value_raw: i64,
    },
    FocusChanged {
        window: WindowId,
        previous: Option<MountId>,
        current: Option<MountId>,
    },
    ShortcutTriggered {
        window: WindowId,
        action: ActionId,
    },
}

/// <summary>應用端唯一意圖接收介面，必於 Bricks 內部借用／鎖之外呼叫（INV-08）。</summary>
pub trait IntentSink {
    fn dispatch(&mut self, intent: ComponentIntent);
}

#[derive(Clone, Copy, Debug)]
struct MountSlot {
    id: MountId,
    scope: Option<ScopeId>,
    state: MountLifecycle,
}

/// <summary>單一視窗寫入者會話，擁有預先配置的固定容量掛載表與環形意圖佇列（0GC 熱路徑）。</summary>
#[derive(Debug)]
pub struct WindowSession {
    pub id: WindowId,
    state: WindowLifecycle,
    health: HealthState,
    mounts: Vec<Option<MountSlot>>,
    // 直接掛載可使用外部配置器。即使目前掛載已全數卸載，也不能讓複製的配置器重放舊編號。
    last_mount: MountId,
    live_mount_count: usize,
    pending_intents: VecDeque<ComponentIntent>,
    intent_limit: usize,
    abandoned_intents: usize,
    accepted_intents: usize,
    delivered_intents: usize,
    cleanup: WindowCleanup,
    close_generation: u64,
}

/// <summary>冷啟動時檢查配置結果。預算超過位址或配置器上限時回報錯誤，已取得的向量由擁有者釋放。</summary>
fn reserve<T>(capacity: usize) -> Result<Vec<T>, BricksError> {
    let mut buffer = Vec::new();
    buffer
        .try_reserve_exact(capacity)
        .map_err(|_| BricksError::quota("runtime.reserve_failed"))?;
    Ok(buffer)
}

impl WindowSession {
    /// <summary>所有預留空間成功後才建立可見會話。</summary>
    fn new(
        id: WindowId,
        budget: RuntimeBudget,
        instance: u64,
        cleanup_capacity: Option<usize>,
    ) -> Result<Self, BricksError> {
        let mut mounts = reserve(budget.max_mounts_per_window)?;
        mounts.resize(budget.max_mounts_per_window, None);
        let mut pending_intents = VecDeque::new();
        pending_intents
            .try_reserve_exact(budget.max_intents_per_window)
            .map_err(|_| BricksError::quota("runtime.reserve_failed"))?;
        Ok(Self {
            id,
            state: WindowLifecycle::Active,
            health: HealthState::Healthy,
            mounts,
            last_mount: MountId::INVALID,
            live_mount_count: 0,
            pending_intents,
            intent_limit: budget.max_intents_per_window,
            abandoned_intents: 0,
            accepted_intents: 0,
            delivered_intents: 0,
            cleanup: WindowCleanup::new(instance, cleanup_capacity)?,
            close_generation: 0,
        })
    }

    pub const fn state(&self) -> WindowLifecycle {
        self.state
    }

    pub const fn health(&self) -> HealthState {
        self.health
    }

    pub const fn live_mount_count(&self) -> usize {
        self.live_mount_count
    }

    pub fn pending_intent_count(&self) -> usize {
        self.pending_intents.len()
    }

    pub const fn abandoned_intent_count(&self) -> usize {
        self.abandoned_intents
    }

    /// 掛載新元件並分配永不重用的 `MountId`；視窗關閉或滿載時拒絕且不留半個節點。
    pub fn mount(
        &mut self,
        mount_alloc: &mut IdAllocator,
        scope: Option<ScopeId>,
    ) -> Result<MountId, BricksError> {
        if self.state != WindowLifecycle::Active || self.health == HealthState::Failed {
            return Err(BricksError::stale("window.not_active"));
        }
        let slot_idx = self
            .mounts
            .iter()
            .position(|slot| slot.is_none())
            .ok_or_else(|| BricksError::quota("mount.table_full"))?;
        let mount_id = MountId::from_raw(mount_alloc.next_raw()?)
            .ok_or_else(|| BricksError::quota("mount.id_exhausted"))?;
        if mount_id <= self.last_mount {
            return Err(BricksError::stale("mount.replayed_id"));
        }
        self.last_mount = mount_id;
        self.mounts[slot_idx] = Some(MountSlot {
            id: mount_id,
            scope,
            state: MountLifecycle::Live,
        });
        self.live_mount_count += 1;
        Ok(mount_id)
    }

    /// 查詢指定 `MountId` 是否存活（0GC）。
    pub fn is_mount_live(&self, mount: MountId) -> bool {
        self.mounts
            .iter()
            .flatten()
            .any(|m| m.id == mount && m.state == MountLifecycle::Live)
    }

    /// 取得掛載綁定的來源作用域識別（供彈層跟隨來源主題使用，INV-44）。
    pub fn mount_scope(&self, mount: MountId) -> Option<ScopeId> {
        self.mounts
            .iter()
            .flatten()
            .find(|m| m.id == mount && m.state == MountLifecycle::Live)
            .and_then(|m| m.scope)
    }

    /// 卸載指定元件（冪等）：立即失效舊回呼並釋放槽位（INV-04、INV-13）。
    pub fn unmount(&mut self, mount: MountId) -> bool {
        for slot in &mut self.mounts {
            if let Some(entry) = slot
                && entry.id == mount
            {
                if entry.state == MountLifecycle::Live {
                    self.live_mount_count = self.live_mount_count.saturating_sub(1);
                }
                *slot = None;
                return true;
            }
        }
        false
    }

    /// <summary>在接受邊界核對視窗、仍存活的來源與必填識別，避免跨窗或重掛後的舊輸入佔用佇列。</summary>
    fn accepts_source(&self, intent: ComponentIntent) -> bool {
        use ComponentIntent::*;
        match intent {
            ButtonActivated {
                window,
                mount,
                action,
                request,
            } => {
                window == self.id
                    && self.is_mount_live(mount)
                    && action.is_valid()
                    && request.is_valid()
            }
            FormSubmitted {
                window,
                mount,
                action,
                ..
            } => window == self.id && self.is_mount_live(mount) && action.is_valid(),
            SelectionActionPrepared { window, mount, .. }
            | ManipulationCommitted { window, mount, .. }
            | ValueProposed { window, mount, .. } => window == self.id && self.is_mount_live(mount),
            OverlayDismissed {
                window, overlay, ..
            } => window == self.id && overlay.is_valid(),
            FocusChanged {
                window,
                previous,
                current,
            } => {
                // 焦點來源可能已經卸載，此時仍須允許把焦點還給有效目標。
                window == self.id
                    && previous.is_none_or(|m| m.is_valid())
                    && current.is_none_or(|m| self.is_mount_live(m))
            }
            ShortcutTriggered { window, action } => window == self.id && action.is_valid(),
        }
    }

    /// 排入非可合併意圖至預留佇列：關閉中／已關閉／失敗視窗拒絕，滿載回傳 `QuotaExhausted`（INV-07、INV-19）。
    pub fn enqueue_intent(&mut self, intent: ComponentIntent) -> Result<(), BricksError> {
        if self.state != WindowLifecycle::Active || self.health == HealthState::Failed {
            return Err(BricksError::stale("window.closed"));
        }
        if !self.accepts_source(intent) {
            return Err(BricksError::stale("intent.stale_source"));
        }
        if self.pending_intents.len() >= self.intent_limit {
            return Err(BricksError::quota("intent.queue_full"));
        }
        self.pending_intents.push_back(intent);
        self.accepted_intents = self.accepted_intents.saturating_add(1);
        Ok(())
    }

    /// <summary>接收器就緒後才移出一筆，讓宿主在進入回呼前結束對整個會話的可變借用。</summary>
    pub fn take_intent(&mut self) -> Option<ComponentIntent> {
        let intent = self.pending_intents.pop_front()?;
        self.delivered_intents = self.delivered_intents.saturating_add(1);
        Some(intent)
    }

    /// <summary>每輪只處理開始時已接受的指定筆數。接收器中止時，尚未交付的尾端仍在原佇列。</summary>
    pub fn drain_batch(&mut self, sink: &mut dyn IntentSink, limit: usize) -> usize {
        let count = limit.min(self.pending_intents.len());
        for _ in 0..count {
            if let Some(intent) = self.take_intent() {
                sink.dispatch(intent);
            }
        }
        count
    }

    /// <summary>在不持有內部可變借用衝突的前提下逐筆移出預配置佇列，分派本輪全部意圖（INV-08、0GC）。</summary>
    pub fn drain_intents(&mut self, sink: &mut dyn IntentSink) -> usize {
        self.drain_batch(sink, usize::MAX)
    }

    /// 開始關閉視窗（冪等）：停止新建掛載，進入 `Closing` 並推進關閉世代。
    pub fn begin_close(&mut self) {
        if matches!(
            self.state,
            WindowLifecycle::Closing | WindowLifecycle::Closed
        ) {
            return;
        }
        self.state = WindowLifecycle::Closing;
        self.live_mount_count = 0;
        self.close_generation = self.close_generation.saturating_add(1);
        for entry in self.mounts.iter_mut().flatten() {
            entry.state = MountLifecycle::Closing;
        }
    }

    /// <summary>完成所有掛載與資源清理並進入 `Closed` 終態。無宿主可移交的未交付意圖顯式標記 `Abandoned`（INV-23）。</summary>
    /// 有宿主時等待交付及所有清理證據。回傳值只表示新增拋棄數，完整進度由 state 與 close_progress 查詢。
    pub fn finish_close(&mut self) -> usize {
        self.begin_close();
        if self.cleanup.blocks_close(self.pending_intents.len()) {
            return 0;
        }
        self.mounts.fill(None);
        self.live_mount_count = 0;
        let abandoned = self.pending_intents.len();
        self.abandoned_intents += abandoned;
        self.pending_intents.clear();
        self.state = WindowLifecycle::Closed;
        abandoned
    }

    /// 以新 `WindowId` 零配置重用已 `Closed` 的視窗槽位（不重用舊 `WindowId`，不觸發堆積配置）。
    fn reset_for_reuse(&mut self, new_id: WindowId) {
        self.id = new_id;
        self.last_mount = MountId::INVALID;
        self.state = WindowLifecycle::Active;
        self.health = HealthState::Healthy;
        self.mounts.fill(None);
        self.live_mount_count = 0;
        self.pending_intents.clear();
        self.abandoned_intents = 0;
        self.accepted_intents = 0;
        self.delivered_intents = 0;
        self.cleanup.reset();
        self.close_generation = 0;
    }

    /// 緊急失效（供 `Drop` 使用）：釋放掛載與標記未交付意圖為 `Abandoned`，不偽造 `Closed`（§3.3）。
    fn emergency_abandon(&mut self) -> usize {
        self.begin_close();
        self.mounts.fill(None);
        self.live_mount_count = 0;
        let abandoned = self.pending_intents.len();
        self.abandoned_intents += abandoned;
        self.pending_intents.clear();
        abandoned
    }
}

/// <summary>Bricks 執行期根擁有者，保證線性生命週期 `Creating → Running → Quiescing → Closed`。</summary>
#[derive(Debug)]
pub struct Runtime {
    pub id: RuntimeId,
    pub(crate) instance: u64,
    state: RuntimeState,
    health: HealthState,
    budget: RuntimeBudget,
    window_alloc: IdAllocator,
    mount_alloc: IdAllocator,
    request_alloc: IdAllocator,
    windows: Vec<WindowSession>,
    diagnostics: Vec<Diagnostic>,
    // 僅累加已換代的槽位。目前仍可查詢的視窗由會話保存各自的數量。
    retired: CloseProgress,
    host: Option<HostLink>,
    diagnostic_overflow: usize,
}

impl Runtime {
    /// 建立並預熱固定容量執行期（冷配置階段）。
    pub fn new(budget: RuntimeBudget) -> Result<Self, BricksError> {
        Self::with_allocators(
            budget,
            IdAllocator::new(),
            IdAllocator::new(),
            IdAllocator::new(),
            IdAllocator::new(),
        )
    }

    /// 供配額測試注入自訂配置器。
    pub fn with_allocators(
        budget: RuntimeBudget,
        mut runtime_alloc: IdAllocator,
        window_alloc: IdAllocator,
        mount_alloc: IdAllocator,
        request_alloc: IdAllocator,
    ) -> Result<Self, BricksError> {
        let id = RuntimeId::from_raw(runtime_alloc.next_raw()?)
            .ok_or_else(|| BricksError::quota("runtime.id_exhausted"))?;
        Ok(Self {
            id,
            instance: NEXT_RUNTIME
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
                .map_err(|_| BricksError::quota("runtime.instance_exhausted"))?,
            state: RuntimeState::Running,
            health: HealthState::Healthy,
            budget,
            window_alloc,
            mount_alloc,
            request_alloc,
            windows: reserve(budget.max_windows)?,
            diagnostics: reserve(budget.max_diagnostics)?,
            retired: CloseProgress::default(),
            host: None,
            diagnostic_overflow: 0,
        })
    }

    pub const fn state(&self) -> RuntimeState {
        self.state
    }

    pub const fn health(&self) -> HealthState {
        self.health
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// <summary>即使呼叫端透過視窗會話單獨關閉，查詢也立即包含該筆。已重用的世代另計，避免重複加總。</summary>
    pub const fn abandoned_intents_total(&self) -> usize {
        let mut total = self.retired.abandoned;
        let windows = self.windows.as_slice();
        let mut index = 0;
        while index < windows.len() {
            total = total.saturating_add(windows[index].abandoned_intents);
            index += 1;
        }
        total
    }

    /// <summary>在槽位重用或整體結案時輸出一次原因。來源視窗已自行完成關閉時仍保留它的歷史計數。</summary>
    fn report_abandoned(&mut self, index: usize) {
        let window = &self.windows[index];
        let count = window.abandoned_intents;
        if count > 0 {
            self.record_diagnostic(Diagnostic::new(
                ErrorKind::StaleHandle,
                "intent.abandoned_on_close",
                window.id.raw(),
                count as u64,
            ));
        }
    }

    /// 建立新視窗會話：優先零配置回收已 `Closed` 槽位（並分配永不重用的新 `WindowId`），同時存活滿載才回傳 `QuotaExhausted`。
    pub fn create_window(&mut self) -> Result<WindowId, BricksError> {
        self.try_create_window(|_| Ok(())).map(|(id, ())| id)
    }

    pub fn window(&self, id: WindowId) -> Option<&WindowSession> {
        self.windows.iter().find(|w| w.id == id)
    }

    pub fn window_mut(&mut self, id: WindowId) -> Option<&mut WindowSession> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    /// 在指定視窗掛載新元件（0GC）。
    pub fn mount(
        &mut self,
        window: WindowId,
        scope: Option<ScopeId>,
    ) -> Result<MountId, BricksError> {
        if self.state != RuntimeState::Running {
            return Err(BricksError::stale("runtime.not_running"));
        }
        let win = self
            .windows
            .iter_mut()
            .find(|w| w.id == window)
            .ok_or_else(|| BricksError::stale("window.not_found"))?;
        // 呼叫端也可能曾用 WindowSession::mount 指定自己的配置器，切回根執行期時跳過該前綴。
        let mut mounts = self.mount_alloc;
        mounts.advance_past(win.last_mount);
        let mount = win.mount(&mut mounts, scope)?;
        self.mount_alloc = mounts;
        Ok(mount)
    }

    /// <summary>以局部副本預演編號與動作槽，只有意圖真正入列才一起提交。失效和滿載不消耗最後一個請求號。</summary>
    pub(crate) fn activate_button(
        &mut self,
        window: WindowId,
        slot: &mut crate::ActionSlot,
    ) -> Result<RequestId, BricksError> {
        if self.state != RuntimeState::Running {
            return Err(BricksError::stale("runtime.not_running"));
        }
        let mut requests = self.request_alloc;
        let request = requests.next_id::<RequestId>()?;
        let mut next = *slot;
        next.activate(false, request)?;
        let session = self
            .window_mut(window)
            .ok_or_else(|| BricksError::stale("window.not_found"))?;
        session.enqueue_intent(ComponentIntent::ButtonActivated {
            window,
            mount: next.mount,
            action: next.action,
            request,
        })?;
        self.request_alloc = requests;
        *slot = next;
        Ok(request)
    }

    /// 配置新的非同步請求識別（永不回繞）。
    pub fn next_request_id(&mut self) -> Result<RequestId, BricksError> {
        if self.state != RuntimeState::Running {
            return Err(BricksError::stale("runtime.not_running"));
        }
        RequestId::from_raw(self.request_alloc.next_raw()?)
            .ok_or_else(|| BricksError::quota("request.id_exhausted"))
    }

    /// <summary>記錄固定容量診斷（不配置額外記憶體）。相容原有呼叫方式，拒絕數可獨立檢查。</summary>
    pub fn record_diagnostic(&mut self, diag: Diagnostic) {
        let _ = self.try_record_diagnostic(diag);
    }

    /// <summary>依設定的邏輯容量接受診斷，預留向量可能有較多實體空間。滿載時原記錄不變，另以飽和計數保留遺漏筆數。</summary>
    pub fn try_record_diagnostic(&mut self, diag: Diagnostic) -> Result<(), BricksError> {
        if self.diagnostics.len() >= self.budget.max_diagnostics {
            self.diagnostic_overflow = self.diagnostic_overflow.saturating_add(1);
            return Err(BricksError::quota("diagnostic.full"));
        }
        self.diagnostics.push(diag);
        Ok(())
    }

    /// <summary>診斷容量為零時仍可查詢拒絕總數。計數達到最大值後不回繞。</summary>
    pub const fn diagnostic_overflow_count(&self) -> usize {
        self.diagnostic_overflow
    }

    /// 明確關閉流程第一階段：進入 `Quiescing`，停止新建並開始視窗清理。
    pub fn begin_shutdown(&mut self) {
        if self.state == RuntimeState::Closed {
            return;
        }
        self.state = RuntimeState::Quiescing;
        for win in &mut self.windows {
            win.begin_close();
        }
    }

    /// <summary>明確關閉流程第二階段。排空可安全交付意圖且所有視窗結案後，執行期進入 `Closed`。</summary>
    /// 若接收器展開則中止該輪。請查閱視窗健康狀態與診斷，用獨立接收器接管失敗視窗並繼續關閉。
    pub fn finish_shutdown(&mut self, sink: Option<&mut dyn IntentSink>) {
        if self.state == RuntimeState::Closed {
            return;
        }
        self.begin_shutdown();
        if let Some(sink) = sink {
            for index in 0..self.windows.len() {
                let win = &self.windows[index];
                // 失敗視窗的餘項由獨立接管者處理，禁止再次呼叫該視窗的原接收器。
                if win.health == HealthState::Failed || win.state == WindowLifecycle::Closed {
                    continue;
                }
                // 同一接收器可能供多個視窗共用。失敗當輪不可繼續使用，保留其餘視窗的待交付項。
                if self.deliver_batch(index, sink, usize::MAX).is_err() {
                    return;
                }
            }
        }
        for win in &mut self.windows {
            win.finish_close();
        }
        if self
            .windows
            .iter()
            .any(|win| win.state() != WindowLifecycle::Closed)
        {
            return;
        }
        for index in 0..self.windows.len() {
            self.report_abandoned(index);
        }
        self.state = RuntimeState::Closed;
        self.publish_report();
    }
}

/// <summary>未顯式關閉即 Drop：僅執行零配置緊急失效，不執行應用回呼，不偽造 Closed（INV-23、§3.3）。</summary>
impl Drop for Runtime {
    fn drop(&mut self) {
        if self.state == RuntimeState::Closed {
            return;
        }
        // 不再重用槽位。若無接收端，緊急終態只寫入仍隸屬此執行期的會話，不進行應用回呼。
        self.emergency_transfer();
    }
}
