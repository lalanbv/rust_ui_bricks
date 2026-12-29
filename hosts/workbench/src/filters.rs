//! 以同一套掛載和狀態產生條件面板。面板收合後保留移除入口和匯出提醒。
use super::*;
use bricks_components::{AccordionSpec, FilterChipSpec, TagSpec};
use bricks_resolve::ComponentVariant::{Primary, Secondary, Soft};
use bricks_tokens::MountId;

/// <summary>綁定畫面資料與輸入版本的條件候選。只有同一輪的正式查詢可接受此變更。</summary>
pub struct RecordRefinement {
    filters: RecordFilters,
    clear_text: bool,
    grid: u64,
    search: u64,
    input: InputStamp,
}

impl Workbench {
    /// <summary>凍結目前輸入範圍，日期、進度與放寬建議共用此交付路徑。</summary>
    pub fn refine_records(&self, filters: RecordFilters, clear_text: bool) -> RecordRefinement {
        RecordRefinement {
            filters,
            clear_text,
            grid: self.grid_revision,
            search: self.search_revision,
            input: self.input_stamp(),
        }
    }

    /// <summary>先驗證版本並發布完整順序，再一起更新文字與條件。失敗不撤銷原有跨頁選取。</summary>
    pub fn apply_refinement(&mut self, change: RecordRefinement) -> Result<(), BricksError> {
        if self.screen != Screen::Records
            || !self.accepts_input()
            || self.overlay_open()
            || self.settings.form.is_composing()
            || change.input != self.input_stamp()
            || change.grid != self.grid_revision
            || change.search != self.search_revision
        {
            return Err(BricksError::stale("records.scope"));
        }
        let grid = self
            .grid_revision
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("records.revision"))?;
        let search = self
            .search_revision
            .checked_add(u64::from(change.clear_text))
            .ok_or_else(|| BricksError::quota("records.search_revision"))?;
        self.records.apply_filters(
            if change.clear_text { "" } else { &self.search },
            change.filters,
        )?;
        if change.clear_text {
            self.search.clear();
        }
        self.grid_revision = grid;
        self.search_revision = search;
        self.resume_input();
        self.notice.clear();
        self.report(Ok(()));
        Ok(())
    }

    /// <summary>標題的展開狀態只由手風琴引擎持有，收合不改變條件。</summary>
    pub fn filter_panel(&self) -> AccordionSpec<'static> {
        AccordionSpec {
            title: "篩選與統計",
            expanded: self.panel.is_expanded(0),
        }
    }

    /// <summary>先放固定的標題，再放可收合的控制項，最後是可獨立移除的作用中條件。</summary>
    pub(crate) fn filter_group(&self) -> Group {
        let panel = self.filter_panel();
        let filters = self.records.filters();
        let make = |id, action, label, variant| Control {
            key: MountId::from_raw(id).unwrap_or(MountId::INVALID),
            action,
            label,
            variant,
            enabled: self.enabled(action),
            cells: Vec::new(),
        };
        let mut controls = vec![make(
            120,
            Action::Panel(!panel.expanded),
            if panel.expanded {
                "收合篩選"
            } else {
                "展開篩選"
            }
            .into(),
            Secondary,
        )];
        if panel.expanded {
            for facet in RecordFacet::ALL {
                let active = filters.contains(facet);
                controls.push(make(
                    121 + facet as u64,
                    Action::Filter(facet, !active),
                    if active {
                        format!("✓ {}", facet.label())
                    } else {
                        facet.label().into()
                    },
                    if active { Primary } else { Secondary },
                ));
            }
        }
        for facet in RecordFacet::ALL {
            if filters.contains(facet) {
                let tag = facet.tag();
                controls.push(make(
                    131 + facet as u64,
                    Action::RemoveFilter(facet, self.grid_revision),
                    format!("移除 {} ×", tag.label),
                    Soft,
                ));
            }
        }
        if !filters.is_empty() {
            controls.push(make(
                128,
                Action::ClearFilters,
                "清除篩選".into(),
                if self.records.scope_counts().matched == 0 {
                    Primary
                } else {
                    Secondary
                },
            ));
        }
        Group {
            title: panel.title.into(),
            controls,
        }
    }
}

impl Group {
    /// <summary>宿主依操作種類判別面板，翻譯標題不會影響掛載。</summary>
    pub fn filters(&self) -> bool {
        matches!(
            self.controls.first().map(|c| c.action),
            Some(Action::Panel(_))
        )
    }
}

impl Control {
    /// <summary>按下狀態取自已發布的條件，命令帶下一個目標值。</summary>
    pub fn chip(&self, app: &Workbench) -> Option<FilterChipSpec<'static>> {
        let Action::Filter(facet, _) = self.action else {
            return None;
        };
        Some(app.records.filters().chip(facet, self.key))
    }

    /// <summary>操作名稱同時包含移除動詞和條件名稱，輔助輸入無須猜測叉號用途。</summary>
    pub fn tag(&self) -> Option<TagSpec<'static>> {
        let Action::RemoveFilter(facet, _) = self.action else {
            return None;
        };
        Some(facet.tag())
    }
}

use bricks_components::{
    ComboboxAction, ComboboxCatalog, ControlledCombobox, EditError, EditStamp, Proposal,
};
use bricks_tokens::{CollectionId, RowIncarnation};

/// <summary>每個視窗一份受控站點草稿。示例目錄固定，照原有顯示順序附加按鍵排序的索引。</summary>
pub(super) fn station_field(
    instance: u64,
) -> Result<ControlledCombobox<'static, String>, BricksError> {
    const FIRST: RowIncarnation = match RowIncarnation::from_raw(1) {
        Some(id) => id,
        None => unreachable!(),
    };
    let catalog = ComboboxCatalog::new(
        CollectionId::try_from(1)?,
        &STATIONS,
        &[FIRST; 4],
        &[0, 2, 1, 3],
    )?;
    ControlledCombobox::new(MountId::try_from(instance)?, catalog, None)
}

/// <summary>查詢及選取修改站點草稿，明確套用時才替換取件區條件。</summary>
#[derive(Debug)]
pub enum RecordStationEvent {
    Edit(Proposal<ComboboxAction<String>>),
    Clear(EditStamp),
    Apply {
        source: EditStamp,
        grid: u64,
        search: u64,
        input: InputStamp,
    },
}

impl Workbench {
    /// <summary>原生投影借用同一份搜尋欄位與候選。</summary>
    pub fn record_station(&self) -> &ControlledCombobox<'static, String> {
        &self.record_station
    }

    /// <summary>非紀錄畫面、收合、組字或有其他輸入擁有者時禁止交付。</summary>
    fn station_available(&self) -> bool {
        self.screen == Screen::Records
            && self.accepts_input()
            && !self.overlay_open()
            && self.filter_panel().expanded
            && !self.settings.form.is_composing()
    }

    /// <summary>站點捷徑只替換三個取件區，保留可選取與停用條件。</summary>
    fn station_target(&self) -> Option<RecordFilters> {
        let review = self.record_station.freeze(false).ok()?;
        let id = self.record_station.deliver(review).ok()??;
        let mut next = self.records.filters();
        for (key, area) in [
            (0, RecordFacet::South),
            (7, RecordFacet::Riverside),
            (8, RecordFacet::Harbor),
        ] {
            next = next.with(area, id.key == key);
        }
        (matches!(id.key, 0 | 7 | 8) && next != self.records.filters()).then_some(next)
    }

    /// <summary>根據目前草稿與紀錄版本產生一次按鈕操作，無變更時停用。</summary>
    pub fn station_apply(&self) -> Option<RecordStationEvent> {
        if !self.station_available() || self.record_station.field().expanded() {
            return None;
        }
        self.station_target()?;
        Some(RecordStationEvent::Apply {
            source: self.record_station.field().stamp(),
            grid: self.grid_revision,
            search: self.search_revision,
            input: self.input_stamp(),
        })
    }

    /// <summary>只有套用分支能重查紀錄。先檢查輸入範圍、欄位、搜尋與列表版本，資料層成功發布後才推進紀錄版本。</summary>
    pub fn record_station_event(&mut self, event: RecordStationEvent) -> Result<(), EditError> {
        if !self.station_available() {
            return Err(EditError::Disabled);
        }
        let current = self.input_stamp();
        let field = &mut self.record_station;
        match event {
            RecordStationEvent::Edit(input) => {
                if let Some(choice) = field.update(input)? {
                    field.accept(choice)?;
                }
            }
            RecordStationEvent::Clear(stamp) => {
                let choice = field.clear(stamp)?;
                field.accept(choice)?;
            }
            RecordStationEvent::Apply {
                source,
                grid,
                search,
                input,
            } => {
                if source != field.field().stamp()
                    || grid != self.grid_revision
                    || search != self.search_revision
                    || input != current
                {
                    return Err(EditError::Stale);
                }
                if field.field().expanded() {
                    return Err(EditError::Invalid);
                }
                let filters = self.station_target().ok_or(EditError::Unchanged)?;
                let revision = self
                    .grid_revision
                    .checked_add(1)
                    .ok_or(EditError::Exhausted)?;
                self.records
                    .apply_filters(&self.search, filters)
                    .map_err(|_| EditError::Invalid)?;
                self.grid_revision = revision;
                self.notice.clear();
                self.report(Ok(()));
            }
        }
        self.resume_input();
        Ok(())
    }
}
