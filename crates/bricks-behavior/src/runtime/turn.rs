//! 單一寫入者的有限批次。呼叫前先使強制關閉的掛載失效，工作佇列與回覆票仍由原擁有者管理。
use bricks_tokens::BricksError;

/// <summary>取消等控制工作先於完成仲裁。交付應用意圖和確認資源清理各有獨立額度。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkClass {
    Control,
    Completion,
    Input,
    Dispatch,
    Cleanup,
}

/// <summary>單輪開始時可處理的數量或實際消費數。只計入已就緒的項目，不含仍在執行的工作。</summary>
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WorkCounts {
    pub control: usize,
    pub completion: usize,
    pub input: usize,
    pub dispatch: usize,
    pub cleanup: usize,
}

/// <summary>獨立上限不互相借用。沒有該類工作的宿主傳入零筆就緒數即可。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnBudget(WorkCounts);

impl Default for TurnBudget {
    /// <summary>採用架構方案的首輪試算值。不同宿主可依量測結果於冷啟動時另設上限。</summary>
    fn default() -> Self {
        Self(WorkCounts {
            control: 8,
            completion: 16,
            input: 32,
            dispatch: 32,
            cleanup: 32,
        })
    }
}

impl TurnBudget {
    /// <summary>拒絕永久無法進展的額度，避免清理被設定為無限期延後。</summary>
    pub fn new(limits: WorkCounts) -> Result<Self, BricksError> {
        let WorkCounts {
            control,
            completion,
            input,
            dispatch,
            cleanup,
        } = limits;
        if [control, completion, input, dispatch, cleanup].contains(&0) {
            return Err(BricksError::invalid("turn.zero_budget"));
        }
        Ok(Self(limits))
    }

    /// <summary>依開始時的五個佇列長度執行一輪。回呼每次只移出該類最早的一筆，並回傳是否已消費。</summary>
    /// <remarks>遇到受阻的佇列須保留隊首並回傳假值，其他類別仍會執行。取消後失效的工作也要占一次消費，
    /// 不可先移除尾項或插入隊首，以免回呼中新增的命令越過本輪邊界。回呼須在有限時間內返回。</remarks>
    pub fn run(&self, ready: WorkCounts, mut service: impl FnMut(WorkClass) -> bool) -> WorkCounts {
        let mut done = WorkCounts::default();
        // 先複製所有類別的就緒數。同輪完成事件新產生的退出確認，最早只能在下一輪處理。
        for (kind, available, limit, consumed) in [
            (
                WorkClass::Control,
                ready.control,
                self.0.control,
                &mut done.control,
            ),
            (
                WorkClass::Completion,
                ready.completion,
                self.0.completion,
                &mut done.completion,
            ),
            (WorkClass::Input, ready.input, self.0.input, &mut done.input),
            (
                WorkClass::Dispatch,
                ready.dispatch,
                self.0.dispatch,
                &mut done.dispatch,
            ),
            (
                WorkClass::Cleanup,
                ready.cleanup,
                self.0.cleanup,
                &mut done.cleanup,
            ),
        ] {
            for _ in 0..available.min(limit) {
                if !service(kind) {
                    break;
                }
                *consumed += 1;
            }
        }
        done
    }
}
