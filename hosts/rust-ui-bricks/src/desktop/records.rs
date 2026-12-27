//! 內嵌與獨立視窗共用的紀錄頁。輸入分派和匯出確認由桌面應用處理。
use super::*;
use crate::{
    Icon, Theme, View,
    skin::{Palette as Colors, sized},
};
use bricks_tokens::{BricksError, ThemeMode};
use bricks_workbench::{ChoiceIntent, Group, RecordStationEvent};
use egui::{Response, vec2};

/// <summary>保留搜尋、選取、欄位順序和當前頁的印件紀錄瀏覽器。只有確認匯出才會寫入資料。</summary>
pub struct RecordBrowser(App, Option<Theme>);
impl RecordBrowser {
    /// <summary>組字或確認浮層進行中時，外層導覽必須保留此頁的焦點及輸入所有權。</summary>
    pub fn can_leave(&self) -> bool {
        !self.0.data.overlay_open() && !self.0.data.settings.form.is_composing()
    }

    /// <summary>獨立載入預設工作區的正式外觀及匯出目錄。</summary>
    pub fn open() -> Result<Self, BricksError> {
        Self::loaded(Workbench::open(Screen::Records)?)
    }
    /// <summary>指定本機資料目錄，不與其他應用混用設定與匯出檔。</summary>
    pub fn at(directory: impl Into<std::path::PathBuf>) -> Result<Self, BricksError> {
        Self::loaded(Workbench::at(Screen::Records, directory.into())?)
    }
    /// <summary>從現有設定中心掛載，僅採用成功儲存的版本，不讀取未儲存草稿。</summary>
    pub fn from_settings(center: &SettingsCenter) -> Result<Self, BricksError> {
        let mut data = Workbench::at(Screen::Records, center.0.data.directory.clone())?;
        data.sync_record_style(center.has_saved_settings().then(|| center.saved()))?;
        Self::new(data)
    }
    /// <summary>進入前同步同一工作區的外觀，拒絕跨目錄轉用原有匯出目標。</summary>
    pub fn sync_settings(&mut self, center: &SettingsCenter) -> Result<(), BricksError> {
        if self.0.data.directory != center.0.data.directory {
            return Err(BricksError::invalid("records.directory"));
        }
        self.1 = None;
        self.0.record_palette = None;
        self.0
            .data
            .sync_record_style(center.has_saved_settings().then(|| center.saved()))
    }
    /// <summary>切入時沿用主視窗選定的配色，不寫入持久設定。框架控制項同步明暗及品牌。</summary>
    pub fn preview_theme(&mut self, theme: Theme) -> Result<(), BricksError> {
        use bricks_tokens::BrandPreset;
        let mut style = self
            .0
            .data
            .record_style()
            .cloned()
            .unwrap_or_else(|| self.0.data.settings.baseline.clone());
        style.mode = if theme == Theme::Midnight {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        style.brand = match theme {
            Theme::Nordic => BrandPreset::Nordic,
            Theme::Plum => BrandPreset::Plum,
            _ => BrandPreset::Frost,
        };
        self.0.data.sync_record_style(Some(&style))?;
        self.1 = Some(theme);
        self.0.record_palette = Some(theme.palette());
        Ok(())
    }
    /// <summary>工作區可在按下明暗開關後同步其他頁面，原本的正式設定仍留在磁碟。</summary>
    pub fn dark(&self) -> bool {
        self.0.data.theme().appearance.mode == ThemeMode::Dark
    }
    /// <summary>從目錄載入時先核對設定格式，不建立或覆寫現有檔案。</summary>
    fn loaded(mut data: Workbench) -> Result<Self, BricksError> {
        data.load_record_style()?;
        Self::new(data)
    }
    /// <summary>掛載內嵌頁，停用所有自動操作。</summary>
    fn new(data: Workbench) -> Result<Self, BricksError> {
        let mut app = App::new(data, false)?;
        app.embedded = true;
        Ok(Self(app, None))
    }
    /// <summary>在現有視窗顯示。使用者按下返回時為真。保留物件即可在再次進入時延續查詢。</summary>
    pub fn show(&mut self, ctx: &Context) -> bool {
        self.0.record_palette = self.1.map(|theme| {
            if (theme == Theme::Midnight)
                == (self.0.data.theme().appearance.mode == ThemeMode::Dark)
            {
                theme.palette()
            } else if theme == Theme::Midnight {
                Theme::Frost.palette()
            } else {
                Theme::Midnight.palette()
            }
        });
        self.0.show_embedded(ctx)
    }
    /// <summary>可讀取當前頁、排序和選取內容。編輯緩衝與確認票據由頁面持有。</summary>
    pub fn model(&self) -> &bricks_components::apps::RecordsModel {
        &self.0.data.records
    }
    /// <summary>不含預編輯文字的正式查詢。</summary>
    pub fn query(&self) -> &str {
        self.0.data.text()
    }
    /// <summary>取得包含本頁暫時深淺模式的配色和材質。</summary>
    pub fn palette(&self) -> Colors {
        self.0
            .record_palette
            .unwrap_or_else(|| colors(&self.0.data))
    }
}

/// <summary>開啟單獨的原生紀錄瀏覽器視窗。</summary>
pub fn run_records() -> Result<(), Box<dyn std::error::Error>> {
    run(Screen::Records)
}

/// <summary>文字、主題控制和卡片依據同一輪正式發布繪製。</summary>
fn colors(data: &Workbench) -> Colors {
    let mode = data.theme().appearance.mode;
    if let Some(style) = data.record_style() {
        Colors::brand(style.brand, mode).with_surface(style.surface, style.radius, style.density)
    } else {
        Colors::brand(bricks_tokens::BrandPreset::Clay, mode)
    }
}
pub(super) struct Page<'a> {
    pub data: &'a Workbench,
    pub view: &'a BricksUi<'a>,
    pub embedded: bool,
    pub palette: Option<Colors>,
    pub groups: &'a [Group],
    pub main_id: Id,
    pub buffer: &'a mut String,
    pub composition: &'a mut bricks_egui::Composition,
    pub rows: &'a mut detail::Rows,
    pub page_field: &'a mut Option<Id>,
    pub return_focus: &'a mut Option<Id>,
}
#[derive(Default)]
pub(super) struct Events {
    pub station: Option<RecordStationEvent>,
    pub station_focus: bool,
    pub station_composing: bool,
    pub command: Option<Action>,
    pub commands: bool,
    pub back: bool,
    pub choice: Option<ChoiceIntent>,
    pub focus: Option<Id>,
    pub trigger: Option<(MountId, Response)>,
    pub field: Option<Response>,
    pub row: Option<RowEvent>,
}

/// <summary>工具列固定在可見區。選取摘要、篩選、檢視方式、資料和匯出使用共用的緊湊卡片。</summary>
pub(super) fn draw(ctx: &Context, mut app: Page<'_>) -> Events {
    let view = app.view;
    let t = app.palette.unwrap_or_else(|| colors(app.data));
    let mut theme = if app.data.theme().appearance.mode == ThemeMode::Dark {
        Theme::Midnight
    } else {
        Theme::Frost
    };
    let inset = if ctx.content_rect().width() < 500. {
        12
    } else {
        20
    };
    let locked = app.data.overlay_open();
    let mut out = Events::default();
    egui::TopBottomPanel::top("records-actions")
        .show_separator_line(false)
        .frame(
            Frame::NONE
                .fill(t.paper)
                .inner_margin(egui::Margin::symmetric(inset, 12)),
        )
        .show(ctx, |ui| {
            if locked {
                ui.disable();
            }
            ui.horizontal(|ui| {
                let mut row = View::new(ui, &mut theme);
                row.t = t;
                let width = row.ui.available_width();
                let short = width < 410.;
                let key_width = if short { 86. } else { 124. };
                let account = app.data.record_style().map_or("鏽磚", |v| &v.name);
                let status = format!("{account}  /  印務工作台");
                out.back = row.page_title(
                    width - key_width - 18.,
                    app.data.title(),
                    &status,
                    false,
                    app.embedded,
                );
                let launcher = Palette::launcher();
                out.commands = row
                    .toolbar_button(
                        if short { "快速命令" } else { &launcher },
                        key_width,
                        false,
                        true,
                    )
                    .clicked();
            });
        });
    egui::CentralPanel::default()
        .frame(Frame::NONE.fill(t.bg).inner_margin(inset))
        .show(ctx, |ui| {
            view.show(ui, |ui| {
                if locked {
                    ui.disable();
                }

                body_style(ui, t);
                egui::ScrollArea::vertical()
                    .id_salt("records-content")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        search(
                            ctx,
                            &mut app,
                            &mut View {
                                ui,
                                theme: &mut theme,
                                t,
                            },
                            &mut out,
                        );
                        let groups = app.groups;
                        let mut draw_group = |ui: &mut egui::Ui, g: &Group| {
                            group(
                                &mut app,
                                &mut View {
                                    ui,
                                    theme: &mut theme,
                                    t,
                                },
                                g,
                                &mut out,
                            )
                        };
                        // 只合併收合且沒有條件標籤的面板。展開後統計和篩選選項取回完整寬度。
                        let remaining = match groups {
                            [filters, views, rest @ ..]
                                if filters.filters()
                                    && filters.controls.len() == 1
                                    && views.segmented()
                                    && ui.available_width() >= 570. =>
                            {
                                ui.columns(2, |slots| {
                                    draw_group(&mut slots[0], filters);
                                    draw_group(&mut slots[1], views);
                                });
                                rest
                            }
                            all => all,
                        };
                        for group in remaining {
                            draw_group(ui, group);
                        }
                    });
            });
        });
    out
}

/// <summary>局部的字體和控制項樣式不會影響返回後的其他頁面。</summary>
fn body_style(ui: &mut egui::Ui, t: Colors) {
    let body = sized(ui, 13., false);
    let button = sized(ui, 13., true);
    let style = ui.style_mut();
    style.text_styles.insert(egui::TextStyle::Body, body);
    style.text_styles.insert(egui::TextStyle::Button, button);
    style.spacing.item_spacing = t.cards.spacing();
    style.spacing.item_spacing.y -= 2.;
    style.spacing.button_padding = vec2(11., 6.);
    style.visuals.widgets.inactive.weak_bg_fill = t.neutral;
    style.visuals.widgets.inactive.bg_fill = t.neutral;
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1_f32, t.border);
    style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.4_f32, t.text);
    style.visuals.widgets.inactive.corner_radius = t.cards.control_radius(10).into();
    style.visuals.widgets.hovered.weak_bg_fill = t.chosen;
    style.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1_f32, t.blue);
    style.visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.4_f32, t.marked);
    style.visuals.widgets.hovered.corner_radius = t.cards.control_radius(10).into();
}

/// <summary>搜尋列共用設定頁的原生編輯器，預編輯文字不會觸發篩選。</summary>
fn search(ctx: &Context, app: &mut Page<'_>, body: &mut View<'_>, out: &mut Events) {
    let t = body.t;
    let view = app.view;
    // 保留工具列內距的密度差異，讓預設高度下也能直接看到資料列。
    body.compact_card("records-search", |card| {
        card.ui.spacing_mut().item_spacing = vec2(8., 5.);
        out.field = Some(app.composition.edit(ctx, app.main_id, app.buffer, |value| {
            settings::field(
                card,
                app.main_id,
                app.data.field_label(),
                "輸入關鍵字搜尋印件",
                value,
                app.data.error,
            )
        }));
        let ui = &mut *card.ui;
        let page = app.data.page_size_control();
        let summary = app.data.records.summary();
        let (editor, change) = if ui.available_width() >= 610. && summary.empty.is_none() {
            ui.columns(2, |slots| {
                view.record_summary(&mut slots[0], summary);
                view.number_stepper(&mut slots[1], page.spec())
            })
        } else {
            view.record_summary(ui, summary);
            view.number_stepper(ui, page.spec())
        };
        *app.page_field = Some(editor.id);
        if let Some(e) = change {
            out.command = page.accept(e);
        }

        if !app.data.notice.is_empty() {
            ui.colored_label(
                if app.data.error { t.danger } else { t.dim },
                &app.data.notice,
            );
        }
    });
}

/// <summary>按控制項的穩定掛載建立分組，不以會改變的頁碼文字識別。</summary>
fn group(app: &mut Page<'_>, body: &mut View<'_>, group: &Group, out: &mut Events) {
    let t = body.t;
    let view = app.view;
    let key = group.controls.first().map(|c| c.key);
    body.compact_card(("records-group", key), |card| {
        let icon = if group.filters() {
            Icon::Settings
        } else if group.segmented() {
            Icon::Layout
        } else if group.controls.iter().any(|c| c.action == Action::Export) {
            Icon::Share
        } else if group.controls.iter().any(|c| c.action == Action::Sort) {
            Icon::Dashboard
        } else {
            Icon::Records
        };
        card.ui.spacing_mut().item_spacing = vec2(8., 4.);
        card.section(icon, &group.title);
        if group.filters() {
            view.filter_details(
                card.ui,
                app.data.records.scope_counts(),
                app.data.filter_panel().expanded,
            );
            if app.data.filter_panel().expanded {
                station_filter(card, app.data, out);
            }
        }
        let ui = &mut *card.ui;
        if group.header_count() > 0 {
            table(ui, app, group, t, out);
        } else if app.data.records.view_mode == RecordViewMode::CardGrid
            && group
                .controls
                .first()
                .is_some_and(|c| c.row(app.data).is_some())
        {
            grid(ui, app, group, t, out);
        } else {
            controls(ui, app, group, t, out);
        }
    });
}

/// <summary>按需元件庫的搜尋框直接借用目前的明暗主題，寬窄窗共用換行與按鈕。</summary>
fn station_filter(card: &mut View<'_>, data: &Workbench, out: &mut Events) {
    let station = data.record_station();
    let state = station.field();
    let appearance = data.theme().appearance;
    let (response, input, composing) = card.combobox_editor_contrast(
        "站點快選",
        "搜尋站名或地區",
        station,
        appearance.high_contrast || appearance.forced_colors,
    );
    let ui = &mut *card.ui;
    let t = card.t;
    out.station_focus = response.has_focus() || response.lost_focus();
    out.station_composing = composing;
    out.station = input.map(RecordStationEvent::Edit);
    let apply = data.station_apply();
    let editing = state.spec("", "").unresolved;
    ui.horizontal_wrapped(|ui| {
        let apply_button = egui::Button::new("套用站點").min_size(vec2(94., 32.));
        if ui
            .add_enabled(!composing && apply.is_some(), apply_button)
            .clicked()
        {
            out.station = apply;
        }
        if ui
            .add_enabled(
                !composing && (editing || station.summary().is_some()),
                egui::Button::new("清空草稿").min_size(vec2(94., 32.)),
            )
            .clicked()
        {
            out.station = Some(RecordStationEvent::Clear(state.stamp()));
        }
        let hint = if editing {
            "請選擇站點或取消搜尋"
        } else {
            "套用後取代地區條件"
        };
        ui.colored_label(if editing { t.marked } else { t.dim }, hint);
    });
    ui.add_space(4.);
}

/// <summary>表格使用獨立的標題與列識別，保留原生水平捲動、排序和輔助技術語義。</summary>
fn table(ui: &mut egui::Ui, app: &mut Page<'_>, group: &Group, t: Colors, out: &mut Events) {
    let view = app.view;
    let spec = app.data.grid_spec();
    let (headers, rows) = group.controls.split_at(group.header_count());
    let columns = headers
        .iter()
        .map(|header| bricks_egui::TableColumn {
            mount: header.key,
            width: header.header_width(),
            sort: match header.primary_sort(app.data) {
                Some("ascending") => Some(egui::accesskit::SortDirection::Ascending),
                Some("descending") => Some(egui::accesskit::SortDirection::Descending),
                _ => None,
            },
        })
        .collect::<Vec<_>>();
    let keys = rows.iter().map(|row| row.key).collect::<Vec<_>>();
    let result = view.data_table(ui, spec, &columns, &keys, |ui, index, column| {
        if let Some(i) = index {
            let row = &rows[i];
            if column > 0 {
                ui.label(row.cells[column - 1]);
            } else if let Some(spec) = row.choice(app.data) {
                if let Some(r) = row.row(app.data) {
                    display_row(ui, app, spec, r, t, out);
                } else {
                    view.choice(ui, spec);
                }
            }
        } else {
            let header = &headers[column];
            if view.button(ui, header.spec()).clicked()
                && let Action::SortColumn(col, _) = header.action
            {
                out.command = Some(Action::SortColumn(col, ui.input(|i| i.modifiers.shift)));
            }
        }
    });
    if let Err(error) = result {
        ui.label(error.code);
    }
}

/// <summary>卡片依可用欄寬重排，與表格、列表共用同一組資料列操作。</summary>
fn grid(ui: &mut egui::Ui, app: &mut Page<'_>, group: &Group, t: Colors, out: &mut Events) {
    // 先分配整列的卡寬，再讓核取方塊及明細在各自的卡內換行。
    // 若把每張卡當成行內元件，剩餘幾個字寬也會被當作下一張卡的可用空間。
    let gap = ui.spacing().item_spacing.x;
    let columns = (((ui.available_width() + gap) / (268. + gap)).floor() as usize)
        .clamp(1, group.controls.len());
    for items in group.controls.chunks(columns) {
        ui.columns(columns, |slots| {
            for (slot, control) in slots.iter_mut().zip(items) {
                if let (Some(spec), Some(row)) = (control.choice(app.data), control.row(app.data)) {
                    egui::Frame::new()
                        .fill(t.faint)
                        .stroke(egui::Stroke::new(1_f32, t.line))
                        .inner_margin(7)
                        .corner_radius(t.cards.control_radius(12))
                        .show(slot, |ui| {
                            ui.set_min_width(ui.available_width());
                            display_row(ui, app, spec, row, t, out);
                        });
                }
            }
        });
    }
}

/// <summary>保留單選方向鍵、展開按鈕復焦、跨列選取及匯出提示的交接規則。</summary>
fn controls(ui: &mut egui::Ui, app: &mut Page<'_>, group: &Group, t: Colors, out: &mut Events) {
    let view = app.view;
    let segments = group.segmented();
    let list = app.data.records.view_mode == RecordViewMode::List
        && group
            .controls
            .iter()
            .any(|c| matches!(c.action, Action::Toggle(..)));
    // 以單列的固有高度作為起始高度，避免第一列誤用剩餘的整個視窗高度。
    let mut panel_focus = None;
    let draw_controls = |ui: &mut egui::Ui| {
        if segments {
            ui.spacing_mut().item_spacing.x = 2.;
        }
        for control in &group.controls {
            if let Some(spec) = control.choice(app.data) {
                if let Some(r) = control.row(app.data) {
                    display_row(ui, app, spec, r, t, out);
                    continue;
                }
                let response = if let Some(chip) = control.chip(app.data) {
                    view.filter_chip(ui, chip, control.enabled)
                } else if segments {
                    view.segment(ui, spec)
                } else {
                    view.choice(ui, spec)
                };
                if *app.return_focus == Some(view.choice_id(control.key)) {
                    response.request_focus();
                    *app.return_focus = None;
                }
                if response.clicked() {
                    out.choice = control.intent(app.data);
                    if out.choice.is_some()
                        && matches!(spec.kind, bricks_components::ChoiceKind::Radio { .. })
                    {
                        out.focus = Some(view.choice_id(control.key));
                    }
                }
                if response.has_focus()
                    && matches!(spec.kind, bricks_components::ChoiceKind::Radio { .. })
                {
                    let forward = ui
                        .input(|i| i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowDown));
                    let backward =
                        ui.input(|i| i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowUp));
                    if (forward || backward)
                        && let Some((key, action)) = app.data.radio_step(control.key, forward)
                    {
                        out.command = Some(action);
                        out.focus = Some(view.choice_id(key));
                    }
                }
                continue;
            }
            let response = if matches!(control.action, Action::Panel(_)) {
                let response = view.accordion_button(ui, control.spec(), app.data.filter_panel());
                panel_focus = Some(response.id);
                if *app.return_focus == Some(response.id) {
                    response.request_focus();
                    *app.return_focus = None;
                }
                response
            } else {
                view.button(ui, control.spec())
            };
            if matches!(control.action, Action::Discard | Action::Export) && response.enabled() {
                out.trigger = Some((control.key, response.clone()));
            }
            let mut action = control.action;
            if let Action::Toggle(key, _) = action {
                action = Action::Toggle(key, ui.input(|i| i.modifiers.shift));
            }
            if response.clicked() {
                out.command = Some(action);
                *app.return_focus =
                    if matches!(action, Action::RemoveFilter(..) | Action::ClearFilters) {
                        panel_focus
                    } else {
                        None
                    };
            }
        }
    };
    if list {
        ui.vertical(draw_controls);
    } else {
        ui.horizontal_wrapped(draw_controls);
    }
}

/// <summary>在紀錄頁使用通用列表元件。表格已提供其他欄位，因此第一欄只需保留編號。</summary>
fn display_row(
    ui: &mut egui::Ui,
    app: &mut Page<'_>,
    spec: bricks_components::ChoiceSpec<'_>,
    row: bricks_workbench::RowIntent,
    t: Colors,
    out: &mut Events,
) {
    let caption;
    let item = if app.data.records.view_mode != RecordViewMode::Table
        && let Some(info) = app.data.records.page_info(row.key)
    {
        caption = format!("{} · {}", info.code, info.row.owner);
        ListRow::new(info.row.title, spec.checked())
            .caption(&caption)
            .status(info.status.label())
    } else {
        ListRow::new(spec.label, spec.checked())
    };
    // 全部呈現模式都使用同一導覽位置。遮罩與權限仍可額外限制操作。
    let item = if let Some(state) = app.data.records.store.row_semantics(row.key) {
        item.semantics(state)
            .selectable(!spec.disabled && !state.disabled)
    } else {
        item.selectable(!spec.disabled)
    };
    app.rows.entry(ui, app.view, item, row, t, &mut out.row);
}
