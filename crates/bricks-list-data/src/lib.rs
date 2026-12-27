//! Rust UI Bricks 通用資料列表、跨頁選取、動作票、查詢競態與虛擬視口引擎（INV-31..36）。
//!
//! 整合 Ant Design / Element Plus / Naive UI / Arco / TDesign / Vuetify / TanStack Table 精華，
//! 全部熱路徑採固定容量 0GC 設計，支援穩定鍵與移除重加世代墓碑。

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "table")]
pub mod columns;
#[cfg(feature = "table")]
pub mod table;
pub mod viewport;

#[cfg(feature = "table")]
pub use columns::{ColumnDef, ColumnGeometry, ColumnLayoutEngine, ColumnPin};
#[cfg(feature = "table")]
pub use table::{ColumnSort, SortDirection, TableColumnState, TableEngine, TablePagination};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowEntry<K: Copy + Eq + Ord + Hash> {
    pub key: K,
    pub incarnation: RowIncarnation,
    pub eligible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
        &self.targets[..self.ready_count]
    }
}

/// <summary>非同步查詢票：單一終態，晚到或條件版次過期結果零公開效果（INV-34）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryTicket {
    pub request: RequestId,
    pub condition_revision: u64,
}

/// <summary>固定容量、零配置熱路徑的通用資料列表與選取核心。</summary>
#[derive(Debug)]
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
    // 五個獨立版次
    collection_revision: u64,
    order_revision: u64,
    selection_revision: u64,
    condition_revision: u64,
    viewport_revision: u64,
    active_query: Option<QueryTicket>,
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
            collection_revision: 1,
            order_revision: 1,
            selection_revision: 1,
            condition_revision: 1,
            viewport_revision: 1,
            active_query: None,
        }
    }

    pub const fn collection_revision(&self) -> u64 {
        self.collection_revision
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

        // 先將舊集合中即將消失的鍵寫入墓碑表
        for idx in 0..self.row_len {
            if let Some(old) =
                self.rows[idx].filter(|old| !incoming.iter().any(|(k, _)| *k == old.key))
            {
                self.record_tombstone(old.key, old.incarnation.raw());
            }
        }

        let mut next_rows: [Option<RowEntry<K>>; MAX_ROWS] = [None; MAX_ROWS];
        for (idx, &(key, eligible)) in incoming.iter().enumerate() {
            let inc = if let Some(existing) = self.find_row(key) {
                existing.incarnation
            } else {
                let prev_tomb = self
                    .last_tombstone(key)
                    .unwrap_or(0)
                    .max(self.tombstone_floor);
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

        self.rows = next_rows;
        self.row_len = incoming.len();
        self.collection_revision = self.collection_revision.saturating_add(1);
        Ok(self.collection_revision)
    }

    /// 發布新的導覽順序快照（可為篩選或分頁子集）：
    /// - 驗證鍵唯一且皆存在於目前集合（INV-33）
    /// - 推進 `OrderRevision` 並使舊排序範圍錨點自然失效
    pub fn publish_order(&mut self, keys: &[K]) -> Result<u64, BricksError> {
        if keys.len() > MAX_ROWS {
            return Err(BricksError::quota("list.max_order"));
        }
        for i in 0..keys.len() {
            if self.find_row(keys[i]).is_none() {
                return Err(BricksError::invalid("list.order_key_missing"));
            }
            for j in (i + 1)..keys.len() {
                if keys[i] == keys[j] {
                    return Err(BricksError::invalid("list.order_duplicate_key"));
                }
            }
        }
        self.order = [None; MAX_ROWS];
        for (i, &k) in keys.iter().enumerate() {
            self.order[i] = Some(k);
        }
        self.order_len = keys.len();
        self.order_revision = self.order_revision.saturating_add(1);
        self.anchor = None;
        Ok(self.order_revision)
    }

    pub fn set_current(&mut self, key: Option<K>) {
        self.current_row = key;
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

    /// <summary>限可見範圍內的列。起點不在該範圍或排序不一致時降為單筆，拒絕中間夾有隱藏列。</summary>
    pub fn toggle_in_scope(&mut self, key: K, extend: bool, scope: &[K]) -> bool {
        if !scope.contains(&key) {
            return false;
        }
        let allowed = extend
            && self.anchor.is_some_and(|(anchor, rev)| {
                let (Some(a), Some(b)) = (self.order_index(anchor), self.order_index(key)) else {
                    return false;
                };
                rev == self.order_revision
                    && self.order[a.min(b)..=a.max(b)]
                        .iter()
                        .all(|entry| entry.is_some_and(|id| scope.contains(&id)))
            });
        self.toggle_row(key, allowed)
    }

    /// 切換單筆或 Shift 範圍選取：停用列自動略過，舊 `OrderRevision` 錨點失效時僅切單筆。
    pub fn toggle_row(&mut self, key: K, extend_range: bool) -> bool {
        let Some(target_row) = self.find_row(key) else {
            return false;
        };
        if !target_row.eligible {
            return false;
        }
        let removing = self.is_selected(key);

        let range_bounds = if extend_range {
            if let Some((anchor_key, _)) =
                self.anchor.filter(|&(_, rev)| rev == self.order_revision)
            {
                let from = self.order_index(anchor_key);
                let to = self.order_index(key);
                match (from, to) {
                    (Some(a), Some(b)) => Some((a.min(b), a.max(b))),
                    _ => None,
                }
            } else {
                None
            }
        } else {
            None
        };

        if let Some((start, end)) = range_bounds {
            for idx in start..=end {
                if let Some(row) = self.order[idx]
                    .and_then(|k| self.find_row(k))
                    .filter(|row| row.eligible)
                {
                    if removing {
                        self.remove_selected(row.key);
                    } else {
                        let _ = self.insert_selected(row.key, row.incarnation);
                    }
                }
            }
            self.current_row = Some(key);
        } else {
            if removing {
                self.remove_selected(key);
            } else if !self.insert_selected(target_row.key, target_row.incarnation) {
                return false;
            }
            self.current_row = Some(key);
            self.anchor = Some((key, self.order_revision));
        }

        self.selection_revision = self.selection_revision.saturating_add(1);
        true
    }

    /// 鍵盤導覽與 Shift 範圍選取（0GC，於 `order` 序列中移動游標並同步焦點／選取）。
    pub fn handle_key(&mut self, key: ListNavKey) -> Option<K> {
        if self.order_len == 0 {
            return None;
        }
        let cur_idx = self.current_row.and_then(|k| self.order_index(k));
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
                if let Some(k) = self.current_row {
                    let _ = self.toggle_row(k, false);
                }
            }
            ListNavKey::ExtendDown => {
                let next = cur_idx.map_or(0, |i| (i + 1).min(self.order_len - 1));
                if let Some(k) = self.order[next] {
                    let _ = self.toggle_row(k, true);
                }
            }
            ListNavKey::ExtendUp => {
                let prev = cur_idx.map_or(0, |i| i.saturating_sub(1));
                if let Some(k) = self.order[prev] {
                    let _ = self.toggle_row(k, true);
                }
            }
        }
        self.current_row
    }

    /// 清除已分離（不存在於現行集合或世代已過期）的殘留選取項，釋放選取槽位。
    pub fn prune_detached_selections(&mut self) -> usize {
        let mut write = 0usize;
        let mut pruned = 0usize;
        for read in 0..self.selected_len {
            if let Some(sel) = self.selected[read] {
                let still_live = self
                    .find_row(sel.key)
                    .is_some_and(|r| r.incarnation == sel.incarnation);
                if still_live {
                    self.selected[write] = Some(sel);
                    write += 1;
                } else {
                    pruned += 1;
                }
            }
        }
        for i in write..self.selected_len {
            self.selected[i] = None;
        }
        self.selected_len = write;
        pruned
    }

    /// 明確範圍全選／取消（`CurrentPage` 僅作用於傳入頁切片，`All` 作用於全集合可操作列）。
    pub fn select_scope(&mut self, scope: SelectionScope, page_keys: &[K], checked: bool) {
        match scope {
            SelectionScope::CurrentPage => {
                for &k in page_keys {
                    if let Some(row) = self.find_row(k).filter(|row| row.eligible) {
                        if checked {
                            self.insert_selected(row.key, row.incarnation);
                        } else {
                            self.remove_selected(row.key);
                        }
                    }
                }
            }
            SelectionScope::Filtered => {
                for idx in 0..self.order_len {
                    if let Some(row) = self.order[idx]
                        .and_then(|k| self.find_row(k))
                        .filter(|row| row.eligible)
                    {
                        if checked {
                            self.insert_selected(row.key, row.incarnation);
                        } else {
                            self.remove_selected(row.key);
                        }
                    }
                }
            }
            SelectionScope::All => {
                for idx in 0..self.row_len {
                    if let Some(row) = self.rows[idx].filter(|row| row.eligible) {
                        if checked {
                            self.insert_selected(row.key, row.incarnation);
                        } else {
                            self.remove_selected(row.key);
                        }
                    }
                }
            }
        }
        self.anchor = None;
        self.selection_revision = self.selection_revision.saturating_add(1);
    }

    pub fn clear_selection(&mut self) {
        self.selected = [None; MAX_ROWS];
        self.selected_len = 0;
        self.anchor = None;
        self.selection_revision = self.selection_revision.saturating_add(1);
    }

    /// 由目前頁鍵與操作資格確定性重算表頭核取狀態（INV-32）。
    pub fn header_check_state(&self, page_keys: &[K]) -> HeaderCheckState {
        let mut eligible_total = 0usize;
        let mut selected_in_page = 0usize;
        for &k in page_keys {
            if self.find_row(k).is_some_and(|row| row.eligible) {
                eligible_total += 1;
                if self.is_selected(k) {
                    selected_in_page += 1;
                }
            }
        }
        if eligible_total == 0 || selected_in_page == 0 {
            HeaderCheckState::Unchecked
        } else if selected_in_page == eligible_total {
            HeaderCheckState::Checked
        } else {
            HeaderCheckState::Indeterminate
        }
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

    /// <summary>讀取仍有權發布的查詢，舊完成通知不能清除較新工作的忙碌狀態。</summary>
    pub const fn current_query(&self) -> Option<QueryTicket> {
        self.active_query
    }

    /// 查詢條件變更並發起單一取代查詢票（INV-34）。
    pub fn begin_query(&mut self, request: RequestId) -> QueryTicket {
        self.condition_revision = self.condition_revision.saturating_add(1);
        let ticket = QueryTicket {
            request,
            condition_revision: self.condition_revision,
        };
        self.active_query = Some(ticket);
        ticket
    }

    /// 驗收非同步查詢回應：先原子驗證集合與排序皆合法再雙步提交，失敗不破壞現行集合（INV-34）。
    pub fn accept_query_result(
        &mut self,
        ticket: QueryTicket,
        incoming_rows: &[(K, bool)],
        incoming_order: &[K],
    ) -> Result<bool, BricksError> {
        if self.active_query != Some(ticket) || ticket.condition_revision != self.condition_revision
        {
            return Ok(false);
        }
        if incoming_rows.len() > MAX_ROWS {
            return Err(BricksError::quota("list.max_rows"));
        }
        if incoming_order.len() > MAX_ROWS {
            return Err(BricksError::quota("list.max_order"));
        }
        for i in 0..incoming_order.len() {
            if !incoming_rows.iter().any(|(k, _)| *k == incoming_order[i]) {
                return Err(BricksError::invalid("list.order_key_missing"));
            }
            for j in (i + 1)..incoming_order.len() {
                if incoming_order[i] == incoming_order[j] {
                    return Err(BricksError::invalid("list.order_duplicate_key"));
                }
            }
        }
        self.publish_collection(incoming_rows)?;
        self.publish_order(incoming_order)?;
        self.active_query = None;
        Ok(true)
    }

    /// 推進虛擬視口版次：不影響集合、順序或選取版次（INV-36）。
    pub fn advance_viewport(&mut self) -> u64 {
        self.viewport_revision = self.viewport_revision.saturating_add(1);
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

    fn insert_selected(&mut self, key: K, incarnation: RowIncarnation) -> bool {
        for slot in &mut self.selected[..self.selected_len] {
            if let Some(existing) = slot.as_mut().filter(|row| row.key == key) {
                existing.incarnation = incarnation;
                return true;
            }
        }
        if self.selected_len >= MAX_ROWS {
            // 先自動清理已分離的過期選取項，釋放容量給活躍資料列
            let _ = self.prune_detached_selections();
        }
        if self.selected_len < MAX_ROWS {
            self.selected[self.selected_len] = Some(SelectedKey { key, incarnation });
            self.selected_len += 1;
            true
        } else {
            false
        }
    }

    fn remove_selected(&mut self, key: K) {
        if let Some(idx) = self.selected[..self.selected_len]
            .iter()
            .position(|s| matches!(s, Some(v) if v.key == key))
        {
            for i in idx..self.selected_len.saturating_sub(1) {
                self.selected[i] = self.selected[i + 1];
            }
            self.selected_len = self.selected_len.saturating_sub(1);
            self.selected[self.selected_len] = None;
        }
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
    let visible_count = (viewport_height_px / row_height_px) as usize + 2;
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
        scroll_top_px.saturating_add((inserted_count as u32).saturating_mul(row_height_px))
    } else {
        scroll_top_px
    }
}
