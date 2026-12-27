//! 查詢票、分頁邊界與有界的游標接續。票只可由發出請求的列表結案。
use super::{BricksError, Continuity, Hash, ListStore, QueryTicket, RequestId, next_revision};
use core::sync::atomic::{AtomicU64, Ordering};

// 列表可在不同執行期從同一集合號和請求號開始。只在首次簽發時分配一次。
static NEXT_LIST: AtomicU64 = AtomicU64::new(1);

/// <summary>一次實際工作使用的載入種類。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadingKind {
    Initial,
    Refresh,
    Retry,
    NextPage,
}

/// <summary>在途工作與舊內容分開，避免把取消或失敗顯示成搜尋無結果。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentStatus {
    NotLoaded,
    Current,
    Refreshing,
    Stale,
    Failed,
}

/// <summary>供介面一次讀取的查詢狀態。只有成功且沒有可見列時才回報空結果。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryState {
    pub loading: Option<LoadingKind>,
    pub content: ContentStatus,
    pub empty: bool,
    pub cancelled: bool,
    pub closed: bool,
}

/// <summary>進行中只持有一份取代或接續票。載入失敗後保留上次可安全顯示的資料。</summary>
#[derive(Debug)]
pub(super) struct Queries {
    active: Option<QueryTicket>,
    serial: u64,
    last: Option<QueryTicket>,
    status: ContentStatus,
    cancelled: bool,
    previous_request: Option<RequestId>,
}
impl Queries {
    /// <summary>未載入與成功零列有不同起始狀態。</summary>
    pub(super) const fn new() -> Self {
        Self {
            active: None,
            serial: 0,
            last: None,
            status: ContentStatus::NotLoaded,
            cancelled: false,
            previous_request: None,
        }
    }
    /// <summary>本地權威快照也會結束上次請求的發布權。</summary>
    pub(super) fn published(&mut self) {
        self.reordered();
        self.status = ContentStatus::Current;
        self.cancelled = false;
    }
    /// <summary>較新導覽使在途請求與接續鏈都失效。</summary>
    pub(super) fn reordered(&mut self) {
        self.active = None;
        self.last = None;
    }
    /// <summary>原內容只供過渡顯示時不得直接執行業務動作。</summary>
    pub(super) fn require_current(&self) -> Result<(), BricksError> {
        if self.status != ContentStatus::Current || self.active.is_some() {
            return Err(BricksError::stale("list.needs_refresh"));
        }
        Ok(())
    }
}

/// <summary>一般列表與大型借用列表共用不回繞的掛載序號。只在冷建立時分配。</summary>
pub(super) fn next_owner() -> Result<u64, BricksError> {
    let mut current = NEXT_LIST.load(Ordering::Relaxed);
    loop {
        let next = current
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("list.mount_exhausted"))?;
        match NEXT_LIST.compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(owner) => {
                return Ok(owner);
            }
            Err(actual) => {
                current = actual;
            }
        }
    }
}

impl<K: Copy + Eq + Ord + Hash, const N: usize> ListStore<K, N> {
    /// <summary>首次需要跨回呼核對時才取得掛載身分，保持常數建構與搬移語義。</summary>
    pub(super) fn bind_owner(&mut self) -> Result<(), BricksError> {
        self.ensure_open()?;
        if self.owner == 0 {
            self.owner = next_owner()?;
        }
        Ok(())
    }

    /// <summary>讀取仍有權發布的查詢。舊完成通知不能清除較新工作的忙碌狀態。</summary>
    pub const fn current_query(&self) -> Option<QueryTicket> {
        self.query.active
    }
    /// <summary>換頁保留已發布資料及選取。先保證新身分可用，再撤銷在途工作、樹與候選操作權，舊票只能由應用回收。</summary>
    pub fn remount(&mut self) -> Result<u64, BricksError> {
        self.ensure_open()?;
        let owner = next_owner()?;
        if let Some(ticket) = self.current_query() {
            self.cancel_query(ticket);
        }
        self.query.reordered();
        self.owner = owner;
        self.anchor = None;
        self.focus = super::ListFocus::Outside;
        Ok(owner)
    }

    /// <summary>過期錯誤在重試時仍可辨認。初始載入沒有舊內容可呈現。</summary>
    pub fn query_state(&self) -> QueryState {
        let loading = self.query.active.map(|ticket| ticket.kind);
        let content = if loading.is_some() && self.query.status == ContentStatus::Current {
            ContentStatus::Refreshing
        } else {
            self.query.status
        };
        QueryState {
            loading,
            content,
            empty: !self.closed && content == ContentStatus::Current && self.order_len == 0,
            cancelled: self.query.cancelled,
            closed: self.closed,
        }
    }

    /// <summary>先檢查所有限額。拒絕請求時不會提前撤回已有的合法票。</summary>
    fn issue(
        &mut self,
        request: RequestId,
        kind: LoadingKind,
        changed: bool,
        parent: Option<QueryTicket>,
    ) -> Result<QueryTicket, BricksError> {
        if !request.is_valid() {
            return Err(BricksError::invalid("list.invalid_request"));
        }
        self.bind_owner()?;
        let serial = next_revision(self.query.serial)?;
        let condition_revision = if changed {
            next_revision(self.condition_revision)?
        } else {
            self.condition_revision
        };
        let page = match parent {
            Some(t) => t
                .page
                .checked_add(1)
                .ok_or_else(|| BricksError::quota("list.page_limit"))?,
            None => 0,
        };
        let ticket = QueryTicket {
            request,
            condition_revision,
            serial,
            owner: self.owner,
            collection: self.collection_id,
            base_collection: self.collection_revision,
            base_order: self.order_revision,
            parent: parent.map(|t| t.request),
            page,
            kind,
        };
        self.condition_revision = condition_revision;
        self.query.serial = serial;
        self.query.active = Some(ticket);
        self.query.previous_request = Some(request);
        self.query.cancelled = false;
        if parent.is_none() {
            self.query.last = None;
        }
        Ok(ticket)
    }

    /// <summary>查詢條件變更並發起單一取代查詢票（INV-34）。關閉或耗盡後舊介面僅回傳無發布權的票。</summary>
    pub fn begin_query(&mut self, request: RequestId) -> QueryTicket {
        self.try_begin_query(request, true).unwrap_or(QueryTicket {
            request,
            condition_revision: self.condition_revision,
            owner: 0,
            serial: 0,
            collection: self.collection_id,
            base_collection: self.collection_revision,
            base_order: self.order_revision,
            parent: None,
            page: 0,
            kind: LoadingKind::Initial,
        })
    }

    /// <summary>應用核對正規化條件後傳入是否變更。相同條件的一般更新保留條件版次，仍簽發獨立請求。</summary>
    pub fn try_begin_query(
        &mut self,
        request: RequestId,
        changed: bool,
    ) -> Result<QueryTicket, BricksError> {
        let kind = if self.collection_revision == 1 {
            LoadingKind::Initial
        } else {
            LoadingKind::Refresh
        };
        self.issue(request, kind, changed, None)
    }

    /// <summary>明確重試保留原條件，必須使用新請求號，且不能覆蓋另一份進行中工作。</summary>
    pub fn retry_query(&mut self, request: RequestId) -> Result<QueryTicket, BricksError> {
        if self.query.active.is_some()
            || self.query.previous_request == Some(request)
            || !(self.query.cancelled
                || matches!(
                    self.query.status,
                    ContentStatus::Stale | ContentStatus::Failed
                ))
        {
            return Err(BricksError::invalid("list.retry_unavailable"));
        }
        self.issue(request, LoadingKind::Retry, false, None)
    }

    /// <summary>核對原掛載、完整請求、權威集合與導覽。選取及視口必須使用接受當下的資料。</summary>
    fn accepts(&self, ticket: QueryTicket) -> bool {
        !self.closed
            && self.query.active == Some(ticket)
            && ticket.owner == self.owner
            && ticket.collection == self.collection_id
            && ticket.condition_revision == self.condition_revision
            && ticket.base_collection == self.collection_revision
            && ticket.base_order == self.order_revision
    }

    /// <summary>只撤回發布資格，不假設外部工作已停止。</summary>
    pub fn cancel_query(&mut self, ticket: QueryTicket) -> bool {
        if !self.accepts(ticket) {
            return false;
        }
        self.query.active = None;
        self.query.cancelled = true;
        true
    }

    /// <summary>錯誤只結束原請求，既有內容保留並標記過期。</summary>
    pub fn fail_query(&mut self, ticket: QueryTicket) -> bool {
        if !self.accepts(ticket) {
            return false;
        }
        self.query.active = None;
        self.query.status = if self.collection_revision == 1 {
            ContentStatus::Failed
        } else {
            ContentStatus::Stale
        };
        true
    }

    /// <summary>關閉不消耗新配額，未交付的提議、動作和晚到回覆一律失效。</summary>
    pub fn close(&mut self) {
        self.closed = true;
        self.query.reordered();
        self.clear_anchor();
        self.current_row = None;
        self.focus = super::ListFocus::Outside;
    }

    /// <summary>驗收非同步查詢回應。先原子驗證集合與排序皆合法再提交，失敗不破壞現行集合（INV-34）。</summary>
    pub fn accept_query_result(
        &mut self,
        ticket: QueryTicket,
        incoming_rows: &[(K, bool)],
        incoming_order: &[K],
    ) -> Result<bool, BricksError> {
        self.accept_snapshot(
            ticket,
            incoming_rows,
            incoming_order,
            Continuity::Continuous,
        )
    }

    /// <summary>可明確指定整份權威資料取代。舊票先被拒絕，不驗證或複製它帶來的候選。</summary>
    pub fn accept_snapshot(
        &mut self,
        ticket: QueryTicket,
        rows: &[(K, bool)],
        order: &[K],
        continuity: Continuity,
    ) -> Result<bool, BricksError> {
        if ticket.parent.is_some() || !self.accepts(ticket) {
            return Ok(false);
        }
        self.finish_page(ticket, rows, order, continuity)
    }

    /// <summary>接收一份已核對來源的候選。格式錯誤也只結案一次，必須重新請求。</summary>
    fn finish_page(
        &mut self,
        ticket: QueryTicket,
        rows: &[(K, bool)],
        order: &[K],
        continuity: Continuity,
    ) -> Result<bool, BricksError> {
        if let Err(err) = self.commit_snapshot(rows, continuity, Some(order)) {
            self.fail_query(ticket);
            return Err(err);
        }
        self.query.last = Some(ticket);
        Ok(true)
    }
}

/// <summary>實際資料筆數與供應者總數提示分開。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TotalHint {
    Unknown,
    AtLeast(usize),
    Exact(usize),
}

/// <summary>頁碼從零開始。只在偏移分頁才有頁大小與可計算的總頁數。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageMode {
    All,
    Offset { index: usize, size: usize },
    Cursor { loaded: usize },
}

/// <summary>顯示從一開始的實際首末序號。零列不顯示虛構序號。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRange {
    pub first: Option<usize>,
    pub last: Option<usize>,
    pub pages: Option<usize>,
    pub total: TotalHint,
}

impl PageMode {
    /// <summary>驗證偏移與實際回覆長度。未知總數與下限都不能推算最後一頁。</summary>
    pub fn range(self, count: usize, total: TotalHint) -> Result<PageRange, BricksError> {
        let (offset, pages) = match self {
            Self::All => (0, None),
            Self::Cursor { loaded } => (loaded, None),
            Self::Offset { index, size } => {
                if size == 0 || count > size {
                    return Err(BricksError::invalid("list.page_size"));
                }
                let offset = index
                    .checked_mul(size)
                    .ok_or_else(|| BricksError::quota("list.page_offset"))?;
                (
                    offset,
                    if let TotalHint::Exact(n) = total {
                        Some(n.div_ceil(size))
                    } else {
                        None
                    },
                )
            }
        };
        let end = offset
            .checked_add(count)
            .ok_or_else(|| BricksError::quota("list.page_end"))?;
        if count > 0 && matches!(total,TotalHint::Exact(n) if n<end) {
            return Err(BricksError::invalid("list.page_total"));
        }
        let (first, last) = if count == 0 {
            (None, None)
        } else {
            (Some(offset + 1), Some(end))
        };
        Ok(PageRange {
            first,
            last,
            pages,
            total,
        })
    }
}

/// <summary>外部提供的有界不透明游標。除錯輸出只顯示長度。</summary>
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CursorToken<const B: usize> {
    bytes: [u8; B],
    len: usize,
}
impl<const B: usize> core::fmt::Debug for CursorToken<B> {
    /// <summary>不得輸出供應者游標或其前綴。</summary>
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("CursorToken")
            .field("len", &self.len)
            .finish_non_exhaustive()
    }
}
impl<const B: usize> CursorToken<B> {
    /// <summary>超長時拒絕完整值，禁止截斷成另一個有效位置。</summary>
    pub fn new(bytes: &[u8]) -> Result<Self, BricksError> {
        if bytes.is_empty() || bytes.len() > B {
            return Err(BricksError::invalid("list.cursor_length"));
        }
        let mut token = Self {
            bytes: [0; B],
            len: bytes.len(),
        };
        token.bytes[..bytes.len()].copy_from_slice(bytes);
        Ok(token)
    }
    /// <summary>只有供應者接入層需要讀取原始內容。</summary>
    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// <summary>同時只能有一個後續位置或明確終點。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageContinuation<const B: usize> {
    More(CursorToken<B>),
    End,
}

/// <summary>外部持有固定容量的游標歷史，避免所有純本機列表都負擔遠端分頁空間。</summary>
#[derive(Debug)]
pub struct CursorChain<const B: usize, const P: usize> {
    parent: QueryTicket,
    seen: [Option<CursorToken<B>>; P],
    len: usize,
    next: PageContinuation<B>,
}

impl<K: Copy + Eq + Ord + Hash, const N: usize> ListStore<K, N> {
    /// <summary>根頁與第一個接續位置一同發布。通過後才可提交後續頁。</summary>
    pub fn accept_cursor_root<const B: usize, const P: usize>(
        &mut self,
        ticket: QueryTicket,
        rows: &[(K, bool)],
        order: &[K],
        next: PageContinuation<B>,
    ) -> Result<CursorChain<B, P>, BricksError> {
        if ticket.parent.is_some() || !self.accepts(ticket) {
            return Err(BricksError::stale("list.cursor_root"));
        }
        let mut chain = CursorChain {
            parent: ticket,
            seen: [None; P],
            len: 0,
            next,
        };
        if let PageContinuation::More(token) = next {
            if P == 0 {
                self.fail_query(ticket);
                return Err(BricksError::quota("list.cursor_history"));
            }
            chain.seen[0] = Some(token);
            chain.len = 1;
        }
        self.finish_page(ticket, rows, order, Continuity::Continuous)?;
        Ok(chain)
    }

    /// <summary>外部取得的游標只與本次請求配對。單一接續在途時拒絕重複載入。</summary>
    pub fn begin_next_page<const B: usize, const P: usize>(
        &mut self,
        chain: &CursorChain<B, P>,
        request: RequestId,
    ) -> Result<(QueryTicket, CursorToken<B>), BricksError> {
        if self.query.last != Some(chain.parent)
            || self.query.active.is_some()
            || self.query.previous_request == Some(request)
        {
            return Err(BricksError::stale("list.cursor_chain"));
        }
        let PageContinuation::More(token) = chain.next else {
            return Err(BricksError::invalid("list.cursor_end"));
        };
        Ok((
            self.issue(request, LoadingKind::NextPage, false, Some(chain.parent))?,
            token,
        ))
    }

    /// <summary>追加供應者順序，不重新排序。跨頁重複鍵、循環游標或超限都保留上一份資料。</summary>
    pub fn accept_next_page<const B: usize, const P: usize>(
        &mut self,
        chain: &mut CursorChain<B, P>,
        ticket: QueryTicket,
        rows: &[(K, bool)],
        next: PageContinuation<B>,
    ) -> Result<bool, BricksError> {
        if !self.accepts(ticket)
            || self.query.last != Some(chain.parent)
            || ticket.parent != Some(chain.parent.request)
        {
            return Ok(false);
        }
        if let PageContinuation::More(token) = next {
            if chain.seen[..chain.len].contains(&Some(token)) {
                self.fail_query(ticket);
                return Err(BricksError::invalid("list.cursor_cycle"));
            }
            if chain.len == P {
                self.fail_query(ticket);
                return Err(BricksError::quota("list.cursor_history"));
            }
        }
        if rows.len() > N - self.row_len {
            self.fail_query(ticket);
            return Err(BricksError::quota("list.max_rows"));
        }
        // 零列接續允許前進，但不虛構鍵、不改資料版次，仍須使舊請求失效。
        if let Some(&(seed, _)) = rows.first() {
            let mut combined = [(seed, false); N];
            let mut order = [seed; N];
            for (slot, row) in combined
                .iter_mut()
                .zip(self.rows[..self.row_len].iter().flatten())
            {
                *slot = (row.key, row.eligible);
            }
            for (slot, &key) in order
                .iter_mut()
                .zip(self.order[..self.order_len].iter().flatten())
            {
                *slot = key;
            }
            for (i, &row) in rows.iter().enumerate() {
                combined[self.row_len + i] = row;
                order[self.order_len + i] = row.0;
            }
            self.finish_page(
                ticket,
                &combined[..self.row_len + rows.len()],
                &order[..self.order_len + rows.len()],
                Continuity::Continuous,
            )?;
        } else {
            self.query.published();
            self.query.last = Some(ticket);
        }
        if let PageContinuation::More(token) = next {
            chain.seen[chain.len] = Some(token);
            chain.len += 1;
        }
        chain.next = next;
        chain.parent = ticket;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bricks_tokens::CollectionId;

    /// <summary>LIST-N。請求號與資料版次耗盡時保留最後一張合法票，撤銷與關閉不再發號。</summary>
    #[test]
    fn exhausted_list_keeps_cancellation_and_close() -> Result<(), BricksError> {
        let mut store = ListStore::<u32, 1>::new(CollectionId::try_from(1)?);
        store.publish_collection(&[(1, true)])?;
        store.publish_order(&[1])?;
        assert!(store.toggle_row(1, false));
        store.query.serial = u64::MAX - 2;
        let ticket = store.try_begin_query(RequestId::try_from(3)?, true)?;
        assert!(
            store
                .try_begin_query(RequestId::try_from(4)?, true)
                .is_err()
        );
        let invalid = store.begin_query(RequestId::try_from(4)?);
        assert!(!store.accept_query_result(invalid, &[], &[])?);
        assert_eq!(store.current_query(), Some(ticket));
        assert!(store.cancel_query(ticket));
        store.navigation_publication = u64::MAX - 1;
        assert!(store.publish_collection(&[]).is_err());
        assert!(store.is_selected(1));
        store.selection_revision = u64::MAX - 1;
        assert!(!store.toggle_row(1, false));
        store.clear_selection();
        assert_eq!(store.selected_count(), 0);
        store.close();
        assert!(store.query_state().closed);
        Ok(())
    }
}
