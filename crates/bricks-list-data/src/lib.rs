//! Rust UI Bricks 通用資料列表、跨頁選取、動作票、查詢競態與虛擬視口引擎（INV-31..36）。
//!
//! 整合 Ant Design / Element Plus / Naive UI / Arco / TDesign / Vuetify / TanStack Table 精華，
//! 全部熱路徑採固定容量 0GC 設計，支援穩定鍵與移除重加世代墓碑。

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "table")]
pub mod columns;
mod filter;
pub use filter::{
    AppliedFilterSet, FilterClause, FilterDraft, FilterOwnership, FilterProposal, Join, ValueOrder,
};
mod logical;
mod navigation;
pub use logical::{LogicalRows, RowAccess, RowMeasurement, RowSemantics, RowWindow};
#[cfg(feature = "table")]
mod ordering;
#[cfg(feature = "table")]
pub use ordering::{
    ComparatorId, NullOrder, SortExecution, SortKey, SortKind, SortRule, SortSpec, SortValue,
    TimeUnit,
};
mod query;
pub use navigation::{ListCommand, ListFocus, ListInput, ListOutcome};
mod selection;
pub use selection::{TreeCheck, TreeIndex, TreeLink, TreeSelection};
#[cfg(feature = "table")]
pub mod table;
pub mod viewport;
pub use query::{
    ContentStatus, CursorChain, CursorToken, LoadingKind, PageContinuation, PageMode, PageRange,
    QueryState, TotalHint,
};
pub use selection::{
    ScopeCommand, ScopeHeader, SelectionAction, SelectionChange, SelectionMode, SelectionProposal,
};

/// <summary>連續快照保留同鍵身分。完整取代則所有舊鍵分離，須由應用明確核對。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Continuity {
    Continuous,
    Replacement,
}

/// <summary>所有可參與票據驗證的版次都拒絕回繞，預留最大值給失效標記。</summary>
fn next_revision(value: u64) -> Result<u64, BricksError> {
    value
        .checked_add(1)
        .filter(|v| *v < u64::MAX)
        .ok_or_else(|| BricksError::quota("list.revision_exhausted"))
}

#[cfg(feature = "table")]
pub use columns::{
    ColumnDef, ColumnGeometry, ColumnKey, ColumnLayoutEngine, ColumnPin, ColumnResized,
    LockedColumn, ResizeMode, ResizePolicy, ResizePreview,
};
#[cfg(feature = "table")]
pub use table::{
    ColumnSort, PagePosition, SortDirection, TableColumnState, TableEngine, TablePagination,
};
pub use viewport::{VariableVirtualRange, VariableVirtualViewport};

use core::hash::Hash;

use bricks_tokens::{BricksError, CollectionId, RequestId, RowIncarnation};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderCheckState {
    Unchecked,
    Indeterminate,
    Checked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListNavKey {
    Up,
    Down,
    Home,
    End,
    ToggleCurrent,
    ExtendUp,
    ExtendDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionScope {
    CurrentPage,
    Filtered,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct RowEntry<K: Copy + Eq + Ord + Hash> {
    pub key: K,
    pub incarnation: RowIncarnation,
    pub eligible: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SelectedKey<K: Copy + Eq + Ord + Hash> {
    pub key: K,
    pub incarnation: RowIncarnation,
}

/// <summary>凍結批次動作的不可變目標摘要（僅含 Ready 項，INV-35）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionActionTicket<K: Copy + Eq + Ord + Hash, const MAX_TARGETS: usize> {
    pub collection: CollectionId,
    pub collection_revision: u64,
    pub selection_revision: u64,
    pub ready_count: usize,
    pub off_page_count: usize,
    pub excluded_disabled_count: usize,
    pub excluded_detached_count: usize,
    targets: [Option<SelectedKey<K>>; MAX_TARGETS],
}

impl<K: Copy + Eq + Ord + Hash, const MAX_TARGETS: usize> SelectionActionTicket<K, MAX_TARGETS> {
    pub fn ready_slice(&self) -> &[Option<SelectedKey<K>>] {
        &self.targets[..self.ready_count.min(MAX_TARGETS)]
    }
}

/// <summary>非同步查詢票：單一終態，晚到或條件版次過期結果零公開效果（INV-34）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryTicket {
    pub request: RequestId,
    pub condition_revision: u64,
    owner: u64,
    serial: u64,
    collection: CollectionId,
    base_collection: u64,
    base_order: u64,
    parent: Option<RequestId>,
    page: usize,
    kind: LoadingKind,
}

/// <summary>固定容量、零配置熱路徑的通用資料列表與選取核心。</summary>
pub struct ListStore<K: Copy + Eq + Ord + Hash, const MAX_ROWS: usize> {
    pub collection_id: CollectionId,
    rows: [Option<RowEntry<K>>; MAX_ROWS],
    row_len: usize,
    // 曾出現過並已移除的鍵之最後世代（用於同鍵重加時強制遞增世代，INV-31）
    tombstones: [Option<(K, u64)>; MAX_ROWS],
    tombstone_len: usize,
    // 當墓碑表滿載發生淘汰時的單調下界，保證任何重加鍵永不回退至舊世代（INV-31）
    tombstone_floor: u64,
    // 目前導覽順序（儲存 rows 索引或鍵）
    order: [Option<K>; MAX_ROWS],
    order_len: usize,
    // 選取集合（唯一鍵＋列世代）
    selected: [Option<SelectedKey<K>>; MAX_ROWS],
    selected_len: usize,
    // 範圍選取錨點（綁定 OrderRevision）
    anchor: Option<(K, u64)>,
    current_row: Option<K>,
    focus: ListFocus<K>,
    // 五個獨立版次
    collection_revision: u64,
    order_revision: u64,
    navigation_publication: u64,
    selection_revision: u64,
    condition_revision: u64,
    viewport_revision: u64,
    owner: u64,
    closed: bool,
    query: query::Queries,
    proposal_serial: u64,
    tree_revision: u64,
    filter_binding: u64,
    filter_revision: u64,
}

impl<K: Copy + Eq + Ord + Hash, const MAX_ROWS: usize> ListStore<K, MAX_ROWS> {
    pub const fn new(collection_id: CollectionId) -> Self {
        Self {
            collection_id,
            rows: [None; MAX_ROWS],
            row_len: 0,
            tombstones: [None; MAX_ROWS],
            tombstone_len: 0,
            tombstone_floor: 0,
            order: [None; MAX_ROWS],
            order_len: 0,
            selected: [None; MAX_ROWS],
            selected_len: 0,
            anchor: None,
            current_row: None,
            focus: ListFocus::Outside,
            collection_revision: 1,
            order_revision: 1,
            navigation_publication: 1,
            selection_revision: 1,
            condition_revision: 1,
            viewport_revision: 1,
            owner: 0,
            closed: false,
            query: query::Queries::new(),
            proposal_serial: 0,
            tree_revision: 0,
            filter_binding: 0,
            filter_revision: 1,
        }
    }

    pub const fn collection_revision(&self) -> u64 {
        self.collection_revision
    }
    /// <summary>供延遲輸入驗證。重新發布同樣的順序也會更換畫面，資料順序版次則不變。</summary>
    pub const fn navigation_publication(&self) -> u64 {
        self.navigation_publication
    }
    pub const fn order_revision(&self) -> u64 {
        self.order_revision
    }
    pub const fn selection_revision(&self) -> u64 {
        self.selection_revision
    }
    pub const fn condition_revision(&self) -> u64 {
        self.condition_revision
    }
    pub const fn viewport_revision(&self) -> u64 {
        self.viewport_revision
    }
    pub const fn row_count(&self) -> usize {
        self.row_len
    }
    pub const fn order_len(&self) -> usize {
        self.order_len
    }
    pub const fn selected_count(&self) -> usize {
        self.selected_len
    }
    pub const fn current_row(&self) -> Option<K> {
        self.current_row
    }

    /// 發布新的集合快照：
    /// - 拒絕重複鍵或超出固定容量（整份候選拒絕，舊穩定集合不受影響）
    /// - 連續存在鍵沿用 `RowIncarnation`；被移除後同鍵重加必配置更高 `RowIncarnation`（INV-31）
    pub fn publish_collection(&mut self, incoming: &[(K, bool)]) -> Result<u64, BricksError> {
        self.publish_snapshot(incoming, Continuity::Continuous)
    }

    /// <summary>選擇權威快照的連續性，單獨更新集合時只保留仍存在的導覽列。</summary>
    pub fn publish_snapshot(
        &mut self,
        incoming: &[(K, bool)],
        continuity: Continuity,
    ) -> Result<u64, BricksError> {
        self.commit_snapshot(incoming, continuity, None)
    }

    /// <summary>候選集合與順序共用一個提交點。所有可能失敗的容量、鍵與世代檢查都在寫入前完成。</summary>
    fn commit_snapshot(
        &mut self,
        incoming: &[(K, bool)],
        continuity: Continuity,
        keys: Option<&[K]>,
    ) -> Result<u64, BricksError> {
        self.ensure_open()?;
        let next_collection = next_revision(self.collection_revision)?;
        let publication = next_revision(self.navigation_publication)?;
        if incoming.len() > MAX_ROWS {
            return Err(BricksError::quota("list.max_rows"));
        }
        for i in 0..incoming.len() {
            for j in (i + 1)..incoming.len() {
                if incoming[i].0 == incoming[j].0 {
                    return Err(BricksError::invalid("list.duplicate_row_key"));
                }
            }
        }

        let replace = continuity == Continuity::Replacement;
        let mut order = [None; MAX_ROWS];
        let len = if let Some(keys) = keys {
            Self::check_keys(keys, |key| incoming.iter().any(|(k, _)| *k == key))?;
            for (slot, &key) in order.iter_mut().zip(keys) {
                *slot = Some(key);
            }
            keys.len()
        } else {
            let mut len = 0;
            for &key in self.order[..self.order_len].iter().flatten() {
                if incoming.iter().any(|(k, _)| *k == key) {
                    order[len] = Some(key);
                    len += 1;
                }
            }
            len
        };
        let (order_revision, filter_revision) = self.order_revisions(&order, len)?;

        let mut next_rows: [Option<RowEntry<K>>; MAX_ROWS] = [None; MAX_ROWS];
        for (idx, &(key, eligible)) in incoming.iter().enumerate() {
            let existing = self.find_row(key);
            let inc = if let Some(existing) = existing.filter(|_| !replace) {
                existing.incarnation
            } else {
                let prev_tomb = self
                    .last_tombstone(key)
                    .unwrap_or(0)
                    .max(self.tombstone_floor)
                    .max(existing.map_or(0, |row| row.incarnation.raw()));
                let next_raw = prev_tomb
                    .checked_add(1)
                    .filter(|&v| v < u64::MAX)
                    .ok_or_else(|| BricksError::quota("list.row_incarnation_exhausted"))?;
                RowIncarnation::from_raw(next_raw)
                    .ok_or_else(|| BricksError::quota("list.row_incarnation_invalid"))?
            };
            next_rows[idx] = Some(RowEntry {
                key,
                incarnation: inc,
                eligible,
            });
        }

        // 先將舊集合中即將消失的鍵寫入墓碑表。完整取代時，同鍵也視為舊世代結束。
        for idx in 0..self.row_len {
            if let Some(old) =
                self.rows[idx].filter(|old| replace || !incoming.iter().any(|(k, _)| *k == old.key))
            {
                self.record_tombstone(old.key, old.incarnation.raw());
            }
        }
        self.rows = next_rows;
        self.row_len = incoming.len();
        self.collection_revision = next_collection;
        self.navigation_publication = publication;
        if replace {
            self.current_row = None;
            self.anchor = None;
            if matches!(self.focus, ListFocus::Row(_)) {
                self.focus = ListFocus::Fallback;
            }
        }
        self.install_order(order, len, order_revision, filter_revision);
        self.query.published();
        Ok(self.collection_revision)
    }

    /// 發布新的導覽順序快照（可為篩選或分頁子集）：
    /// - 驗證鍵唯一且皆存在於目前集合（INV-33）
    /// - 成員或次序改變才推進 `OrderRevision` 並使舊排序範圍錨點自然失效
    pub fn publish_order(&mut self, keys: &[K]) -> Result<u64, BricksError> {
        self.ensure_open()?;
        Self::check_keys(keys, |key| self.find_row(key).is_some())?;
        let mut order = [None; MAX_ROWS];
        for (slot, &key) in order.iter_mut().zip(keys) {
            *slot = Some(key);
        }
        let (revision, filter_revision) = self.order_revisions(&order, keys.len())?;
        self.navigation_publication = next_revision(self.navigation_publication)?;
        if revision != self.order_revision {
            self.install_order(order, keys.len(), revision, filter_revision);
        }
        // 即使鍵序恰好相同，發出請求後重新發布的頁面也有獨立的輸入和回填邊界。
        self.query.reordered();
        Ok(self.order_revision)
    }

    /// <summary>同一份檢查也套用至整頁查詢結果，避免先發布合法集合才發現順序不合法。</summary>
    fn check_keys(keys: &[K], exists: impl Fn(K) -> bool) -> Result<(), BricksError> {
        if keys.len() > MAX_ROWS {
            return Err(BricksError::quota("list.max_order"));
        }
        for i in 0..keys.len() {
            if !exists(keys[i]) {
                return Err(BricksError::invalid("list.order_key_missing"));
            }
            for j in (i + 1)..keys.len() {
                if keys[i] == keys[j] {
                    return Err(BricksError::invalid("list.order_duplicate_key"));
                }
            }
        }
        Ok(())
    }

    /// <summary>純排序不改結果集合。成員改變後，即使再切回原結果也不可沿用舊篩選票。</summary>
    fn order_revisions(
        &self,
        order: &[Option<K>; MAX_ROWS],
        len: usize,
    ) -> Result<(u64, u64), BricksError> {
        if order[..len] == self.order[..self.order_len] {
            return Ok((self.order_revision, self.filter_revision));
        }
        let same_set = len == self.order_len
            && order[..len]
                .iter()
                .all(|entry| self.order[..len].contains(entry));
        Ok((
            next_revision(self.order_revision)?,
            if same_set {
                self.filter_revision
            } else {
                next_revision(self.filter_revision)?
            },
        ))
    }

    /// <summary>換序或停用錨點時立即撤銷延伸範圍。不可見的目前列不能再接收空白鍵。</summary>
    fn install_order(
        &mut self,
        order: [Option<K>; MAX_ROWS],
        len: usize,
        revision: u64,
        filter_revision: u64,
    ) {
        self.retain_focus(&order[..len]);
        self.order = order;
        self.order_len = len;
        self.order_revision = revision;
        self.filter_revision = filter_revision;
        self.current_row = self.current_row.filter(|&k| self.order_index(k).is_some());
        self.anchor = self.anchor.filter(|&(k, rev)| {
            rev == revision
                && self.order_index(k).is_some()
                && self.find_row(k).is_some_and(|row| row.eligible)
        });
    }

    /// <summary>只有仍然存活的掛載能接收新命令。</summary>
    fn ensure_open(&self) -> Result<(), BricksError> {
        if self.closed {
            Err(BricksError::stale("list.closed"))
        } else {
            Ok(())
        }
    }

    /// <summary>已有導覽順序時只接受可見鍵。移動游標不切換核取。</summary>
    pub fn set_current(&mut self, key: Option<K>) {
        if !self.closed {
            self.current_row = key.filter(|&k| self.order_index(k).is_some());
            self.focus = self.current_row.map_or(ListFocus::Fallback, ListFocus::Row);
        }
    }

    pub fn is_selected(&self, key: K) -> bool {
        let Some(row) = self.find_row(key) else {
            return false;
        };
        self.selected[..self.selected_len]
            .iter()
            .flatten()
            .any(|s| s.key == key && s.incarnation == row.incarnation)
    }

    /// <summary>離開頁面或按下退出鍵時解除範圍起點，保留所有選取。</summary>
    pub fn clear_anchor(&mut self) {
        self.anchor = None;
    }

    /// 鍵盤導覽與 Shift 範圍選取（0GC，於 `order` 序列中移動游標並同步焦點／選取）。
    pub fn handle_key(&mut self, key: ListNavKey) -> Option<K> {
        if self.closed || self.order_len == 0 {
            return None;
        }
        let cur_idx = match self.focus {
            ListFocus::Row(k) => self.order_index(k),
            _ => self.current_row.and_then(|k| self.order_index(k)),
        };
        match key {
            ListNavKey::Home => {
                self.current_row = self.order[0];
            }
            ListNavKey::End => {
                self.current_row = self.order[self.order_len - 1];
            }
            ListNavKey::Down => {
                let next = cur_idx.map_or(0, |i| (i + 1).min(self.order_len - 1));
                self.current_row = self.order[next];
            }
            ListNavKey::Up => {
                let prev = cur_idx.map_or(0, |i| i.saturating_sub(1));
                self.current_row = self.order[prev];
            }
            ListNavKey::ToggleCurrent => {
                if let ListFocus::Row(k) = self.focus {
                    let _ = self.toggle_row(k, false);
                }
                return self.current_row;
            }
            ListNavKey::ExtendDown | ListNavKey::ExtendUp => {
                let next = cur_idx.map_or(0, |i| {
                    if key == ListNavKey::ExtendDown {
                        (i + 1).min(self.order_len - 1)
                    } else {
                        i.saturating_sub(1)
                    }
                });
                if Some(next) == cur_idx {
                    return self.current_row;
                }
                // 停用只禁止核取。鍵盤仍能經過該列，邊界沒有移動時不得重做範圍命令。
                self.current_row = self.order[next];
                if let Some(k) = self.current_row {
                    let _ = self.toggle_row(k, true);
                }
            }
        }
        self.focus = self.current_row.map_or(ListFocus::Fallback, ListFocus::Row);
        self.current_row
    }

    /// 凍結批次動作票：嚴格排除停用與已分離（或舊世代）項目，同步統計頁外筆數（INV-35）。
    pub fn prepare_action_ticket(&self, page_keys: &[K]) -> SelectionActionTicket<K, MAX_ROWS> {
        let mut targets: [Option<SelectedKey<K>>; MAX_ROWS] = [None; MAX_ROWS];
        let mut ready_count = 0usize;
        let mut off_page_count = 0usize;
        let mut excluded_disabled_count = 0usize;
        let mut excluded_detached_count = 0usize;

        for sel in self.selected[..self.selected_len].iter().flatten() {
            match self.find_row(sel.key) {
                None => excluded_detached_count += 1,
                Some(row) if row.incarnation != sel.incarnation => excluded_detached_count += 1,
                Some(row) if !row.eligible => excluded_disabled_count += 1,
                Some(_) => {
                    if ready_count < MAX_ROWS {
                        targets[ready_count] = Some(*sel);
                        ready_count += 1;
                        if !page_keys.contains(&sel.key) {
                            off_page_count += 1;
                        }
                    }
                }
            }
        }

        SelectionActionTicket {
            collection: self.collection_id,
            collection_revision: self.collection_revision,
            selection_revision: self.selection_revision,
            ready_count,
            off_page_count,
            excluded_disabled_count,
            excluded_detached_count,
            targets,
        }
    }

    /// 推進虛擬視口版次：不影響集合、順序或選取版次（INV-36）。
    pub fn advance_viewport(&mut self) -> u64 {
        if !self.closed {
            self.viewport_revision = self.viewport_revision.saturating_add(1);
        }
        self.viewport_revision
    }

    fn find_row(&self, key: K) -> Option<RowEntry<K>> {
        self.rows[..self.row_len]
            .iter()
            .flatten()
            .find(|r| r.key == key)
            .copied()
    }

    fn order_index(&self, key: K) -> Option<usize> {
        self.order[..self.order_len]
            .iter()
            .position(|slot| *slot == Some(key))
    }

    fn record_tombstone(&mut self, key: K, last_inc: u64) {
        for slot in &mut self.tombstones[..self.tombstone_len] {
            if let Some((_, inc)) = slot.as_mut().filter(|entry| entry.0 == key) {
                *inc = (*inc).max(last_inc);
                return;
            }
        }
        if self.tombstone_len < MAX_ROWS {
            self.tombstones[self.tombstone_len] = Some((key, last_inc));
            self.tombstone_len += 1;
        } else {
            // 墓碑表已達固定上限：拉高全域單調下界，保證任何後續重加鍵世代嚴格遞增（INV-31）
            self.tombstone_floor = self.tombstone_floor.max(last_inc);
            for slot in self.tombstones[..self.tombstone_len].iter().flatten() {
                self.tombstone_floor = self.tombstone_floor.max(slot.1);
            }
        }
    }

    fn last_tombstone(&self, key: K) -> Option<u64> {
        self.tombstones[..self.tombstone_len]
            .iter()
            .flatten()
            .find(|(k, _)| *k == key)
            .map(|(_, inc)| *inc)
    }
}

/* ---------- 固定列高虛擬視口與捲動錨點補償（Arco React 回歸覆蓋，0GC） ---------- */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VirtualRange {
    pub start_index: usize,
    pub end_index_exclusive: usize,
    pub top_spacer_px: u32,
    pub bottom_spacer_px: u32,
}

/// <summary>計算固定高度虛擬清單的可見掛載範圍與上下占位高度（0GC，永不產生反轉範圍或溢位）。</summary>
pub const fn compute_virtual_range(
    total_rows: usize,
    row_height_px: u32,
    scroll_top_px: u32,
    viewport_height_px: u32,
    overscan: usize,
) -> VirtualRange {
    if total_rows == 0 || row_height_px == 0 || viewport_height_px == 0 {
        return VirtualRange {
            start_index: 0,
            end_index_exclusive: 0,
            top_spacer_px: 0,
            bottom_spacer_px: 0,
        };
    }
    let raw_first = (scroll_top_px / row_height_px) as usize;
    let first_visible = if raw_first > total_rows {
        total_rows
    } else {
        raw_first
    };
    let visible_count = ((viewport_height_px / row_height_px) as usize).saturating_add(2);
    let raw_start = first_visible.saturating_sub(overscan);
    let raw_end = first_visible
        .saturating_add(visible_count)
        .saturating_add(overscan);
    let end = if raw_end > total_rows {
        total_rows
    } else {
        raw_end
    };
    let start = if raw_start > end { end } else { raw_start };
    let start_u32 = if start > u32::MAX as usize {
        u32::MAX
    } else {
        start as u32
    };
    let top_spacer = start_u32.saturating_mul(row_height_px);
    let rem = total_rows.saturating_sub(end);
    let rem_u32 = if rem > u32::MAX as usize {
        u32::MAX
    } else {
        rem as u32
    };
    let bottom_spacer = rem_u32.saturating_mul(row_height_px);
    VirtualRange {
        start_index: start,
        end_index_exclusive: end,
        top_spacer_px: top_spacer,
        bottom_spacer_px: bottom_spacer,
    }
}

/// <summary>視口上方移除列時補償 `scroll_top`，維持使用者閱讀中的錨點不跳動。</summary>
pub const fn compensate_scroll_on_remove(
    scroll_top_px: u32,
    row_height_px: u32,
    remove_index: usize,
    removed_count: usize,
) -> u32 {
    if row_height_px == 0 || removed_count == 0 {
        return scroll_top_px;
    }
    let first_visible = (scroll_top_px / row_height_px) as usize;
    if remove_index < first_visible {
        let affected = first_visible - remove_index;
        let clamped = if removed_count < affected {
            removed_count
        } else {
            affected
        };
        let clamped_u32 = if clamped > u32::MAX as usize {
            u32::MAX
        } else {
            clamped as u32
        };
        scroll_top_px.saturating_sub(clamped_u32.saturating_mul(row_height_px))
    } else {
        scroll_top_px
    }
}

/// <summary>視口上方插列時補償 `scroll_top`，維持使用者閱讀中的錨點不跳動。</summary>
pub const fn compensate_scroll_on_insert(
    scroll_top_px: u32,
    row_height_px: u32,
    insert_index: usize,
    inserted_count: usize,
) -> u32 {
    if row_height_px == 0 || inserted_count == 0 {
        return scroll_top_px;
    }
    let first_visible = (scroll_top_px / row_height_px) as usize;
    if insert_index <= first_visible {
        let count = if inserted_count > u32::MAX as usize {
            u32::MAX
        } else {
            inserted_count as u32
        };
        scroll_top_px.saturating_add(count.saturating_mul(row_height_px))
    } else {
        scroll_top_px
    }
}
