//! 印件資料表。欄位順序、顯隱和排序交給固定容量表格引擎，列表及卡片讀取同一份排列。
use crate::{
    DataTableSpec,
    apps::{PrintRecord, RecordsModel, STATIONS},
};
use bricks_list_data::{ColumnPin, SortDirection, TableEngine};
use bricks_tokens::{BricksError, MountId};
use core::cmp::Ordering;

pub(crate) type RecordGrid = TableEngine<4, 4>;

/// <summary>欄位鍵跨顯隱、換位與重新排序保持不變，第一欄同時是選取入口。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum RecordColumn {
    Number = 1,
    Title,
    Owner,
    Station,
}

impl RecordColumn {
    pub const ALL: [Self; 4] = [Self::Number, Self::Title, Self::Owner, Self::Station];

    /// <summary>同一標題用於表頭、顯隱和排序說明。</summary>
    pub const fn label(self) -> &'static str {
        match self {
            Self::Number => "編號",
            Self::Title => "印件",
            Self::Owner => "負責人",
            Self::Station => "取件區",
        }
    }

    /// <summary>以資料鍵分辨同名取件站。編號欄交給包含鍵值與停用文字的核取控制項。</summary>
    pub fn text(self, row: PrintRecord) -> Option<&'static str> {
        match self {
            Self::Number => None,
            Self::Title => Some(row.title),
            Self::Owner => Some(row.owner),
            Self::Station => Some(
                STATIONS
                    .iter()
                    .find(|s| s.id == row.station_id)
                    .map_or("未指定", |s| s.secondary),
            ),
        }
    }

    /// <summary>比較實際顯示文字，編號使用整數比較。文字採 Rust 的字典序。</summary>
    fn compare(self, a: PrintRecord, b: PrintRecord) -> Ordering {
        match self {
            Self::Number => a.id.cmp(&b.id),
            _ => self.text(a).cmp(&self.text(b)),
        }
    }

    /// <summary>未知的欄位鍵不降級為第一欄。</summary>
    fn from_id(id: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|c| *c as u32 == id)
    }
}

/// <summary>四個欄位最初全可見，固定的編號欄始終提供勾選入口。</summary>
pub(crate) fn initial_grid(total: usize) -> Result<RecordGrid, BricksError> {
    let mut grid = RecordGrid::new(6);
    for col in RecordColumn::ALL {
        grid.register_column(
            col as u32,
            true,
            col != RecordColumn::Number,
            true,
            ColumnPin::None,
        )?;
    }
    grid.set_total_rows(total);
    Ok(grid)
}

/// <summary>以欄位優先序逐一比較。同值時以唯一編號收尾，避免重新查詢後分頁漂移。</summary>
pub(crate) fn order_rows(rows: &mut [PrintRecord], grid: &RecordGrid, newest: bool) {
    rows.sort_unstable_by(|a, b| {
        for sort in grid.sorts() {
            if let Some(column) = RecordColumn::from_id(sort.column_id) {
                let cmp = column.compare(*a, *b);
                if cmp != Ordering::Equal {
                    return if sort.direction == SortDirection::Asc {
                        cmp
                    } else {
                        cmp.reverse()
                    };
                }
            }
        }
        if newest {
            b.id.cmp(&a.id)
        } else {
            a.id.cmp(&b.id)
        }
    });
}

impl RecordsModel {
    /// <summary>由目前資料模型推導分頁，不在顯示引擎另留可獨立前進的頁碼。</summary>
    pub fn table_spec(&self, mount: MountId) -> DataTableSpec<'static> {
        let mut grid = self.table.clone();
        // page 和 page_size 仍為舊應用的公開輸入，投影時一律依正式的頁面範圍校正。
        let _ = grid.set_page_size(self.effective_page_size());
        grid.set_total_rows(self.matched);
        grid.set_page_index(self.page);
        let p = grid.pagination();
        DataTableSpec {
            mount,
            title: "印件紀錄",
            visible_columns: grid.visible_column_count() as u8,
            total_columns: grid.columns().len() as u8,
            active_sorts: grid.sorts().len() as u8,
            page_index: p.page_index,
            page_count: p.page_count,
            total_rows: p.total_rows,
        }
    }

    /// <summary>只借用目前可見欄位，按實際顯示順序輸出。</summary>
    pub fn visible_columns(&self) -> impl Iterator<Item = RecordColumn> + '_ {
        self.table
            .columns()
            .iter()
            .filter(|c| c.visible)
            .filter_map(|c| RecordColumn::from_id(c.id))
    }

    /// <summary>排序優先序從一開始。無自訂排序的欄位不顯示方向。</summary>
    pub fn sort_priority(&self, column: RecordColumn) -> Option<(usize, SortDirection)> {
        self.table.sort_priority_of(column as u32)
    }

    /// <summary>變更候選先在固定長度的副本上演算。資料層拒絕鍵時，欄位、頁面及順序一起保留。</summary>
    pub(crate) fn commit_grid(
        &mut self,
        grid: RecordGrid,
        newest: bool,
    ) -> Result<(), BricksError> {
        let mut rows = self.ordered;
        order_rows(&mut rows[..self.matched], &grid, newest);
        self.publish_rows(rows, self.matched)?;
        self.table = grid;
        self.newest_first = newest;
        Ok(())
    }

    /// <summary>只接受可見欄。單欄或累加模式皆按升序、降序、移除的順序切換。</summary>
    pub fn sort_column(&mut self, column: RecordColumn, additive: bool) -> Result<(), BricksError> {
        if !self.visible_columns().any(|c| c == column) {
            return Err(BricksError::invalid("records.hidden_sort"));
        }
        let mut grid = self.table.clone();
        grid.toggle_sort(column as u32, additive)?;
        self.commit_grid(grid, self.newest_first)
    }

    /// <summary>清除全部排序條件，恢復目前編號方向。</summary>
    pub fn reset_columns_sort(&mut self) -> Result<(), BricksError> {
        let mut grid = self.table.clone();
        grid.clear_sorts();
        self.commit_grid(grid, self.newest_first)
    }

    /// <summary>隱藏參與排序的欄時一併移除它的排序條件，其他欄的優先序連續。純視覺調整保留頁碼。</summary>
    pub fn show_column(&mut self, column: RecordColumn, visible: bool) -> Result<(), BricksError> {
        let mut grid = self.table.clone();
        grid.set_column_visible(column as u32, visible)?;
        if !visible && grid.remove_sort(column as u32) {
            return self.commit_grid(grid, self.newest_first);
        }
        self.table = grid;
        Ok(())
    }

    /// <summary>依可見欄位調整資料欄位置，編號欄不可搬移，隱藏的欄位不會被重新打開。</summary>
    pub fn move_data_column(
        &mut self,
        column: RecordColumn,
        before: RecordColumn,
    ) -> Result<(), BricksError> {
        let index = |col| {
            self.table
                .columns()
                .iter()
                .position(|c| c.visible && c.hidable && c.id == col as u32)
                .ok_or_else(|| BricksError::invalid("records.fixed_or_hidden"))
        };
        let from = index(column)?;
        let to = index(before)?;
        self.table
            .move_column(from, if from < to { to - 1 } else { to })
    }

    /// <summary>選取新頁長時保留先前頁首紀錄所在頁，拒絕超過六筆的要求。</summary>
    pub fn change_page_size(&mut self, size: usize) -> Result<(), BricksError> {
        if !(1..=6).contains(&size) {
            return Err(BricksError::invalid("records.page_size"));
        }
        // 紀錄瀏覽器明確選擇保留先前頁首。與通用頁長重設共用同一份偏移計算。
        let mut grid = self.table.clone();
        grid.set_total_rows(self.matched);
        grid.set_page_size(self.effective_page_size())?;
        grid.set_page_index(self.page);
        grid.resize_page(size, bricks_list_data::PagePosition::KeepFirstRow)?;
        if size != self.page_size {
            self.store.clear_anchor();
        }
        self.page_size = size;
        self.page = grid.pagination().page_index;
        self.table = grid;
        Ok(())
    }
}
