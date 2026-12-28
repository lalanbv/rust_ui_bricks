//! 視窗只保留一個等待位置。計時器只負責喚醒主執行緒，判定和所有權轉移均在視窗鎖內。
use super::*;
use std::{sync::Arc, time::Duration};
use tauri::{AppHandle, async_runtime::JoinHandle, ipc::Channel};

/// <summary>建立視窗時選定等待預算，重送、排隊與個別掛載的回覆都不延長它。</summary>
struct RuntimeBudget {
    handshake: Duration,
    ack: Duration,
    observation: Duration,
}

impl Default for RuntimeBudget {
    /// <summary>依 8.6 的前置設定，握手五秒、兩個安裝階段各兩秒。</summary>
    fn default() -> Self {
        Self {
            handshake: Duration::from_secs(5),
            ack: Duration::from_secs(2),
            observation: Duration::from_secs(2),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Pending {
    page: String,
    request: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Stage {
    Handshake,
    Install(Pending),
    Observe(Pending),
}

/// <summary>一次只通知建立此頁的通道，沒有樣式、命令或業務資料。</summary>
#[derive(Clone, Serialize)]
pub(super) struct Notice {
    #[serde(flatten)]
    pending: Pending,
    expired: bool,
}

/// <summary>只在隔離資料的重排驗收選擇結束事件。一般執行不持有這項設定。</summary>
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LayoutExit {
    Close,
    Destroy,
}

#[derive(Default)]
pub(super) struct Watch {
    budget: RuntimeBudget,
    deadline: Option<tokio::time::Instant>,
    stage: Option<Arc<Stage>>,
    timer: Option<JoinHandle<()>>,
    channel: Option<Channel<Notice>>,
    pub(super) expired: bool,
    pub(super) probe: bool,
    pub(super) probe_layout: Option<LayoutExit>,
}

impl Drop for Watch {
    /// <summary>視窗建立失敗、提前銷毀或正常退出時都釋放唯一的等待。</summary>
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Watch {
    /// <summary>關窗劇本只觀察實際登記的計時工作與頁面通知管道。</summary>
    pub(super) fn observing(&self) -> bool {
        self.timer.is_some()
            && self.stage.is_some()
            && self.channel.is_some()
            && self.deadline.is_some()
    }

    /// <summary>分別核對所有等待資源，避免只撤銷一項就被判為全部完成。</summary>
    pub(super) fn cancelled(&self) -> bool {
        self.timer.is_none()
            && self.stage.is_none()
            && self.channel.is_none()
            && self.deadline.is_none()
            && !self.expired
    }

    /// <summary>先撤銷身分。即使舊喚醒已排入主執行緒，也不能改動後續等待。</summary>
    fn stop(&mut self) {
        self.stage = None;
        self.deadline = None;
        if let Some(timer) = self.timer.take() {
            timer.abort();
        }
    }

    /// <summary>整頁離開或視窗關閉時連同通知通道一起撤銷。</summary>
    pub(super) fn cancel(&mut self) {
        self.stop();
        self.channel = None;
        self.expired = false;
    }

    /// <summary>只排程一個有界喚醒，不在等待過程持有視窗鎖。到時必須回到主執行緒。</summary>
    fn arm(&mut self, app: &AppHandle, stage: Stage) {
        self.stop();
        let duration = match stage {
            Stage::Handshake => self.budget.handshake,
            Stage::Install(_) => self.budget.ack,
            Stage::Observe(_) => self.budget.observation,
        };
        let current = Arc::new(stage);
        self.stage = Some(Arc::clone(&current));
        let app = app.clone();
        let when = tokio::time::Instant::now() + duration;
        self.deadline = Some(when);
        self.timer = Some(tauri::async_runtime::spawn(async move {
            tokio::time::sleep_until(when).await;
            let target = app.clone();
            let _ = app.run_on_main_thread(move || {
                let state = target.state::<Mutex<ManagedWindow>>();
                let effect = state
                    .lock()
                    .ok()
                    .and_then(|mut w| w.wake(&current, &target));
                // 外部通道可能同步進入框架。傳送失敗仍由下一個期限收尾，不重新排查詢。
                if let Some((channel, notice)) = effect {
                    let _ = channel.send(notice);
                }
            });
        }));
    }

    /// <summary>導航起點取得新的等待身分，即使兩次都尚未建立頁面也不可混用。</summary>
    pub(super) fn starting(&mut self, app: &AppHandle) {
        self.arm(app, Stage::Handshake);
    }

    /// <summary>通道由目前主頁握手建立。失效的頁面不再收到新通知。</summary>
    pub(super) fn connected(&mut self, channel: Channel<Notice>) {
        self.stop();
        self.channel = Some(channel);
    }

    /// <summary>不讓同一輪的重送、第一份確認或遲到命令重設兩秒期限。</summary>
    fn tracks(&self, pending: &Pending) -> bool {
        matches!(self.stage.as_deref(), Some(Stage::Install(key) | Stage::Observe(key)) if key == pending)
    }
}

impl Session {
    /// <summary>只讀橋接器及本次安裝目標，不重新產生投影，也不消耗識別。</summary>
    fn installing(&self) -> Option<Pending> {
        let page = self.bridge.active_page_id()?;
        self.bridge.pending_installation(page)?;
        let ticket = &self.batch.as_ref()?.tickets()[0];
        Some(Pending {
            page: page.raw().to_string(),
            request: ticket.request.clone(),
        })
    }
}

impl ManagedWindow {
    /// <summary>主迴圈若因系統暫停而晚於期限，不能讓已排隊的握手或確認搶先通過。</summary>
    pub(super) fn expire_before_input(&mut self) {
        if self
            .install
            .deadline
            .is_some_and(|time| tokio::time::Instant::now() >= time)
            && let Some(current) = self.install.stage.clone()
            && matches!(*current, Stage::Handshake | Stage::Observe(_))
        {
            // 原生命令會同步回傳拒絕。第一段等待仍須由主執行緒發出唯一一次查詢。
            self.elapsed(&current);
        }
    }

    /// <summary>在握手及每個命令的同一個鎖區內更新等待。穩定後立刻撤銷。</summary>
    pub(super) fn synchronize(&mut self, app: &AppHandle) {
        if self.install.channel.is_none() {
            return;
        }
        match self.session.as_ref().and_then(Session::installing) {
            Some(key) if !self.install.tracks(&key) => self.install.arm(app, Stage::Install(key)),
            None => self.install.stop(),
            _ => {}
        }
    }

    /// <summary>以等待物件本身識別晚到工作，避免重載後同一穩定版或同階段誤用舊喚醒。</summary>
    fn elapsed(&mut self, current: &Arc<Stage>) -> Option<Notice> {
        if !self
            .install
            .stage
            .as_ref()
            .is_some_and(|v| Arc::ptr_eq(v, current))
        {
            return None;
        }
        self.install.stop();
        let session = self.active().ok()?;
        let (pending, expired) = match current.as_ref() {
            Stage::Handshake => {
                if session.bridge.active_page_id().is_none() {
                    self.install.expired = true;
                }
                return None;
            }
            Stage::Install(key) => (key, false),
            Stage::Observe(key) => (key, true),
        };
        if session.installing().as_ref() != Some(pending) {
            return None;
        }
        if expired {
            let page = session.bridge.active_page_id()?;
            if !session.bridge.fail_page(page) {
                return None;
            }
        }
        if self.install.probe {
            let action = if expired {
                "停止修改"
            } else {
                "查詢狀態"
            };
            println!("安裝{action} 頁 {} 請求 {}", pending.page, pending.request);
        }
        Some(Notice {
            pending: pending.clone(),
            expired,
        })
    }

    /// <summary>第一次到期只查詢一次，再到期進入受限狀態。只有重載或關窗才能解除。</summary>
    fn wake(&mut self, current: &Arc<Stage>, app: &AppHandle) -> Option<(Channel<Notice>, Notice)> {
        let notice = self.elapsed(current)?;
        if !notice.expired {
            self.install
                .arm(app, Stage::Observe(notice.pending.clone()));
        }
        Some((self.install.channel.clone()?, notice))
    }
}

#[cfg(test)]
mod tests;
