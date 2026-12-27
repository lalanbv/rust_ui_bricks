//! 有實體宿主的執行期在冷建立時獨立預留緊急移交位置。所有權只轉移一次。
//! 宿主銷毀、工作者退出及訂閱解除分開記錄，不用單一關閉通知推論全部完成。
use super::*;
use std::sync::{Arc, Mutex, OnceLock, Weak};

// 僅有一方能寫入。發布前讀端看不到內層，寫端不取鎖，取回時不在鎖內處理意圖。
type TransferSlot = OnceLock<Mutex<Option<Runtime>>>;

/// <summary>宿主節點本身有獨立保留位。其他清理由建立資源的一方取得與歸還。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupKind {
    Worker,
    Subscription,
    Resource,
}

/// <summary>同槽再次使用時序號不同。宿主本身以獨立位置表示，不耗用一般清理容量。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CleanupTicket {
    instance: u64,
    window: WindowId,
    slot: Option<(usize, u64)>,
}

/// <summary>關閉進度只提供可驗證的計數，不保存宿主物件、欄位內容或回呼。</summary>
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CloseProgress {
    pub hosts: usize,
    pub workers: usize,
    pub subscriptions: usize,
    pub resources: usize,
    pub pending: usize,
    pub delivered: usize,
    pub abandoned: usize,
    pub accepted: usize,
}

impl CloseProgress {
    /// <summary>累計範圍包含已換代的視窗。極端長時執行時各欄位只可飽和。</summary>
    pub(super) fn add(&mut self, other: Self) {
        self.hosts = self.hosts.saturating_add(other.hosts);
        self.workers = self.workers.saturating_add(other.workers);
        self.subscriptions = self.subscriptions.saturating_add(other.subscriptions);
        self.resources = self.resources.saturating_add(other.resources);
        self.pending = self.pending.saturating_add(other.pending);
        self.delivered = self.delivered.saturating_add(other.delivered);
        self.abandoned = self.abandoned.saturating_add(other.abandoned);
        self.accepted = self.accepted.saturating_add(other.accepted);
    }
}

/// <summary>每視窗固定容量清理表。只有建立新槽位才需要配置，世代重用和關閉不配置。</summary>
#[derive(Debug)]
pub(super) struct WindowCleanup {
    instance: u64,
    hosted: bool,
    host_pending: bool,
    slots: Vec<Option<(u64, CleanupKind)>>,
    serial: u64,
    occupied: usize,
}

impl WindowCleanup {
    /// <summary>零額度仍可記錄必需的宿主銷毀。純核心視窗不保留宿主引用。</summary>
    pub(super) fn new(instance: u64, capacity: Option<usize>) -> Result<Self, BricksError> {
        let mut slots = reserve(capacity.unwrap_or_default())?;
        slots.resize(capacity.unwrap_or_default(), None);
        Ok(Self {
            instance,
            hosted: capacity.is_some(),
            host_pending: capacity.is_some(),
            slots,
            serial: 0,
            occupied: 0,
        })
    }

    /// <summary>只可重用已結案的槽位，舊票會被新視窗識別拒絕。</summary>
    pub(super) fn reset(&mut self) {
        self.host_pending = self.hosted;
        self.serial = 0;
        self.occupied = 0;
        self.slots.fill(None);
    }

    /// <summary>一般佇列滿載不影響清理。宿主仍存在時拒絕直接拋棄待交付的意圖。</summary>
    pub(super) const fn blocks_close(&self, pending: usize) -> bool {
        self.host_pending || self.occupied != 0 || (self.hosted && pending != 0)
    }
}

impl WindowSession {
    /// <summary>保留自動取得的宿主銷毀票。只有真正銷毀或確認不再公開後方可回報。</summary>
    pub fn host_ticket(&self) -> Option<CleanupTicket> {
        self.cleanup.host_pending.then_some(CleanupTicket {
            instance: self.cleanup.instance,
            window: self.id,
            slot: None,
        })
    }

    /// <summary>先為工作或訂閱預留清理位置，再取得宿主資源。建立失敗也須歸還該票。</summary>
    pub fn track_cleanup(&mut self, kind: CleanupKind) -> Result<CleanupTicket, BricksError> {
        if self.state != WindowLifecycle::Active || !self.cleanup.hosted {
            return Err(BricksError::stale("cleanup.inactive"));
        }
        let table = &mut self.cleanup;
        let index = table
            .slots
            .iter()
            .position(Option::is_none)
            .ok_or_else(|| BricksError::quota("cleanup.full"))?;
        let serial = table
            .serial
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("cleanup.exhausted"))?;
        table.serial = serial;
        table.slots[index] = Some((serial, kind));
        table.occupied += 1;
        Ok(CleanupTicket {
            instance: table.instance,
            window: self.id,
            slot: Some((index, serial)),
        })
    }

    /// <summary>與實際資源分別結案。主動取消不等於工作者已退出，對應票必須保留至退出回報。</summary>
    fn acknowledge(&mut self, ticket: CleanupTicket) -> bool {
        let table = &mut self.cleanup;
        if ticket.instance != table.instance
            || ticket.window != self.id
            || self.state == WindowLifecycle::Closed
        {
            return false;
        }
        if let Some((index, serial)) = ticket.slot {
            let Some(slot) = table.slots.get_mut(index) else {
                return false;
            };
            if !slot.is_some_and(|(id, _)| id == serial) {
                return false;
            }
            *slot = None;
            table.occupied -= 1;
            return true;
        }
        if self.state != WindowLifecycle::Closing || !table.host_pending {
            return false;
        }
        table.host_pending = false;
        true
    }

    /// <summary>允許在等待宿主和工作者的任意時刻讀取阻擋項與意圖帳目。</summary>
    pub fn close_progress(&self) -> CloseProgress {
        let mut status = CloseProgress {
            hosts: usize::from(self.cleanup.host_pending),
            accepted: self.accepted_intents,
            delivered: self.delivered_intents,
            pending: self.pending_intents.len(),
            abandoned: self.abandoned_intents,
            ..CloseProgress::default()
        };
        for (_, kind) in self.cleanup.slots.iter().flatten() {
            match kind {
                CleanupKind::Worker => status.workers += 1,
                CleanupKind::Subscription => status.subscriptions += 1,
                CleanupKind::Resource => status.resources += 1,
            }
        }
        status
    }

    /// <summary>同一視窗從第一次關閉到最後一項清理完成只推進一代。</summary>
    pub const fn close_generation(&self) -> u64 {
        self.close_generation
    }
}

/// <summary>最後可核對的狀態。宿主停止時未證實的資源維持原數，不能以記憶體釋放替代。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShutdownReport {
    pub state: RuntimeState,
    pub progress: CloseProgress,
    pub transferred: bool,
    pub diagnostic: Option<Diagnostic>,
}

/// <summary>獨立唯讀終態收據。只持有固定資料，不延長視窗、佇列與移交接收器的生命。</summary>
#[derive(Debug, Clone)]
pub struct ShutdownMonitor(Arc<OnceLock<ShutdownReport>>);

impl ShutdownMonitor {
    /// <summary>尚在移交或等待清理時沒有結案報告。</summary>
    pub fn report(&self) -> Option<ShutdownReport> {
        self.0.get().copied()
    }
}

/// <summary>宿主保留的唯一移交接收端。由下一個安全回合主動取回，沒有背景工作或等待。</summary>
#[derive(Debug)]
pub struct EmergencyInbox {
    receiver: Arc<TransferSlot>,
    monitor: ShutdownMonitor,
}

impl EmergencyInbox {
    /// <summary>讀取移交的完整原始佇列，成功一次後接收端即不再有其他來源。</summary>
    pub fn try_take(&self) -> Option<Runtime> {
        self.receiver.get()?.try_lock().ok()?.take()
    }

    /// <summary>監看不等於宿主存活。停止接收後仍能檢查已拋棄的意圖與未確認清理。</summary>
    pub fn monitor(&self) -> ShutdownMonitor {
        self.monitor.clone()
    }
}

#[derive(Debug)]
pub(super) struct HostLink {
    sender: Weak<TransferSlot>,
    monitor: ShutdownMonitor,
    pub(super) capacity: usize,
    transferred: bool,
}

impl Runtime {
    /// <summary>為實體宿主建立執行期，冷啟動時保留單筆緊急通道和獨立終態紀錄。</summary>
    pub fn with_host(
        budget: RuntimeBudget,
        cleanup_slots_per_window: usize,
    ) -> Result<(Self, EmergencyInbox), BricksError> {
        let mut runtime = Self::new(budget)?;
        let receiver = Arc::new(TransferSlot::new());
        let monitor = ShutdownMonitor(Arc::new(OnceLock::new()));
        runtime.host = Some(HostLink {
            sender: Arc::downgrade(&receiver),
            monitor: monitor.clone(),
            capacity: cleanup_slots_per_window,
            transferred: false,
        });
        Ok((runtime, EmergencyInbox { receiver, monitor }))
    }

    /// <summary>不同執行期的相同視窗號不能互換清理票，換代後晚到的清理沒有作用。</summary>
    pub fn acknowledge_cleanup(&mut self, ticket: CleanupTicket) -> bool {
        self.instance == ticket.instance
            && self
                .window_mut(ticket.window)
                .is_some_and(|win| win.acknowledge(ticket))
    }

    /// <summary>保留已歸還視窗的意圖計數，以利核對累計接受數的守恆。</summary>
    pub fn close_progress(&self) -> CloseProgress {
        let mut status = self.retired;
        for window in &self.windows {
            status.add(window.close_progress());
        }
        status
    }

    /// <summary>明確完成或宿主無法接手時凍結一次結果。只記錄固定代碼，避免保留應用資料。</summary>
    pub(super) fn publish_report(&self) {
        if let Some(host) = &self.host {
            let progress = self.close_progress();
            let diagnostic = (self.state != RuntimeState::Closed).then(|| {
                Diagnostic::new(
                    ErrorKind::HostFailure,
                    "runtime.host_unavailable",
                    self.id.raw(),
                    progress.abandoned as u64,
                )
            });
            let _ = host.monitor.0.set(ShutdownReport {
                state: self.state,
                progress,
                transferred: host.transferred,
                diagnostic,
            });
        }
    }

    /// <summary>移走原有容器及清理表，不複製意圖。移交後執行期不再持有送端，無法再次移交。</summary>
    pub(super) fn emergency_transfer(&mut self) {
        self.begin_shutdown();
        if let Some(slot) = self
            .host
            .as_mut()
            .and_then(|link| std::mem::take(&mut link.sender).upgrade())
        {
            let mut host = self.host.take();
            if let Some(link) = &mut host {
                link.transferred = true;
            }
            let transfer = Self {
                id: self.id,
                instance: self.instance,
                state: self.state,
                health: self.health,
                budget: self.budget,
                window_alloc: self.window_alloc,
                mount_alloc: self.mount_alloc,
                request_alloc: self.request_alloc,
                windows: std::mem::take(&mut self.windows),
                diagnostics: std::mem::take(&mut self.diagnostics),
                retired: self.retired,
                diagnostic_overflow: self.diagnostic_overflow,
                host,
            };
            // 專屬單一送端只嘗試一次。接收端已停止時升級弱引用會失敗，直接走無宿主分支。
            // 若發布中宿主停止，最後一份槽位引用會釋放原執行期，不會再移交。
            let _ = slot.set(Mutex::new(Some(transfer)));
            return;
        }
        for win in &mut self.windows {
            win.emergency_abandon();
        }
        self.publish_report();
    }
}
