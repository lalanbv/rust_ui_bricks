//! 以同一套掛載和狀態產生條件面板。面板收合後保留移除入口和匯出提醒。
use super::*;
use bricks_components::{AccordionSpec, FilterChipSpec, TagSpec};
use bricks_resolve::ComponentVariant::{Primary, Secondary, Soft};
use bricks_tokens::MountId;

impl Workbench {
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
