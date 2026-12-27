//! TanStack Table 風格無頭資料表格協調引擎（0GC 多欄排序、欄位顯隱、順序與分頁計算）。
//!
//! 參考 `TanStack/table` 無頭架構並與 `ListStore` / `ColumnLayoutEngine` 正交配合：
//! - 多欄排序堆疊（`None → Asc → Desc → None`，支援單欄切換與 Shift 多欄優先權堆疊）。
//! - 欄位顯隱切換與最少保留一欄保護（防止所有欄位被隱藏造成空白死鎖）。
//! - 確定性分頁邊界自動夾緊（篩選後總列數縮小時自動校正 `page_index`，絕不越界）。

use bricks_tokens::BricksError;

use crate::columns::{ColumnLayoutEngine, ColumnPin};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SortDirection {
    Asc,
    Desc,
}

/// <summary>正式頁長變更時的定位政策。維持原首筆所在頁只適用於有確定偏移的本地資料。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PagePosition {
    First,
    KeepFirstRow,
    Clamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnSort {
    pub column_id: u32,
    pub direction: SortDirection,
}

impl ColumnSort {
    const EMPTY: Self = Self {
        column_id: 0,
        direction: SortDirection::Asc,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableColumnState {
    pub id: u32,
    pub sortable: bool,
    pub hidable: bool,
    pub visible: bool,
    pub pin: ColumnPin,
}

impl TableColumnState {
    const EMPTY: Self = Self {
        id: 0,
        sortable: true,
        hidable: true,
        visible: true,
        pin: ColumnPin::None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TablePagination {
    pub page_index: usize,
    pub page_size: usize,
    pub total_rows: usize,
    pub page_count: usize,
    pub start_row: usize,
    pub end_row: usize,
    pub can_prev: bool,
    pub can_next: bool,
}

/// <summary>固定容量、0GC 之 TanStack 風格無頭表格狀態協調器。</summary>
#[derive(Clone, Debug)]
pub struct TableEngine<const MAX_COLS: usize, const MAX_SORTS: usize> {
    columns: [TableColumnState; MAX_COLS],
    col_len: usize,
    sorts: [ColumnSort; MAX_SORTS],
    sort_len: usize,
    page_index: usize,
    page_size: usize,
    total_rows: usize,
    active_filter_count: u16,
    state_revision: u64,
}

impl<const MAX_COLS: usize, const MAX_SORTS: usize> TableEngine<MAX_COLS, MAX_SORTS> {
    pub const fn new(page_size: usize) -> Self {
        Self {
            columns: [TableColumnState::EMPTY; MAX_COLS],
            col_len: 0,
            sorts: [ColumnSort::EMPTY; MAX_SORTS],
            sort_len: 0,
            page_index: 0,
            page_size: if page_size == 0 { 10 } else { page_size },
            total_rows: 0,
            active_filter_count: 0,
            state_revision: 1,
        }
    }

    pub const fn state_revision(&self) -> u64 {
        self.state_revision
    }

    pub const fn active_filter_count(&self) -> u16 {
        self.active_filter_count
    }

    pub fn columns(&self) -> &[TableColumnState] {
        &self.columns[..self.col_len]
    }

    pub fn sorts(&self) -> &[ColumnSort] {
        &self.sorts[..self.sort_len]
    }

    pub fn visible_column_count(&self) -> usize {
        self.columns[..self.col_len]
            .iter()
            .filter(|c| c.visible)
            .count()
    }

    pub fn register_column(
        &mut self,
        id: u32,
        sortable: bool,
        hidable: bool,
        visible: bool,
        pin: ColumnPin,
    ) -> Result<usize, BricksError> {
        if self.col_len >= MAX_COLS {
            return Err(BricksError::quota("table.columns_full"));
        }
        if self.columns[..self.col_len].iter().any(|c| c.id == id) {
            return Err(BricksError::invalid("table.duplicate_column_id"));
        }
        if !visible && !hidable {
            return Err(BricksError::invalid("table.non_hidable_must_be_visible"));
        }
        let idx = self.col_len;
        self.columns[idx] = TableColumnState {
            id,
            sortable,
            hidable,
            visible,
            pin,
        };
        self.col_len += 1;
        self.bump_revision();
        Ok(idx)
    }

    /// 切換欄位排序（循環 `None → Asc → Desc → None`）；`multi_sort = true` 保留既有排序優先順序。
    pub fn toggle_sort(&mut self, column_id: u32, multi_sort: bool) -> Result<(), BricksError> {
        let col = self.columns[..self.col_len]
            .iter()
            .find(|c| c.id == column_id)
            .ok_or_else(|| BricksError::stale("table.unknown_column"))?;
        if !col.sortable {
            return Err(BricksError::invalid("table.column_not_sortable"));
        }

        let existing = self.sorts[..self.sort_len]
            .iter()
            .position(|s| s.column_id == column_id);

        if !multi_sort {
            match existing {
                Some(idx) if self.sorts[idx].direction == SortDirection::Asc => {
                    self.sorts[0] = ColumnSort {
                        column_id,
                        direction: SortDirection::Desc,
                    };
                    self.sort_len = 1;
                }
                Some(idx) if self.sorts[idx].direction == SortDirection::Desc => {
                    self.sort_len = 0;
                }
                _ => {
                    if MAX_SORTS == 0 {
                        return Err(BricksError::quota("table.sort_capacity_zero"));
                    }
                    self.sorts[0] = ColumnSort {
                        column_id,
                        direction: SortDirection::Asc,
                    };
                    self.sort_len = 1;
                }
            }
        } else {
            match existing {
                Some(idx) if self.sorts[idx].direction == SortDirection::Asc => {
                    self.sorts[idx].direction = SortDirection::Desc;
                }
                Some(idx) => {
                    for i in idx..self.sort_len.saturating_sub(1) {
                        self.sorts[i] = self.sorts[i + 1];
                    }
                    self.sort_len = self.sort_len.saturating_sub(1);
                }
                None => {
                    if self.sort_len >= MAX_SORTS {
                        return Err(BricksError::quota("table.max_multi_sorts_reached"));
                    }
                    self.sorts[self.sort_len] = ColumnSort {
                        column_id,
                        direction: SortDirection::Asc,
                    };
                    self.sort_len += 1;
                }
            }
        }
        self.page_index = 0;
        self.bump_revision();
        Ok(())
    }

    pub fn sort_priority_of(&self, column_id: u32) -> Option<(usize, SortDirection)> {
        self.sorts[..self.sort_len]
            .iter()
            .position(|s| s.column_id == column_id)
            .map(|i| (i + 1, self.sorts[i].direction))
    }

    /// <summary>依欄位鍵移除單一條件，不改變剩餘條件的相對順序。找不到時保持版次及頁碼。</summary>
    pub fn remove_sort(&mut self, column_id: u32) -> bool {
        let Some(index) = self.sorts().iter().position(|s| s.column_id == column_id) else {
            return false;
        };
        self.sorts.copy_within(index + 1..self.sort_len, index);
        self.sort_len -= 1;
        self.sorts[self.sort_len] = ColumnSort::EMPTY;
        self.page_index = 0;
        self.bump_revision();
        true
    }

    pub fn clear_sorts(&mut self) {
        if self.sort_len == 0 {
            return;
        }
        self.sort_len = 0;
        self.page_index = 0;
        self.bump_revision();
    }

    /// 切換欄位顯隱：不可隱藏欄位拒絕隱藏，且至少保留一欄可見避免空白表格。
    pub fn set_column_visible(&mut self, column_id: u32, visible: bool) -> Result<(), BricksError> {
        let idx = self.columns[..self.col_len]
            .iter()
            .position(|c| c.id == column_id)
            .ok_or_else(|| BricksError::stale("table.unknown_column"))?;
        if !visible {
            if !self.columns[idx].hidable {
                return Err(BricksError::invalid("table.column_not_hidable"));
            }
            if self.columns[idx].visible && self.visible_column_count() <= 1 {
                return Err(BricksError::invalid("table.last_visible_column"));
            }
        }
        if self.columns[idx].visible == visible {
            return Ok(());
        }
        self.columns[idx].visible = visible;
        self.bump_revision();
        Ok(())
    }

    /// 切換欄位凍結方位（Left / None / Right）。
    pub fn set_column_pin(&mut self, column_id: u32, pin: ColumnPin) -> Result<(), BricksError> {
        let idx = self.columns[..self.col_len]
            .iter()
            .position(|c| c.id == column_id)
            .ok_or_else(|| BricksError::stale("table.unknown_column"))?;
        if self.columns[idx].pin != pin {
            self.columns[idx].pin = pin;
            self.bump_revision();
        }
        Ok(())
    }

    /// 將表格欄位凍結設定同步至 `ColumnLayoutEngine`（0GC 橋接）。
    pub fn sync_pins_to_layout<const L: usize>(&self, layout: &mut ColumnLayoutEngine<L>) {
        for col in &self.columns[..self.col_len] {
            let _ = layout.set_column_pin(col.id, col.pin);
        }
    }

    pub fn move_column(&mut self, from_idx: usize, to_idx: usize) -> Result<(), BricksError> {
        if from_idx >= self.col_len || to_idx >= self.col_len {
            return Err(BricksError::invalid("table.column_index_oob"));
        }
        if from_idx == to_idx {
            return Ok(());
        }
        let item = self.columns[from_idx];
        if from_idx < to_idx {
            for i in from_idx..to_idx {
                self.columns[i] = self.columns[i + 1];
            }
        } else {
            for i in (to_idx..from_idx).rev() {
                self.columns[i + 1] = self.columns[i];
            }
        }
        self.columns[to_idx] = item;
        self.bump_revision();
        Ok(())
    }

    pub fn set_total_rows(&mut self, total_rows: usize) {
        // 宿主每幀都會回填篩選筆數，重讀相同資料不應撤銷拖曳。
        if self.total_rows == total_rows {
            return;
        }
        self.total_rows = total_rows;
        self.clamp_page_index();
        self.bump_revision();
    }

    /// <summary>改變每頁筆數預設回到首頁。相同大小不動位置及版次。</summary>
    pub fn set_page_size(&mut self, page_size: usize) -> Result<(), BricksError> {
        self.resize_page(page_size, PagePosition::First)
    }

    /// <summary>頁長與新位置共同發布。保留頁首時先在原有效頁碼求偏移，再換算為新頁碼。</summary>
    pub fn resize_page(
        &mut self,
        page_size: usize,
        position: PagePosition,
    ) -> Result<(), BricksError> {
        if page_size == 0 {
            return Err(BricksError::invalid("table.page_size_zero"));
        }
        if self.page_size == page_size {
            return Ok(());
        }
        self.page_index = match position {
            PagePosition::First => 0,
            PagePosition::KeepFirstRow => self.pagination().start_row / page_size,
            PagePosition::Clamp => self.page_index,
        };
        self.page_size = page_size;
        self.clamp_page_index();
        self.bump_revision();
        Ok(())
    }

    pub fn set_page_index(&mut self, page_index: usize) {
        let before = self.page_index;
        self.page_index = page_index;
        self.clamp_page_index();
        if self.page_index != before {
            self.bump_revision();
        }
    }

    pub fn next_page(&mut self) -> bool {
        let p = self.pagination();
        if p.can_next {
            self.page_index += 1;
            self.bump_revision();
            true
        } else {
            false
        }
    }

    pub fn prev_page(&mut self) -> bool {
        if self.page_index > 0 {
            self.page_index -= 1;
            self.bump_revision();
            true
        } else {
            false
        }
    }

    pub fn set_active_filters(&mut self, count: u16) {
        if self.active_filter_count == count && self.page_index == 0 {
            return;
        }
        self.active_filter_count = count;
        self.page_index = 0;
        self.bump_revision();
    }

    pub fn pagination(&self) -> TablePagination {
        let page_count = if self.total_rows == 0 {
            1
        } else {
            self.total_rows.div_ceil(self.page_size)
        };
        let clamped_idx = self.page_index.min(page_count - 1);
        let start_row = clamped_idx
            .saturating_mul(self.page_size)
            .min(self.total_rows);
        let end_row = start_row
            .saturating_add(self.page_size)
            .min(self.total_rows);
        TablePagination {
            page_index: clamped_idx,
            page_size: self.page_size,
            total_rows: self.total_rows,
            page_count,
            start_row,
            end_row,
            can_prev: clamped_idx > 0,
            can_next: clamped_idx + 1 < page_count,
        }
    }

    fn clamp_page_index(&mut self) {
        let page_count = if self.total_rows == 0 {
            1
        } else {
            self.total_rows.div_ceil(self.page_size)
        };
        if self.page_index >= page_count {
            self.page_index = page_count - 1;
        }
    }

    fn bump_revision(&mut self) {
        self.state_revision = self.state_revision.saturating_add(1);
    }
}
