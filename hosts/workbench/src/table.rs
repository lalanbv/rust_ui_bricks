//! 紀錄頁的欄位與控制項由模型一次投影。第一個欄位固定呈現帶編號的核取方塊。
use super::*;
use bricks_components::{DataTableSpec, SegmentedControlSpec};
use bricks_list_data::SortDirection;
use bricks_resolve::ComponentVariant::{Primary, Secondary, Soft};
use bricks_tokens::MountId;

pub const VIEWS: [RecordViewMode; 3] = [
    RecordViewMode::List,
    RecordViewMode::CardGrid,
    RecordViewMode::Table,
];

impl Workbench {
    /// <summary>比對實際交付給宿主的表頭、內容及跨頁選取。各宿主的視窗驗證共用此斷言。</summary>
    pub fn table_probe_passed(&self) -> bool {
        let Some(group) = self.groups().into_iter().find(|g| g.header_count() > 0) else {
            return false;
        };
        let (headers, rows) = group.controls.split_at(group.header_count());
        headers.iter().map(|c| c.key.raw()).eq([101, 104, 102])
            && headers[1].primary_sort(self) == Some("ascending")
            && self.records.sort_priority(RecordColumn::Number) == Some((2, SortDirection::Asc))
            && self.records.store.selected_count() == 6
            && self.records.page_size == 3
            && self.multi_sort
            && rows.iter().map(|c| c.key.raw()).eq([3405, 3408, 3412])
            && rows[0].cells == ["南區", "南境旅行手冊"]
            && rows[2].choice(self).is_some_and(|spec| spec.checked())
    }

    /// <summary>分段控制器的穩定群組和當前選取，使用檢視類型而非按鈕文字定址。</summary>
    pub fn view_segments(&self) -> SegmentedControlSpec<'static> {
        SegmentedControlSpec {
            mount: MountId::from_raw(602).unwrap_or(MountId::INVALID),
            labels: &["列表", "卡片", "表格"],
            selected_index: VIEWS
                .iter()
                .position(|v| *v == self.records.view_mode)
                .unwrap_or_default(),
            full_width: false,
        }
    }

    /// <summary>欄位標題與表格的宿主掛載跨翻頁固定。</summary>
    pub fn grid_spec(&self) -> DataTableSpec<'static> {
        self.records
            .table_spec(MountId::from_raw(603).unwrap_or(MountId::INVALID))
    }

    /// <summary>所見欄位與排序鍵一致。編號總是在第一欄，其他欄可個別關閉。</summary>
    pub fn column_visible(&self, column: RecordColumn) -> bool {
        self.records.visible_columns().any(|item| item == column)
    }

    /// <summary>把最後一個可見資料欄移到編號後，讓鍵盤和觸控都能調整順序。</summary>
    pub(crate) fn rotate_columns(&mut self) -> Result<(), BricksError> {
        let mut columns = self.records.visible_columns().skip(1);
        let first = columns.next();
        let last = columns.last();
        if let (Some(first), Some(last)) = (first, last) {
            self.records.move_data_column(last, first)?;
        }
        Ok(())
    }

    /// <summary>先建立操作和欄位，再用相同欄位順序投影每一列。空結果仍可調整檢視或取消搜尋。</summary>
    pub(crate) fn record_groups(&self, mode: Control) -> Vec<Group> {
        let r = &self.records;
        let spec = self.grid_spec();
        let table = r.view_mode == RecordViewMode::Table;
        let make = |id, action, label: &str, variant| Control {
            key: MountId::from_raw(id).unwrap_or(MountId::INVALID),
            action,
            label: label.into(),
            variant,
            enabled: self.enabled(action),
            cells: Vec::new(),
        };
        let segments = self.view_segments();
        let views = Group {
            title: "檢視方式".into(),
            controls: VIEWS
                .into_iter()
                .enumerate()
                .map(|(i, view)| {
                    make(
                        70 + i as u64,
                        Action::Layout(view),
                        segments.labels[i],
                        if segments.selected_index == i {
                            Primary
                        } else {
                            Secondary
                        },
                    )
                })
                .collect(),
        };
        let mut tools = vec![
            mode,
            make(
                51,
                Action::Sort,
                if r.newest_first {
                    "改為最早在前"
                } else {
                    "改為最新在前"
                },
                Secondary,
            ),
            make(
                59,
                Action::Resize,
                if r.page_size == 6 {
                    "改為每頁 3 筆"
                } else {
                    "改為每頁 6 筆"
                },
                Secondary,
            ),
            make(53, Action::SelectPage, "全選本頁", Soft),
        ];
        if spec.active_sorts > 0 {
            tools.push(make(83, Action::ClearSort, "清除欄位排序", Secondary));
        }
        if !self.search.is_empty() {
            tools.push(make(
                58,
                Action::ResetSearch,
                "清除搜尋",
                if r.summary().empty.is_some() {
                    Primary
                } else {
                    Secondary
                },
            ));
        }
        let mut groups = vec![
            self.filter_group(),
            views,
            Group {
                title: format!(
                    "第 {} / {} 頁　·　共 {} 筆",
                    spec.page_index + 1,
                    spec.page_count,
                    spec.total_rows
                ),
                controls: tools,
            },
        ];
        let mut rows = Vec::new();
        if table {
            let mut controls = vec![make(81, Action::MultiSort, "多欄排序", Soft)];
            for column in RecordColumn::ALL.into_iter().skip(1) {
                controls.push(make(
                    90 + column as u64,
                    Action::ShowColumn(column),
                    column.label(),
                    Soft,
                ));
            }
            controls.push(make(82, Action::RotateColumns, "末欄移到前面", Secondary));
            groups.push(Group {
                title: "排序與顯示欄位".into(),
                controls,
            });
            for column in r.visible_columns() {
                let priority = r.sort_priority(column);
                let label = if let Some((rank, direction)) = priority {
                    let arrow = if direction == SortDirection::Asc {
                        "↑"
                    } else {
                        "↓"
                    };
                    format!("{} {arrow}{rank}", column.label())
                } else {
                    column.label().to_owned()
                };
                rows.push(make(
                    100 + column as u64,
                    Action::SortColumn(column, false),
                    &label,
                    if priority.is_some() {
                        Primary
                    } else {
                        Secondary
                    },
                ));
            }
        }
        for &rec in r.current_page_slice().0 {
            let state = if rec.eligible { "" } else { "停用 " };
            let mut label = format!("{state}#{}", rec.id);
            if !table {
                let sep = if r.view_mode == RecordViewMode::List {
                    "  ·  "
                } else {
                    "\n"
                };
                label.push_str(&format!("{sep}{}  ·  {}", rec.title, rec.owner));
            }
            let mut control = make(
                1000 + u64::from(rec.id),
                Action::Toggle(rec.id, false),
                &label,
                if r.store.is_selected(rec.id) {
                    Primary
                } else {
                    Secondary
                },
            );
            if table {
                control.cells = r
                    .visible_columns()
                    .filter_map(|col| col.text(rec))
                    .collect();
            }
            rows.push(control);
        }
        if !rows.is_empty() {
            groups.push(Group {
                title: if table {
                    format!(
                        "{}　·　{} 欄　·　{} 項排序",
                        spec.title, spec.visible_columns, spec.active_sorts
                    )
                } else {
                    spec.title.into()
                },
                controls: rows,
            });
        }
        groups.push(Group {
            title: "翻頁與匯出".into(),
            controls: vec![
                make(54, Action::Previous, "上一頁", Secondary),
                make(55, Action::Next, "下一頁", Secondary),
                make(56, Action::Clear, "清除選取", Secondary),
                make(57, Action::Export, "匯出 CSV", Primary),
            ],
        });
        groups
    }
}

impl Group {
    /// <summary>有表頭的群組由連續欄位操作和資料列組成，其餘群組一律回傳零。</summary>
    pub fn header_count(&self) -> usize {
        self.controls
            .iter()
            .take_while(|c| matches!(c.action, Action::SortColumn(..)))
            .count()
    }

    /// <summary>只有掛載於檢視切換的單選群組使用相連的分段外觀。</summary>
    pub fn segmented(&self) -> bool {
        self.controls
            .first()
            .is_some_and(|c| matches!(c.action, Action::Layout(_)))
    }
}

impl Control {
    /// <summary>欄寬以業務欄位決定，隱藏或移位後表頭和資料使用同一寬度。</summary>
    pub fn header_width(&self) -> u16 {
        match self.action {
            Action::SortColumn(RecordColumn::Title, _) => 198,
            Action::SortColumn(RecordColumn::Number, _) => 142,
            _ => 128,
        }
    }

    /// <summary>僅對首要排序欄標示無障礙排序方向，其他欄保留可見順位。</summary>
    pub fn primary_sort(&self, app: &Workbench) -> Option<&'static str> {
        let Action::SortColumn(col, _) = self.action else {
            return None;
        };
        match app.records.sort_priority(col) {
            Some((1, SortDirection::Asc)) => Some("ascending"),
            Some((1, SortDirection::Desc)) => Some("descending"),
            _ => None,
        }
    }
}
