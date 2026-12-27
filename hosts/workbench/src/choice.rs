//! 兩個參考應用共用的受控開關、核取方塊及單選群組，與按鈕配色彼此獨立。
use super::*;
use bricks_components::{CheckboxSpec, RadioGroupSpec, SwitchSpec};
pub use bricks_components::{Checked, ChoiceChange, ChoiceKind, ChoiceSpec};
use bricks_tokens::MountId;

const RADII: [RadiusScale; 3] = [RadiusScale::Sharp, RadiusScale::Rounded, RadiusScale::Soft];
const SPACING: [Density; 3] = [Density::Compact, Density::Normal, Density::Comfortable];

/// <summary>跨回合保留命令時，一併綁定目前的發布及選取範圍。相同表頭鍵不可跨頁套用。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChoiceIntent {
    pub change: ChoiceChange,
    pub stamp: ChoiceStamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChoiceStamp {
    pub instance: u64,
    pub prompt_generation: u64,
    pub publication: u64,
    pub keys: [u32; 6],
    pub selection: u64,
    pub collection: u64,
    pub order: u64,
    pub layout: u64,
}

impl Control {
    /// <summary>鍵盤與指標依相同的控制項狀態決定是否有動作。已選的單選項不重發主題。</summary>
    pub fn activation(&self, app: &Workbench) -> Option<Action> {
        if self.choice(app).is_some() {
            return app.resolve_choice(self.intent(app)?);
        }
        (self.enabled && app.enabled(self.action)).then_some(self.action)
    }

    /// <summary>只把有操作資格的變更交給延遲訊息。原生回填和同值操作無須送出。</summary>
    pub fn intent(&self, app: &Workbench) -> Option<ChoiceIntent> {
        let change = self.choice(app)?.activate()?;
        Some(ChoiceIntent {
            change,
            stamp: app.choice_stamp(change.kind),
        })
    }

    /// <summary>單選群組只保留一個循序鍵盤焦點，組內移動由方向鍵負責。</summary>
    pub fn tab_stop(&self, app: &Workbench) -> bool {
        self.enabled
            && !self.choice(app).is_some_and(|spec| {
                matches!(spec.kind, ChoiceKind::Radio { .. }) && !spec.checked()
            })
    }

    /// <summary>透過語義與穩定鍵產生顯示狀態，不解析標籤、圖示或樣式變體。</summary>
    pub fn choice<'a>(&'a self, app: &Workbench) -> Option<ChoiceSpec<'a>> {
        let disabled = !self.enabled || !app.enabled(self.action);
        let mount = self.key;
        match self.action {
            Action::Mode => Some(
                SwitchSpec {
                    mount,
                    label: "深色模式",
                    disabled,
                    checked: app.theme().appearance.mode == ThemeMode::Dark,
                }
                .into(),
            ),
            Action::Filter(..) => Some(self.chip(app)?.choice(disabled)),
            Action::Layout(view) => {
                let segments = app.view_segments();
                let index = super::table::VIEWS.iter().position(|v| *v == view)?;
                RadioGroupSpec {
                    mount: segments.mount,
                    legend: "檢視方式",
                    options: segments.labels,
                    selected_index: segments.selected_index,
                }
                .option(index, mount, disabled)
                .ok()
            }
            Action::ShowColumn(_) | Action::MultiSort => Some(
                CheckboxSpec {
                    mount,
                    label: &self.label,
                    disabled,
                    indeterminate: false,
                    checked: if let Action::ShowColumn(col) = self.action {
                        app.column_visible(col)
                    } else {
                        app.multi_sort
                    },
                }
                .into(),
            ),
            Action::SelectPage => {
                let state = app.records.header_state();
                Some(
                    CheckboxSpec {
                        mount,
                        label: "全選本頁",
                        disabled,
                        checked: state == HeaderCheckState::Checked,
                        indeterminate: state == HeaderCheckState::Indeterminate,
                    }
                    .into(),
                )
            }
            Action::Toggle(key, _) => Some(
                CheckboxSpec {
                    mount,
                    label: &self.label,
                    disabled,
                    checked: app.records.store.is_selected(key),
                    indeterminate: false,
                }
                .into(),
            ),
            Action::Radius(value) => RadioGroupSpec {
                mount: MountId::from_raw(600)?,
                legend: "圓角",
                options: &["直角", "圓角", "柔和"],
                selected_index: RADII.iter().position(|v| *v == app.settings.draft.radius)?,
            }
            .option(RADII.iter().position(|v| *v == value)?, mount, disabled)
            .ok(),
            Action::Density(value) => RadioGroupSpec {
                mount: MountId::from_raw(601)?,
                legend: "間距",
                options: &["緊湊", "標準", "寬鬆"],
                selected_index: SPACING
                    .iter()
                    .position(|v| *v == app.settings.draft.density)?,
            }
            .option(SPACING.iter().position(|v| *v == value)?, mount, disabled)
            .ok(),
            _ => None,
        }
    }
}

impl Workbench {
    /// <summary>紀錄核取方塊綁定本頁成員和選取版次，檢視與欄位還須比對版面版本，外觀開關只綁定發布。</summary>
    pub fn choice_stamp(&self, kind: ChoiceKind) -> ChoiceStamp {
        let list = kind == ChoiceKind::Checkbox && self.screen == Screen::Records;
        ChoiceStamp {
            instance: self.instance,
            prompt_generation: self.prompt_generation(),
            layout: if self.screen == Screen::Records && kind != ChoiceKind::Switch {
                self.grid_revision
            } else {
                0
            },
            publication: self.theme().publication_id.raw(),
            keys: if list {
                self.records.current_page_keys()
            } else {
                [0; 6]
            },
            collection: if list {
                self.records.store.collection_revision()
            } else {
                0
            },
            order: if list {
                // 搜尋條件更換後鍵序可能相同，核取仍須綁定原始畫面的發布。
                self.records.store.navigation_publication()
            } else {
                0
            },
            selection: if list {
                self.records.store.selection_revision()
            } else {
                0
            },
        }
    }

    /// <summary>用當前頁面重新定位原始意圖。卸載的列、已選項與重送不會反向切換。</summary>
    pub fn resolve_choice(&self, intent: ChoiceIntent) -> Option<Action> {
        let change = intent.change;
        if !self.accepts_input()
            || self.overlay_open()
            || intent.stamp != self.choice_stamp(change.kind)
        {
            return None;
        }
        self.groups()
            .into_iter()
            .flat_map(|g| g.controls)
            .find_map(|c| {
                if c.key == change.mount && c.choice(self)?.accepts(change) {
                    return Some(c.action);
                }
                None
            })
    }

    /// <summary>群組方向鍵在可用選項之間循環，只有當前焦點屬於單選群組才攔截。</summary>
    pub fn radio_step(&self, focus: MountId, forward: bool) -> Option<(MountId, Action)> {
        for group in self.groups() {
            let mut choices = group
                .controls
                .iter()
                .filter_map(|c| {
                    let choice = c.choice(self)?;
                    if let ChoiceKind::Radio { group, .. } = choice.kind
                        && !choice.disabled
                    {
                        return Some((group, c.key, c.action));
                    }
                    None
                })
                .collect::<Vec<_>>();
            if let Some(&(id, _, _)) = choices.iter().find(|(_, key, _)| *key == focus) {
                choices.retain(|(g, _, _)| *g == id);
                if choices.len() < 2 {
                    return None;
                }
                let index = choices.iter().position(|(_, key, _)| *key == focus)?;
                // 群組皆為固定小集合，使用同一分段引擎實作首尾循環。
                let mut engine =
                    bricks_behavior::SegmentedEngine::<16>::new(choices.len(), index).ok()?;
                let next = engine.handle_key(if forward {
                    bricks_behavior::SegmentedKey::Next
                } else {
                    bricks_behavior::SegmentedKey::Prev
                });
                return Some((choices[next].1, choices[next].2));
            }
        }
        None
    }
}

impl Workbench {
    /// <summary>逐幀走過畫面上實際可用的選項與指令。以相同的受控票驗證停用、混合、全選和跨頁。</summary>
    pub fn choice_probe(&mut self, frame: u32) -> Option<Action> {
        if !self.accepts_input() || !self.test_output() {
            return None;
        }
        let target = match (self.screen, frame) {
            (Screen::Settings, 1) => 60,
            (Screen::Settings, 2) => 63,
            (Screen::Settings, 3) => 108,
            (Screen::Settings, 4) => 41,
            (Screen::Settings, 5) => {
                self.edit("保留這份草稿");
                40
            }
            (Screen::Settings, 6 | 8) => {
                let id = self.prompt.as_ref()?.id;
                if self.prompt_positive(id) != Some(false) {
                    return None;
                }
                return Some(Action::Reply(id, frame == 8));
            }
            (Screen::Settings, 7)
                if self.text() == "保留這份草稿" && self.pending_prompts() == 0 =>
            {
                40
            }
            (Screen::Records, 1) => 3418,
            (Screen::Records, 2) => {
                if self.records.header_state() != HeaderCheckState::Indeterminate {
                    return None;
                }
                println!("部分選取一筆");
                53
            }
            (Screen::Records, 3) => {
                if self.records.header_state() != HeaderCheckState::Checked
                    || self.records.store.selected_count() != 5
                {
                    return None;
                }
                println!("已全選五筆可用紀錄");
                self.edit("沒有這筆印件");
                return None;
            }
            (Screen::Records, 4) => {
                let summary = self.records.summary();
                if summary.off_page != 5 || summary.progress.is_some() || summary.empty.is_none() {
                    return None;
                }
                58
            }
            (Screen::Records, 5) => {
                let summary = self.records.summary();
                if !self.text().is_empty()
                    || summary.badge.count != Some(5)
                    || summary.progress?.percent != 100
                {
                    return None;
                }
                println!("空態清除後保留五筆");
                55
            }
            (Screen::Records, 6) => 3412,
            (Screen::Records, 7) => 57,
            (Screen::Records, 8) => return self.prompt.as_ref().map(|p| Action::Reply(p.id, true)),
            (Screen::Settings, 9)
                if self.text() == self.settings.baseline.name
                    && !self.enabled(Action::Discard)
                    && self.pending_prompts() == 0 =>
            {
                10
            }
            (Screen::Records, 9) => 71,
            (Screen::Records, 10) if self.records.view_mode == RecordViewMode::CardGrid => 72,
            (Screen::Records, 11) => 104,
            (Screen::Records, 12) => 81,
            (Screen::Records, 13) => 101,
            (Screen::Records, 14)
                if self.records.current_page_keys() == [2405, 2408, 2412, 2414, 2417, 2407] =>
            {
                93
            }
            (Screen::Records, 15) => 82,
            (Screen::Records, 16) => 59,
            (Screen::Records, 17) if self.table_probe_passed() => {
                println!("表格多欄排序與換位通過");
                120
            }
            (Screen::Records, 18) if self.filter_panel().expanded => 121,
            (Screen::Records, 19) if self.records.scope_counts().matched == 5 => 123,
            (Screen::Records, 20) if self.records.scope_counts().eligible == 9 => 125,
            (Screen::Records, 21)
                if self.records.scope_counts().matched == 1
                    && self.records.current_page_keys()[0] == 2414 =>
            {
                120
            }
            (Screen::Records, 22)
                if !self.filter_panel().expanded && self.records.scope_counts().hidden == 6 =>
            {
                131
            }
            (Screen::Records, 23)
                if self.records.scope_counts().matched == 0
                    && self.records.scope_counts().hidden == 6
                    && self.records.summary().empty.is_some() =>
            {
                57
            }
            (Screen::Records, 24) => {
                let prompt = self.prompt.as_ref()?;
                if !prompt.message.contains("隱藏 6 筆") {
                    return None;
                }
                println!("條件外六筆確認通過");
                return Some(Action::Reply(prompt.id, false));
            }
            (Screen::Records, 25)
                if self.prompt.is_none() && self.records.scope_counts().matched == 0 =>
            {
                128
            }
            (Screen::Records, 26)
                if self.table_probe_passed()
                    && self.records.filters().is_empty()
                    && self.records.scope_counts().hidden == 0
                    && !self.filter_panel().expanded =>
            {
                println!("組合篩選與移除標籤通過");
                10
            }
            _ => return None,
        };
        let control = self
            .groups()
            .into_iter()
            .flat_map(|g| g.controls)
            .find(|c| c.key.raw() == target && c.enabled)?;
        control.activation(self)
    }
}
