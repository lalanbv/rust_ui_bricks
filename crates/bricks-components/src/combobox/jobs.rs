//! 完整執行期的搜尋工作。先保留終態位置，交回終態和工作者退出後才回收。
use super::{ComboboxOption, ComboboxPage, ControlledCombobox, EditError, EditStamp};
use bricks_behavior::completion::{CompletionPool, CompletionTicket, Terminal};
use bricks_tokens::{BricksError, RequestId};

/// <summary>送給供應者的憑據，不持有欄位、候選或發布權。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchJob {
    source: EditStamp,
    completion: CompletionTicket,
}

/// <summary>每個掛載使用獨立的工作池。更換或卸載欄位後仍須保留舊池直到所有工作退出。</summary>
#[derive(Debug)]
pub struct ComboboxJobs<const N: usize> {
    pool: CompletionPool<N>,
    active: Option<SearchJob>,
    sequence: u64,
    closing: bool,
    mount: bricks_tokens::MountId,
}

impl<const N: usize> ComboboxJobs<N> {
    /// <summary>與單一掛載綁定，不能將舊工作轉給另一個欄位。</summary>
    pub fn new(mount: bricks_tokens::MountId) -> Result<Self, BricksError> {
        if !mount.is_valid() {
            return Err(BricksError::invalid("combobox.jobs.mount"));
        }
        Ok(Self {
            pool: CompletionPool::new()?,
            active: None,
            sequence: 0,
            closing: false,
            mount,
        })
    }

    /// <summary>新編輯、失焦或取消後即可撤銷原工作。舊供應者仍佔據位置直到退出。</summary>
    pub fn cancel(&mut self) {
        if let Some(job) = self.active.take() {
            self.pool.settle(job.completion, Terminal::Cancelled);
        }
    }

    /// <summary>去抖後使用原查詢票申請工作。重複、晚到與滿載均不會啟動供應者。</summary>
    pub fn start<T: Default + AsRef<str>>(
        &mut self,
        state: &mut ControlledCombobox<'_, T>,
        source: EditStamp,
    ) -> Result<SearchJob, EditError> {
        if self.closing {
            return Err(EditError::Disabled);
        }
        if source.mount() != self.mount {
            return Err(EditError::ForeignMount);
        }
        if state.field().request().map(|r| r.0) != Some(source) {
            return Err(EditError::Stale);
        }
        if self.active.is_some_and(|job| job.source == source) {
            return Err(EditError::Unchanged);
        }
        self.cancel();
        // 先試算下一個號碼，僅在完成位置確實可用後才推進。
        let reservation = self
            .sequence
            .checked_add(1)
            .and_then(RequestId::from_raw)
            .and_then(|id| self.pool.reserve(id).ok().map(|slot| (id, slot)));
        let Some((id, completion)) = reservation else {
            state.resolve(source.propose(None), &mut [])?;
            return Err(EditError::Exhausted);
        };
        self.sequence = id.raw();
        let job = SearchJob { source, completion };
        self.active = Some(job);
        Ok(job)
    }

    /// <summary>只讓首個合法終態嘗試發布。即使尚未通知取消，來源版次也會阻擋舊頁。</summary>
    pub fn complete<'a, T: Default + AsRef<str>>(
        &mut self,
        job: SearchJob,
        state: &mut ControlledCombobox<'a, T>,
        rows: Option<&'a [ComboboxOption<'a>]>,
        scratch: &mut [u64],
    ) -> Result<ComboboxPage, EditError> {
        if state.field().stamp().mount() != self.mount {
            return Err(EditError::ForeignMount);
        }
        if self.active != Some(job) || !self.pool.settle(job.completion, Terminal::Completed) {
            return Err(EditError::Stale);
        }
        self.active = None;
        state.resolve(job.source.propose(rows), scratch)
    }

    /// <summary>供應者確定退出才交還一次。可早於結果抵達。</summary>
    pub fn exited(&mut self, job: SearchJob) -> bool {
        self.pool.worker_exited(job.completion)
    }

    /// <summary>卸載先停收並撤銷發布。之後只須交還工作退出，不再需要原欄位。</summary>
    pub fn close(&mut self) {
        self.active = None;
        self.closing = true;
        self.pool.begin_close();
    }

    /// <summary>包含取消後供應者仍未退出的位置。</summary>
    pub const fn occupied(&self) -> usize {
        self.pool.occupied()
    }

    /// <summary>可以安全釋放掛載專用的工作資源。</summary>
    pub const fn closed(&self) -> bool {
        self.pool.is_closed()
    }
}
