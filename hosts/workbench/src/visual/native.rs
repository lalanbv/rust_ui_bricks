//! 同步原生換膚。呼叫端在整個操作期間凍結控制項通知，直到新發布確定或視窗已隔離。
use super::*;
use bricks_behavior::runtime::guard_host_callback;
use bricks_tokens::PublicationId;
use std::cell::RefCell;

/// <summary>只有已安裝或已回復才能以新的發布恢復互動。隔離後保留最後正常模型供診斷。</summary>
#[derive(Debug, PartialEq, Eq)]
pub enum NativeResult {
    Unchanged,
    Installed(PublicationId),
    Rejected(BricksError),
    Recovered {
        rejected: PublicationId,
        restored: PublicationId,
        cause: BricksError,
    },
    Isolated(BricksError),
}

/// <summary>原生回呼可以讀取最後正常主題及要求關窗，不能在不可逆操作中插入第二筆輸入。</summary>
fn install<T>(
    model: &RefCell<Workbench>,
    proposal: &PreparedPublication,
    stage: &mut impl FnMut(&PublishedTheme) -> Result<T, BricksError>,
    apply: &mut impl FnMut(T) -> Result<(), BricksError>,
) -> Result<(), (bool, BricksError)> {
    let mut started = false;
    // 可逆準備只允許建立私有資源。交出資源執行 apply 前，最後一次核對視窗存活。
    guard_host_callback(|| {
        let parts = stage(&proposal.preview())?;
        if !model.borrow().window_open() {
            return Err(BricksError::stale("visual.window_closed"));
        }
        started = true;
        apply(parts)
    })
    .map_err(|error| (started, error))
}

impl Workbench {
    /// <summary>外觀命令先建立私有候選，再安裝到原生目標。其餘命令保持原有單次交付流程。</summary>
    /// 進入 apply 就視為可能改變原生節點。請將所有可逆檢查放入 stage，且不要保留模型借用。
    pub fn dispatch_native<T>(
        model: &RefCell<Self>,
        action: Action,
        mut stage: impl FnMut(&PublishedTheme) -> Result<T, BricksError>,
        mut apply: impl FnMut(T) -> Result<(), BricksError>,
    ) -> NativeResult {
        let update = {
            let mut state = model.borrow_mut();
            if !state.enabled(action) {
                return NativeResult::Unchanged;
            }
            match state.prepare_visual(action) {
                Ok(None) => {
                    state.dispatch(action);
                    return NativeResult::Unchanged;
                }
                Err(error) => {
                    state.reject_visual(action, error);
                    return NativeResult::Rejected(error);
                }
                Ok(Some(candidate)) => {
                    state.native_busy = true;
                    candidate
                }
            }
        };
        let rejected = update.proposal.publication_id();
        let trial = install(model, &update.proposal, &mut stage, &mut apply);
        let (restore, cause) = {
            let mut state = model.borrow_mut();
            if !state.window_open() {
                state.abort_visual(update);
                return state.isolate_visual(BricksError::stale("visual.window_closed"));
            }
            match trial {
                Ok(()) => {
                    state.native_busy = false;
                    return match state.commit_visual(update) {
                        Ok(()) => NativeResult::Installed(rejected),
                        Err(e) => state.isolate_visual(e),
                    };
                }
                Err((false, error)) => {
                    state.abort_visual(update);
                    state.native_busy = false;
                    state.reject_visual(action, error);
                    return NativeResult::Rejected(error);
                }
                Err((true, error)) => {
                    // 此時已有目標可能採用候選。不得再回報舊發布仍在使用，也不得重試業務動作。
                    state.pending_visual = None;
                    match state.visual_publisher().prepare_recovery(&update.proposal) {
                        Ok(proposal) => (proposal, error),
                        Err(e) => return state.isolate_visual(e),
                    }
                }
            }
        };
        let result = install(model, &restore, &mut stage, &mut apply);
        let mut state = model.borrow_mut();
        if let Err((_, error)) = result {
            state.visual_publisher().cancel_prepared(&restore);
            return state.isolate_visual(error);
        }
        if !state.window_open() {
            state.visual_publisher().cancel_prepared(&restore);
            return state.isolate_visual(BricksError::stale("visual.window_closed"));
        }
        match state.visual_publisher().commit_prepared(restore) {
            Ok(restored) => {
                state.native_busy = false;
                state.reject_visual(action, cause);
                NativeResult::Recovered {
                    rejected,
                    restored,
                    cause,
                }
            }
            Err(error) => state.isolate_visual(error),
        }
    }

    /// <summary>還原草稿失敗時清掉已回答的同一個提問，避免留下無法操作的模態狀態。</summary>
    fn reject_visual(&mut self, action: Action, error: BricksError) {
        if let Action::Reply(id, true) = action
            && self.prompt.as_ref().is_some_and(|p| p.id == id)
        {
            self.retire_prompt();
        }
        self.report(Err(error));
    }

    /// <summary>回復失敗或識別用盡時直接關閉輸入。視窗清理仍由原生宿主負責。</summary>
    fn isolate_visual(&mut self, error: BricksError) -> NativeResult {
        self.native_busy = false;
        self.stop_input();
        self.report(Err(error));
        NativeResult::Isolated(error)
    }
}
