//! 在進入宿主前結束視窗與佇列的借用。回呼失敗時只隔離直接受影響的會話。
//! 此處只能捕捉 Rust 允許展開的錯誤，無法恢復程序中止或跨語言例外。
use super::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// <summary>將可展開的宿主失敗轉成固定錯誤。不得在診斷中複製錯誤文字或原始負載。</summary>
/// 適用於沒有視窗會話借用權的原生訊號。呼叫者仍須自行停止受影響的視窗，已有執行期時優先使用 run_host_callback。
pub fn guard<T>(callback: impl FnOnce() -> Result<T, BricksError>) -> Result<T, BricksError> {
    match catch_unwind(AssertUnwindSafe(callback)) {
        Ok(result) => result,
        Err(payload) => {
            // 自訂負載的析構也可能失敗。僅在第二次展開時放棄其新負載，避免再次執行未知析構。
            if let Err(secondary) = catch_unwind(AssertUnwindSafe(|| {
                drop(payload);
            })) {
                std::mem::forget(secondary);
            }
            Err(BricksError::host_failure("host.callback_unwind"))
        }
    }
}

impl Runtime {
    /// <summary>先取得冷配置與唯一識別，再讓宿主建立未公開的資源。成功後才一次發布視窗。</summary>
    /// 建立者應以局部擁有者依序取得資源，失敗時由 Rust 反序釋放。已外洩的識別即使建立失敗也不重用。
    pub fn try_create_window<T>(
        &mut self,
        build: impl FnOnce(WindowId) -> Result<T, BricksError>,
    ) -> Result<(WindowId, T), BricksError> {
        if self.state != RuntimeState::Running {
            return Err(BricksError::stale("runtime.not_running"));
        }
        let reusable_idx = self
            .windows
            .iter()
            .position(|w| w.state == WindowLifecycle::Closed);
        if reusable_idx.is_none() && self.windows.len() >= self.budget.max_windows {
            return Err(BricksError::quota("runtime.max_windows"));
        }
        let win_id = self.window_alloc.next_id::<WindowId>()?;
        let candidate = if reusable_idx.is_none() {
            Some(WindowSession::new(
                win_id,
                self.budget,
                self.instance,
                self.host.as_ref().map(|link| link.capacity),
            )?)
        } else {
            None
        };
        let resources = guard(|| build(win_id)).inspect_err(|err| {
            self.record_diagnostic(Diagnostic::new(
                err.kind,
                "host.creation_failed",
                win_id.raw(),
                0,
            ));
        })?;
        if let Some(idx) = reusable_idx {
            // 必須先取得新識別才可離開舊世代。申請失敗保留原視窗與原計數。
            self.report_abandoned(idx);
            self.retired.add(self.windows[idx].close_progress());
            self.windows[idx].reset_for_reuse(win_id);
        } else if let Some(window) = candidate {
            self.windows.push(window);
        }
        Ok((win_id, resources))
    }

    /// <summary>執行可能失敗的原生操作。宿主失敗或回呼展開時立即停止此視窗的新工作。</summary>
    /// 參數驗證等可恢復錯誤不改變健康狀態。宿主應在最外層原生回呼內呼叫此方法。
    pub fn run_host_callback<T>(
        &mut self,
        id: WindowId,
        callback: impl FnOnce() -> Result<T, BricksError>,
    ) -> Result<T, BricksError> {
        if !self
            .window(id)
            .is_some_and(|w| w.state == WindowLifecycle::Active)
        {
            return Err(BricksError::stale("window.not_active"));
        }
        guard(callback).inspect_err(|error| {
            if error.kind == ErrorKind::HostFailure {
                self.isolate(id, "host.callback_failed");
            }
        })
    }

    /// <summary>只在第一次失敗時記錄診斷，所有清理票仍由原宿主持有。</summary>
    fn isolate(&mut self, id: WindowId, code: &'static str) {
        if let Some(win) = self.window_mut(id)
            && win.health != HealthState::Failed
        {
            win.health = HealthState::Failed;
            win.begin_close();
            let generation = win.close_generation;
            self.record_diagnostic(Diagnostic::new(
                ErrorKind::HostFailure,
                code,
                id.raw(),
                generation,
            ));
        }
    }

    /// <summary>逐筆移出後立即進入接收器。失敗的那筆已交付，未交付尾端留給獨立接管者。</summary>
    pub fn dispatch_guarded(
        &mut self,
        id: WindowId,
        sink: &mut dyn IntentSink,
        limit: usize,
    ) -> Result<usize, BricksError> {
        self.dispatch_ready(id, sink, limit, |_| Ok(true))
    }

    /// <summary>每筆出列前先由接收端確認能立即接手。暫時滿載回傳 Ok(false)，停止本批並保留隊首。</summary>
    /// <remarks>就緒檢查只能嘗試保留下一個位置，不得阻塞或執行業務。成功後立即進入唯一的
    /// IntentSink::dispatch。尚未進入接收器的項目在檢查失敗後仍待交付，已交付的前綴可查 close_progress。
    /// 宿主應在下一個安全回合重試。關閉期間以 with_host 保留未交付項，待清空再確認結案。</remarks>
    pub fn dispatch_ready<S: IntentSink + ?Sized>(
        &mut self,
        id: WindowId,
        sink: &mut S,
        limit: usize,
        ready: impl FnMut(&mut S) -> Result<bool, BricksError>,
    ) -> Result<usize, BricksError> {
        let index = self
            .windows
            .iter()
            .position(|win| {
                win.id == id
                    && win.health != HealthState::Failed
                    && win.state != WindowLifecycle::Closed
            })
            .ok_or_else(|| BricksError::stale("window.unavailable"))?;
        self.deliver_ready(index, sink, limit, ready)
    }

    /// <summary>只在失敗隔離後交給新的接收器。此操作不恢復視窗資格，也不重送造成失敗的那筆。</summary>
    pub fn recover_pending(
        &mut self,
        id: WindowId,
        replacement: &mut dyn IntentSink,
        limit: usize,
    ) -> Result<usize, BricksError> {
        self.recover_ready(id, replacement, limit, |_| Ok(true))
    }

    /// <summary>隔離後由獨立接管者逐筆確認可用空間。滿載只暫停交付，不解除失敗隔離。</summary>
    pub fn recover_ready<S: IntentSink + ?Sized>(
        &mut self,
        id: WindowId,
        replacement: &mut S,
        limit: usize,
        ready: impl FnMut(&mut S) -> Result<bool, BricksError>,
    ) -> Result<usize, BricksError> {
        let index = self
            .windows
            .iter()
            .position(|win| {
                win.id == id
                    && win.health == HealthState::Failed
                    && win.state == WindowLifecycle::Closing
            })
            .ok_or_else(|| BricksError::stale("window.not_isolated"))?;
        self.deliver_ready(index, replacement, limit, ready)
    }

    /// <summary>已取得槽位後每筆只取一次佇列，進入接收器時不保留視窗借用。</summary>
    pub(super) fn deliver_batch(
        &mut self,
        index: usize,
        sink: &mut dyn IntentSink,
        limit: usize,
    ) -> Result<usize, BricksError> {
        self.deliver_ready(index, sink, limit, |_| Ok(true))
    }

    /// <summary>先截取本批可交付數。就緒檢查在出列前進行，故障時保留該筆，進入分派後故障則不重送。</summary>
    fn deliver_ready<S: IntentSink + ?Sized>(
        &mut self,
        index: usize,
        sink: &mut S,
        limit: usize,
        mut ready: impl FnMut(&mut S) -> Result<bool, BricksError>,
    ) -> Result<usize, BricksError> {
        let id = self.windows[index].id;
        let count = limit.min(self.windows[index].pending_intent_count());
        for offset in 0..count {
            let available = guard(|| ready(sink)).inspect_err(|error| {
                if error.kind == ErrorKind::HostFailure {
                    self.isolate(id, "host.readiness_failed");
                }
            })?;
            if !available {
                return Ok(offset);
            }
            let Some(intent) = self.windows[index].take_intent() else {
                return Ok(offset);
            };
            guard(|| {
                sink.dispatch(intent);
                Ok(())
            })
            .inspect_err(|_| {
                self.isolate(id, "host.dispatch_failed");
            })?;
        }
        Ok(count)
    }
}
