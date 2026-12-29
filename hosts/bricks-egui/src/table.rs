//! 水平捲動只影響表格。欄位與列的掛載鍵決定身分，欄位換位時仍以當前次序提供無障礙索引。
use super::{BricksUi, MountId, Ui, UiBuilder, color};
use bricks_components::DataTableSpec;
use bricks_tokens::BricksError;
use egui::accesskit::{Role, SortDirection};

/// <summary>欄寬採邏輯點。只有主要排序欄標記方向，其餘順位可在欄名中呈現。</summary>
#[derive(Debug, Clone, Copy)]
pub struct TableColumn {
    pub mount: MountId,
    pub width: u16,
    pub sort: Option<SortDirection>,
}

/// <summary>繪製前檢查所有相對識別，避免已繪製半張表才發現同名掛載。</summary>
fn validate(
    spec: DataTableSpec<'_>,
    columns: &[TableColumn],
    rows: &[MountId],
) -> Result<(), BricksError> {
    if spec.mount == MountId::INVALID
        || columns.is_empty()
        || columns.len() != usize::from(spec.visible_columns)
        || spec.visible_columns > spec.total_columns
        || spec.page_index >= spec.page_count
        || spec.active_sorts > spec.visible_columns
        || rows.len() > spec.total_rows
        || columns.iter().filter(|col| col.sort.is_some()).count()
            != usize::from(spec.active_sorts > 0)
    {
        return Err(BricksError::invalid("table.dimensions"));
    }
    for (i, column) in columns.iter().enumerate() {
        if column.width == 0
            || column.mount == MountId::INVALID
            || columns[..i].iter().any(|c| c.mount == column.mount)
        {
            return Err(BricksError::invalid("table.header"));
        }
    }
    let mut seen = std::collections::HashSet::with_capacity(rows.len());
    for &key in rows {
        if key == MountId::INVALID || !seen.insert(key) {
            return Err(BricksError::invalid("table.row"));
        }
    }
    Ok(())
}

impl BricksUi<'_> {
    /// <summary>提供固定掛載的水平捲動與條紋資料表。每列由容器結束，呼叫端無須呼叫 end_row。表頭可放入普通按鈕，首欄為列標題。回呼的列索引為 None 時表示表頭。</summary>
    pub fn data_table(
        &self,
        ui: &mut Ui,
        spec: DataTableSpec<'_>,
        columns: &[TableColumn],
        rows: &[MountId],
        mut draw: impl FnMut(&mut Ui, Option<usize>, usize),
    ) -> Result<(), BricksError> {
        validate(spec, columns, rows)?;
        let key = self.namespace.with(("table", spec.mount));
        let width = columns.iter().map(|c| f32::from(c.width)).sum::<f32>()
            + 8. * (columns.len() - 1) as f32;
        egui::ScrollArea::horizontal()
            .id_salt(key.with("viewport"))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let table = ui.scope_builder(
                    UiBuilder::new()
                        .id(key)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                    |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8., 5.);
                        ui.set_width(width);
                        // 一次僅建立本頁的列。節點索引從零開始，包含第零列的表頭。
                        for index in 0..=rows.len() {
                            let row_key = key.with(index.checked_sub(1).map(|i| rows[i]));
                            self.table_row(ui, row_key, index, columns, &mut draw);
                        }
                    },
                );
                ui.ctx().accesskit_node_builder(table.response.id, |node| {
                    node.set_role(Role::Table);
                    node.set_label(spec.title);
                    node.set_column_count(columns.len());
                    node.set_row_count(rows.len() + 1);
                });
            });
        Ok(())
    }

    /// <summary>窄窗讓表頭按欄位順序折行，首欄保留整列操作區。節點鍵、排序方向與寬表一致。</summary>
    pub fn wrapped_table(
        &self,
        ui: &mut Ui,
        spec: DataTableSpec<'_>,
        columns: &[TableColumn],
        rows: &[MountId],
        mut draw: impl FnMut(&mut Ui, Option<usize>, usize),
    ) -> Result<(), BricksError> {
        validate(spec, columns, rows)?;
        let key = self.namespace.with(("table", spec.mount));
        let width = ui.available_width().floor().max(1.);
        let table = ui.scope_builder(UiBuilder::new().id(key), |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8., 5.);
            let count = columns.len();
            for index in 0..=rows.len() {
                let row_key = key.with(index.checked_sub(1).map(|i| rows[i]));
                let line = ui.scope_builder(UiBuilder::new().id(row_key), |ui| {
                    let bg = if index > 0 && index.is_multiple_of(2) {
                        color(self.tokens.surface.canvas_background)
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    egui::Frame::new()
                        .fill(bg)
                        .corner_radius(6.)
                        .show(ui, |ui| {
                            let mut start = 0;
                            while start < count {
                                // 表頭保留排序方向及次序的寬度。內容列先顯示識別和操作，再排其餘資料。
                                let capacity = if index == 0 {
                                    ((width + 8.) / 128.).floor() as usize
                                } else if start == 0 {
                                    1
                                } else {
                                    ((width + 8.) / 104.).floor() as usize
                                };
                                let n = (count - start).min(capacity.max(1));
                                let cell = ((width + 8.) / n as f32 - 8.).floor().max(1.) as u16;
                                ui.horizontal(|ui| {
                                    for (offset, column) in
                                        columns[start..start + n].iter().enumerate()
                                    {
                                        let header = TableColumn {
                                            width: cell,
                                            ..*column
                                        };
                                        draw_cell(
                                            ui,
                                            row_key,
                                            index,
                                            start + offset,
                                            &header,
                                            &mut draw,
                                        );
                                    }
                                });
                                start += n;
                            }
                        });
                });
                ui.ctx().accesskit_node_builder(line.response.id, |node| {
                    node.set_role(Role::Row);
                    node.set_row_index(index);
                });
            }
        });
        ui.ctx().accesskit_node_builder(table.response.id, |node| {
            node.set_role(Role::Table);
            node.set_label(spec.title);
            node.set_column_count(columns.len());
            node.set_row_count(rows.len() + 1);
        });
        Ok(())
    }

    /// <summary>列鍵來自資料來源，排序後移動整列，焦點跟隨控制項。條紋則依目前位置重算。</summary>
    fn table_row(
        &self,
        ui: &mut Ui,
        key: egui::Id,
        index: usize,
        columns: &[TableColumn],
        draw: &mut impl FnMut(&mut Ui, Option<usize>, usize),
    ) {
        let bg = if index > 0 && index.is_multiple_of(2) {
            color(self.tokens.surface.canvas_background)
        } else {
            egui::Color32::TRANSPARENT
        };
        let line = ui.scope_builder(UiBuilder::new().id(key), |ui| {
            egui::Frame::new()
                .fill(bg)
                .corner_radius(6.)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (column, header) in columns.iter().enumerate() {
                            draw_cell(ui, key, index, column, header, draw);
                        }
                    });
                });
        });
        ui.ctx().accesskit_node_builder(line.response.id, |node| {
            node.set_role(Role::Row);
            node.set_row_index(index);
        });
    }
}

/// <summary>保留內層按鈕和核取方塊的操作角色。索引和排序屬於外層儲存格。</summary>
fn draw_cell(
    ui: &mut Ui,
    row_key: egui::Id,
    index: usize,
    column: usize,
    header: &TableColumn,
    draw: &mut impl FnMut(&mut Ui, Option<usize>, usize),
) {
    let scope = UiBuilder::new()
        .id(row_key.with(header.mount))
        .layout(egui::Layout::top_down(egui::Align::Min));
    let cell = ui.scope_builder(scope, |ui| {
        ui.set_width(f32::from(header.width));
        ui.set_min_height(36.);
        draw(ui, index.checked_sub(1), column);
    });
    ui.ctx().accesskit_node_builder(cell.response.id, |node| {
        node.set_role(match (index, column) {
            (0, _) => Role::ColumnHeader,
            (_, 0) => Role::RowHeader,
            _ => Role::Cell,
        });
        node.set_column_index(column);
        node.set_row_index(index);
        if index == 0
            && let Some(sort) = header.sort
        {
            node.set_sort_direction(sort);
        }
    });
}
