//! 由單一寫入者仲裁工作完成、取消及工作者退出。佇列外的工作只帶識別，
//! 不取得發布權，也不能靠取消通知提前回收仍有工作者使用的位置。
use bricks_tokens::{BricksError, RequestId};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_POOL: AtomicU64 = AtomicU64::new(1);

/// <summary>不透明的完成位置，跨池和舊請求的訊息均無效。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompletionTicket {
    pool: u64,
    slot: usize,
    request: RequestId,
}

/// <summary>第一個贏得仲裁的訊息決定公開終態，後續訊息只負責清理。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terminal {
    Completed,
    Cancelled,
}

#[derive(Clone, Copy, Debug)]
struct Slot {
    request: RequestId,
    terminal: Option<Terminal>,
    exited: bool,
}

/// <summary>在開始工作前取得專屬位置，完成與退出可依任意順序到達。</summary>
#[derive(Debug)]
pub struct CompletionPool<const N: usize> {
    pool: u64,
    slots: [Option<Slot>; N],
    latest: RequestId,
    closing: bool,
    used: usize,
}

impl<const N: usize> CompletionPool<N> {
    /// <summary>冷建立時分配唯一世代，讓相同請求號的不同池互不影響。</summary>
    pub fn new() -> Result<Self, BricksError> {
        let pool = NEXT_POOL
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| BricksError::quota("completion.pool_exhausted"))?;
        Ok(Self {
            pool,
            slots: [None; N],
            latest: RequestId::INVALID,
            closing: false,
            used: 0,
        })
    }

    /// <summary>預留順序使用同一執行期新配發的請求號，回覆順序不受此限制。</summary>
    pub fn reserve(&mut self, request: RequestId) -> Result<CompletionTicket, BricksError> {
        if self.closing || !request.is_valid() || request <= self.latest {
            return Err(BricksError::stale("completion.unavailable"));
        }
        let slot = self
            .slots
            .iter()
            .position(Option::is_none)
            .ok_or_else(|| BricksError::quota("completion.full"))?;
        self.slots[slot] = Some(Slot {
            request,
            terminal: None,
            exited: false,
        });
        self.latest = request;
        self.used += 1;
        Ok(CompletionTicket {
            pool: self.pool,
            slot,
            request,
        })
    }

    /// <summary>成功取得終態回傳 true。只有完成贏得仲裁且目標仍有效時，呼叫端才可發布結果。</summary>
    pub fn settle(&mut self, ticket: CompletionTicket, terminal: Terminal) -> bool {
        let Some(slot) = self.lookup(ticket) else {
            return false;
        };
        if slot.terminal.is_some() {
            return false;
        }
        slot.terminal = Some(terminal);
        self.reclaim(ticket.slot);
        true
    }

    /// <summary>工作者確實不再使用任何資源時回報一次。先退出仍保留位置等待已在途的完成訊息。</summary>
    pub fn worker_exited(&mut self, ticket: CompletionTicket) -> bool {
        let Some(slot) = self.lookup(ticket) else {
            return false;
        };
        if slot.exited {
            return false;
        }
        slot.exited = true;
        self.reclaim(ticket.slot);
        true
    }

    /// <summary>停止新工作並取消無終態的位置。回傳本次新增取消數，不重複通知。</summary>
    pub fn begin_close(&mut self) -> usize {
        self.closing = true;
        let mut count = 0;
        for i in 0..N {
            if let Some(slot) = &mut self.slots[i]
                && slot.terminal.is_none()
            {
                slot.terminal = Some(Terminal::Cancelled);
                count += 1;
                self.reclaim(i);
            }
        }
        count
    }

    /// <summary>包含已取消但工作者未退出的資源數。</summary>
    pub const fn occupied(&self) -> usize {
        self.used
    }

    /// <summary>確認停止接收且完成責任全數歸還。</summary>
    pub const fn is_closed(&self) -> bool {
        self.closing && self.used == 0
    }

    /// <summary>除了索引，也必須核對本池世代與請求，拒絕重用位置的舊通知。</summary>
    fn lookup(&mut self, ticket: CompletionTicket) -> Option<&mut Slot> {
        if ticket.pool != self.pool {
            return None;
        }
        self.slots
            .get_mut(ticket.slot)?
            .as_mut()
            .filter(|slot| slot.request == ticket.request)
    }

    /// <summary>只有公開終態與退出均已確定才歸還一次。</summary>
    fn reclaim(&mut self, index: usize) {
        if self.slots[index].is_some_and(|slot| slot.terminal.is_some() && slot.exited) {
            self.slots[index] = None;
            self.used -= 1;
        }
    }
}
