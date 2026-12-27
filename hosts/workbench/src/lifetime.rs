//! 桌面應用共用的單視窗生命週期。宿主保留執行期，工作台和原生訂閱各自保留一份存活憑據。
//! 回呼只讀取失效旗標。所有清理確認都在宿主事件邊界由單一寫入者執行。
use super::{Screen, Workbench};
use bricks_behavior::{
    CleanupKind, CleanupTicket, CloseProgress, EmergencyInbox, Runtime, RuntimeBudget, RuntimeState,
};
use bricks_tokens::{BricksError, WindowId};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};

/// <summary>框架證實不再公開視窗的方式。關閉請求本身無法取得這個終態。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRemoval {
    EventLoopReturned,
    NativeDestroyed,
    RemovedFromRegistry,
}

impl WindowRemoval {
    /// <summary>固定的證據名稱，驗證時逐程序比對實際退出路徑。</summary>
    fn label(self) -> &'static str {
        match self {
            Self::EventLoopReturned => "事件迴圈返回",
            Self::NativeDestroyed => "原生銷毀",
            Self::RemovedFromRegistry => "視窗清單移除",
        }
    }
}

/// <summary>與宿主物件或訂閱回呼一起持有。不可複製，釋放時不執行應用邏輯。</summary>
#[derive(Debug)]
#[must_use]
pub struct WindowLease {
    _live: Arc<()>,
}

/// <summary>工作台只取得停收資格與存活憑據，不延長宿主生存時間。</summary>
#[derive(Debug)]
pub(super) struct WindowBinding {
    gate: Weak<AtomicBool>,
    _lease: WindowLease,
}

impl Drop for WindowBinding {
    /// <summary>框架可能直接釋放模型。同步使新訂閱失效，不在析構中執行清理或推測視窗已關閉。</summary>
    fn drop(&mut self) {
        if let Some(gate) = self.gate.upgrade() {
            gate.store(false, Ordering::Release);
        }
    }
}

#[derive(Debug)]
struct Tracked {
    ticket: CleanupTicket,
    owner: Weak<()>,
}

/// <summary>每個獨立桌面視窗持有一個執行期，分別追蹤業務模型、原生訂閱、工作者退出與宿主釋放。</summary>
#[derive(Debug)]
pub struct DesktopWindow {
    runtime: Runtime,
    inbox: EmergencyInbox,
    id: WindowId,
    gate: Arc<AtomicBool>,
    node: CleanupTicket,
    removed: Option<WindowRemoval>,
    tracked: Vec<Tracked>,
    subscriptions: usize,
    resources: usize,
    workers: usize,
}

impl DesktopWindow {
    // 單一工作台的終身憑據。僅追蹤隨視窗持有的資源，短期控制項由各框架自行管理。
    const LIMIT: usize = 8;

    /// <summary>在公開視窗前建好工作台，失敗時不留下可操作的掛載。</summary>
    pub fn open(screen: Screen) -> Result<(Self, Workbench), BricksError> {
        Self::create(|| Workbench::open(screen))
    }

    /// <summary>使用相同的建立程序讀取獨立資料目錄，供嵌入及回歸測試。</summary>
    pub fn at(
        screen: Screen,
        directory: std::path::PathBuf,
    ) -> Result<(Self, Workbench), BricksError> {
        Self::create(|| Workbench::at(screen, directory))
    }

    /// <summary>將一般命令留在工作台同步裁決。僅為一個工作台掛載和一組關閉控制記錄保留容量。</summary>
    fn create(
        build: impl FnOnce() -> Result<Workbench, BricksError>,
    ) -> Result<(Self, Workbench), BricksError> {
        let (mut runtime, inbox) = Runtime::with_host(
            RuntimeBudget {
                max_windows: 1,
                max_mounts_per_window: 1,
                max_intents_per_window: 0,
                max_diagnostics: 4,
            },
            Self::LIMIT,
        )?;
        let (id, mut model) = runtime.try_create_window(|_| build())?;
        runtime.mount(id, None)?;
        let node = runtime
            .window(id)
            .and_then(|w| w.host_ticket())
            .ok_or_else(|| BricksError::invalid("desktop.node"))?;
        let mut host = Self {
            runtime,
            inbox,
            id,
            gate: Arc::new(AtomicBool::new(true)),
            node,
            removed: None,
            tracked: Vec::with_capacity(Self::LIMIT),
            subscriptions: 0,
            resources: 0,
            workers: 0,
        };
        model.binding = Some(WindowBinding {
            gate: Arc::downgrade(&host.gate),
            _lease: host.track_resource()?,
        });
        Ok((host, model))
    }

    /// <summary>框架適配器與執行期使用同一視窗識別。</summary>
    pub const fn id(&self) -> WindowId {
        self.id
    }

    /// <summary>在連接原生訊號前取得憑據，移入實際的訂閱回呼。</summary>
    pub fn track_subscription(&mut self) -> Result<WindowLease, BricksError> {
        self.track(CleanupKind::Subscription)
    }

    /// <summary>保留額外的視窗資源，例如原生樣式或網頁狀態。</summary>
    pub fn track_resource(&mut self) -> Result<WindowLease, BricksError> {
        self.track(CleanupKind::Resource)
    }

    /// <summary>啟動工作前預留清理票，持有至實際退出。取消、完成或移除視窗均不可提早歸還。</summary>
    pub fn track_worker(&mut self) -> Result<WindowLease, BricksError> {
        self.track(CleanupKind::Worker)
    }

    /// <summary>在取得清理票後建立一份強引用。帳本只保留弱引用，不能阻止實際擁有者退出。</summary>
    fn track(&mut self, kind: CleanupKind) -> Result<WindowLease, BricksError> {
        if !self.gate.load(Ordering::Acquire) {
            return Err(BricksError::stale("desktop.closing"));
        }
        self.collect()?;
        let ticket = self
            .runtime
            .window_mut(self.id)
            .ok_or_else(|| BricksError::stale("desktop.window"))?
            .track_cleanup(kind)?;
        let live = Arc::new(());
        self.tracked.push(Tracked {
            ticket,
            owner: Arc::downgrade(&live),
        });
        let count = match kind {
            CleanupKind::Subscription => &mut self.subscriptions,
            CleanupKind::Resource => &mut self.resources,
            CleanupKind::Worker => &mut self.workers,
        };
        *count = count.saturating_add(1);
        Ok(WindowLease { _live: live })
    }

    /// <summary>只有強引用已經歸零才歸還票。弱引用不可能使已釋放的物件復活。</summary>
    fn collect(&mut self) -> Result<(), BricksError> {
        for index in (0..self.tracked.len()).rev() {
            if self.tracked[index].owner.strong_count() == 0 {
                if !self.runtime.acknowledge_cleanup(self.tracked[index].ticket) {
                    return Err(BricksError::invalid("desktop.cleanup"));
                }
                self.tracked.swap_remove(index);
            }
        }
        Ok(())
    }

    /// <summary>關閉先失效，仍持有工作台的原生回呼不得再編輯、確認或發布。</summary>
    pub fn begin_close(&mut self) {
        self.gate.store(false, Ordering::Release);
        self.runtime.begin_shutdown();
    }

    /// <summary>由框架的實際移除通知或事件迴圈返回處呼叫，不能從關閉請求直接確認。</summary>
    pub fn confirm_removed(&mut self, proof: WindowRemoval) -> Result<(), BricksError> {
        self.begin_close();
        if let Some(first) = self.removed {
            if first != proof {
                return Err(BricksError::invalid("desktop.proof_changed"));
            }
            return Ok(());
        }
        if !self.runtime.acknowledge_cleanup(self.node) {
            return Err(BricksError::invalid("desktop.node"));
        }
        self.removed = Some(proof);
        Ok(())
    }

    /// <summary>每次查詢會先核對實際存活數，避免把解除訂閱請求當成釋放。</summary>
    pub fn progress(&mut self) -> Result<CloseProgress, BricksError> {
        if !self.gate.load(Ordering::Acquire) {
            self.begin_close();
        }
        self.collect()?;
        Ok(self.runtime.close_progress())
    }

    /// <summary>缺少宿主銷毀或仍有存活物件就保留原帳本，呼叫者可在下一安全回合重試。</summary>
    pub fn finish(&mut self, report: bool) -> Result<(), BricksError> {
        if self.runtime.state() == RuntimeState::Closed {
            return Ok(());
        }
        self.begin_close();
        let progress = self.progress()?;
        let proof = self
            .removed
            .ok_or_else(|| BricksError::invalid("desktop.host_pending"))?;
        if progress != CloseProgress::default() {
            return Err(BricksError::invalid("desktop.resources_pending"));
        }
        self.runtime.finish_shutdown(None);
        let receipt = self
            .inbox
            .monitor()
            .report()
            .ok_or_else(|| BricksError::invalid("desktop.no_receipt"))?;
        let win = self
            .runtime
            .window(self.id)
            .ok_or_else(|| BricksError::invalid("desktop.no_window"))?;
        if receipt.state != RuntimeState::Closed
            || receipt.transferred
            || receipt.diagnostic.is_some()
            || receipt.progress != progress
            || win.close_generation() != 1
            || win.live_mount_count() != 0
        {
            return Err(BricksError::invalid("desktop.incomplete"));
        }
        if report {
            if self.workers > 0 {
                println!("工作者退出 {} 未結案 0", self.workers);
            }
            println!(
                "視窗結案 {} 世代 {} 資源 {} 訂閱 {} 未結案 0",
                proof.label(),
                win.close_generation(),
                self.resources,
                self.subscriptions
            );
        }
        Ok(())
    }
}

impl Workbench {
    /// <summary>未綁定的純工作台可獨立操作，桌面工作台另核對宿主存活與失效旗標。</summary>
    pub fn accepts_input(&self) -> bool {
        !self.native_busy && self.window_open()
    }

    /// <summary>原生換色期間暫停命令，但宿主仍能判斷關窗是否已經發生。</summary>
    pub(super) fn window_open(&self) -> bool {
        !self.closing
            && self.binding.as_ref().is_none_or(|link| {
                link.gate
                    .upgrade()
                    .is_some_and(|gate| gate.load(Ordering::Acquire))
            })
    }

    /// <summary>收到關閉時立即停止命令與編輯，撤銷尚未確認的匯出或還原，不觸發檔案操作。</summary>
    pub fn stop_input(&mut self) {
        self.closing = true;
        if let Some(link) = &self.binding
            && let Some(gate) = link.gate.upgrade()
        {
            gate.store(false, Ordering::Release);
        }
        self.settings.retire_interactions();
        self.records.store.close();
        self.retire_prompt();
    }
}
