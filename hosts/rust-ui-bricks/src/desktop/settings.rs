//! 與展廳共用設計及原生輸入。獨立視窗和內嵌頁只在是否提供返回動作上有差別。
use super::*;
use crate::{
    Icon, OptionTile, Theme, View,
    skin::{Palette as Colors, sized},
};
use bricks_components::apps::WorkspaceSettings;
use bricks_tokens::{BricksError, ThemeMode};
use bricks_workbench::{ChoiceIntent, Group, SettingsPage};
use egui::{Response, RichText, vec2};

/// <summary>保留設定草稿、組字及命令狀態的原生頁面。離開後可保留物件供下次返回。</summary>
pub struct SettingsCenter(pub(super) App);
impl SettingsCenter {
    /// <summary>組字或確認浮層進行中時，外層導覽必須保留此頁的焦點及輸入所有權。</summary>
    pub fn can_leave(&self) -> bool {
        !self.0.data.overlay_open() && !self.0.data.settings.form.is_composing()
    }

    /// <summary>使用此設定中心的資料目錄，先載入具名工作台。未儲存的設定草稿不會隨版面寫入。</summary>
    pub fn board_store<K: Copy + Eq + ToString, const Z: usize, const N: usize>(
        &self,
        id: &str,
        board: &mut crate::Board<K, Z, N>,
    ) -> Result<crate::BoardStore<K, Z, N>, BricksError> {
        crate::BoardStore::at(&self.0.data.directory, id, board)
    }
}

impl SettingsCenter {
    /// <summary>沿用原有工作區的設定位置。讀取錯誤會回傳給應用，絕不以空白值覆蓋。</summary>
    pub fn open() -> Result<Self, BricksError> {
        Self::from_model(Workbench::open(Screen::Settings)?)
    }
    /// <summary>由應用指定設定目錄，方便每個專案獨立保存及隔離自動測試。</summary>
    pub fn at(directory: impl Into<std::path::PathBuf>) -> Result<Self, BricksError> {
        Self::from_model(Workbench::at(Screen::Settings, directory.into())?)
    }
    /// <summary>沿用正式畫面的輸入緩衝區，不執行任何驗證劇本。</summary>
    fn from_model(mut data: Workbench) -> Result<Self, BricksError> {
        // 新工作區和展廳共用相同起始值。只初始化記憶體，保留已儲存的材質與品牌。
        if !data.has_saved_settings() {
            data.settings.baseline.brand = bricks_tokens::BrandPreset::Frost;
            data.settings.baseline.radius = bricks_tokens::RadiusScale::Soft;
            data.settings.baseline.surface = bricks_tokens::SurfaceStyle::Bento;
            data.settings.discard_changes()?;
        }
        let mut app = App::new(data, false)?;
        app.embedded = true;
        Ok(Self(app))
    }
    /// <summary>用作當前視窗的主頁。按下返回時為真，呼叫端可切換回原本的內容。</summary>
    pub fn show(&mut self, ctx: &Context) -> bool {
        self.0.show_embedded(ctx)
    }
    /// <summary>只取最後一次成功儲存的版本。尚未確認的編輯不影響其他頁面。</summary>
    pub fn saved(&self) -> &WorkspaceSettings {
        &self.0.data.settings.baseline
    }
    /// <summary>讀取目前草稿供應用即時預覽。</summary>
    pub fn draft(&self) -> &WorkspaceSettings {
        &self.0.data.settings.draft
    }
    /// <summary>只有實際讀取或成功儲存過檔案才使用工作區外觀。首次啟動仍可展示預設主題。</summary>
    pub fn has_saved_settings(&self) -> bool {
        self.0.data.has_saved_settings()
    }
    /// <summary>設定頁的導覽與內容同步預覽。返回後才採用成功寫入的版本。</summary>
    pub fn preview_palette(&self) -> Colors {
        colors(self.draft())
    }
    /// <summary>將已保存的明暗模式、品牌色、材質與版面帶回一般元件。</summary>
    pub fn palette(&self) -> Colors {
        colors(self.saved())
    }
}

/// <summary>草稿和已儲存的版本沿用相同的參數投影。切換到其他材質時先保留玻璃值。</summary>
fn colors(d: &WorkspaceSettings) -> Colors {
    let mut t = Colors::brand(d.brand, d.mode).with_surface(d.surface, d.radius, d.density);
    t.glass = d.glass;
    t
}

#[derive(Default)]
pub(super) struct Lookup {
    pub query: String,
    scope: usize,
}

pub(super) struct Page<'a> {
    pub lookup: &'a mut Lookup,
    pub lookup_id: Id,
    pub data: &'a Workbench,
    pub view: &'a BricksUi<'a>,
    pub embedded: bool,
    pub composition: &'a mut bricks_egui::Composition,
    pub name: &'a mut String,
    pub station: &'a mut String,
    pub main_id: Id,
    pub station_id: Id,
    pub return_focus: &'a mut Option<Id>,
}
#[derive(Default)]
pub(super) struct Events {
    pub glass: Option<crate::GlassStyle>,
    pub command: Option<Action>,
    pub commands: bool,
    pub back: bool,
    pub choice: Option<ChoiceIntent>,
    pub focus: Option<Id>,
    pub trigger: Option<(MountId, Response)>,
    pub field: Option<Response>,
    pub lookup: Option<Response>,
    pub station: Option<Response>,
}

/// <summary>固定操作列不隨內容捲出視窗。窄窗把操作移到第二行。</summary>
fn header(ui: &mut View<'_>, page: &Page<'_>, content: &SettingsPage, out: &mut Events) {
    let actions = &content.actions;
    let t = ui.t;
    let width = ui.ui.available_width();
    let stacked = width < 565.;
    let title = |ui: &mut View<'_>, w: f32, out: &mut Events| {
        out.back = ui.page_title(w, "設定中心", &actions.title, content.dirty, page.embedded);
    };
    if stacked {
        title(ui, width, out);
    }
    let mut bar = |native: &mut egui::Ui| {
        let mut line = View {
            ui: native,
            theme: ui.theme,
            t,
        };
        line.ui.spacing_mut().item_spacing.x = 8.;
        let narrow = width < 380.;
        let command_w = if narrow { 84. } else { 124. };
        let action_w = if narrow { 88. } else { 94. };
        if !stacked {
            title(&mut line, width - command_w - 2. * action_w - 25., out);
        }
        let label = if narrow {
            "快速命令"
        } else {
            &Palette::launcher()
        };
        if line.toolbar_button(label, command_w, false, true).clicked() {
            out.commands = true;
        }
        for c in &actions.controls {
            let r = line.toolbar_button(&c.label, action_w, c.action == Action::Save, c.enabled);
            if r.clicked() {
                out.command = Some(c.action);
            }
            if c.action == Action::Discard && c.enabled {
                out.trigger = Some((c.key, r));
            }
        }
    };
    ui.ui.horizontal(&mut bar);
}

/// <summary>欄位使用正式掛載識別，標題與錯誤狀態提供給原生輔助節點。</summary>
pub(super) fn field(
    ui: &mut View<'_>,
    id: Id,
    title: &str,
    hint: &str,
    value: &mut String,
    error: bool,
) -> Response {
    ui.labeled_input(id, title, hint, value, error)
}

/// <summary>保留工作台的單選群組與開關語義。方向鍵切換後把焦點交還新選項。</summary>
fn choices(
    ui: &mut View<'_>,
    page: &mut Page<'_>,
    items: &[bricks_workbench::Control],
    out: &mut Events,
) {
    let font = sized(ui.ui, 13., true);
    ui.ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        ui.style_mut()
            .text_styles
            .insert(egui::TextStyle::Button, font);
        for c in items {
            let Some(spec) = c.choice(page.data) else {
                continue;
            };
            let radio = matches!(spec.kind, bricks_components::ChoiceKind::Radio { .. });
            let r = if radio {
                page.view.segment(ui, spec)
            } else {
                page.view.choice(ui, spec)
            };
            let id = page.view.choice_id(c.key);
            if *page.return_focus == Some(id) {
                r.request_focus();
                *page.return_focus = None;
            }
            if r.clicked() {
                out.choice = c.intent(page.data);
                if radio && out.choice.is_some() {
                    out.focus = Some(id);
                }
            }
            if radio && r.has_focus() {
                let (forward, backward) = ui.input(|i| {
                    (
                        i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowDown),
                        i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowUp),
                    )
                });
                if (forward || backward)
                    && let Some((key, action)) = page.data.radio_step(c.key, forward)
                {
                    out.command = Some(action);
                    out.focus = Some(page.view.choice_id(key));
                }
            }
        }
    });
}

/// <summary>將工作台的穩定命令投影到通用選項。搜尋後仍依站點鍵判斷選中狀態。</summary>
fn tiles(ui: &mut View<'_>, page: &Page<'_>, group: &Group, cols: usize, out: &mut Events) {
    let d = &page.data.settings.draft;
    let controls = &group.controls;
    let items: Vec<_> = controls
        .iter()
        .map(|c| {
            let option = OptionTile::new(c.key, &c.label, c.selected_in(d)).disabled(!c.enabled);
            if let Some(swatch) = c.swatch(d.mode) {
                option.group(&group.title).swatch(color(swatch))
            } else if matches!(c.action, Action::Surface(_)) {
                option.group(&group.title)
            } else {
                option
            }
        })
        .collect();
    if let Some(i) = ui.option_grid("items", &items, cols) {
        out.command = controls[i].activation(page.data);
    }
}

/// <summary>在小樣中用已發布的材質、間距與圓角繪製預覽。選項狀態仍完全由草稿決定。</summary>
fn sample(ui: &mut View<'_>, page: &Page<'_>, content: &SettingsPage) {
    let draft = &page.data.settings.draft;
    let name = &content.preview;
    let s = page.view.tokens.surface;
    let t =
        ui.t.with_surface(s.surface_style, draft.radius, draft.density);
    let font = sized(ui.ui, 13., true);
    // 使用正式卡片元件，讓草稿依照同一個材質輪廓、陰影及密度繪製。
    ui.styled(t, |ui| {
        let contents = |sample: &mut View<'_>| {
            let ui = sample.native();
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("預覽").font(font.clone()).color(t.dim));
                ui.label(RichText::new(name).font(font).color(t.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let w = ui.available_width().min(78.);
                    if w >= 56. {
                        let (rect, _) = ui.allocate_exact_size(vec2(w, 22.), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(rect, t.cards.control_radius(11), t.blue);
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "Aa 文字",
                            sized(ui, 12., true),
                            t.on,
                        );
                    }
                });
            });
        };
        if t.cards.material == bricks_tokens::SurfaceStyle::Glass {
            ui.glass_panel("surface-preview", draft.glass, None, contents);
        } else {
            ui.card("surface-preview", contents);
        }
    });
}

/// <summary>依實際選項、欄位名稱和常用關鍵字篩出可編輯分區。站名搜尋不受下方站點編輯器的暫時結果限制。</summary>
fn find_sections(
    body: &mut View<'_>,
    page: &mut Page<'_>,
    content: &SettingsPage,
    out: &mut Events,
) -> [bool; 5] {
    use bricks_components::{SearchAction, SearchCounts, apps::STATIONS};
    let id = page.lookup_id;
    let lookup = &mut page.lookup;
    let ctx = body.ui.ctx().clone();
    if !page.data.overlay_open()
        && !page.data.settings.form.is_composing()
        && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F))
    {
        ctx.memory_mut(|m| m.request_focus(id));
    }
    let scopes = ["全部", "工作區", "外觀", "版面"];
    let mut visible = [false; 5];
    let bar = body;
    let width = bar.ui.available_width();
    let wide = width >= 565.;
    let field_width = if wide { width - 310. } else { width };
    bar.ui.horizontal_wrapped(|row| {
        row.spacing_mut().item_spacing = vec2(8., 6.);
        let reserve = if lookup.query.is_empty() { 0. } else { 90. };
        row.allocate_ui_with_layout(
            vec2(field_width - reserve, 40.),
            egui::Layout::top_down(egui::Align::Min),
            |slot| {
                let mut editor = View::using(slot, bar.theme, bar.t);
                let input = page.composition.edit(&ctx, id, &mut lookup.query, |text| {
                    editor.input_response(id, "搜尋設定、選項或關鍵字", text, false)
                });
                ctx.accesskit_node_builder(id, |node| node.set_label("搜尋設定"));
                if input.gained_focus() {
                    input.scroll_to_me(Some(egui::Align::Min));
                }
                out.lookup = Some(input);
            },
        );
        if reserve > 0.
            && View::using(row, bar.theme, bar.t)
                .toolbar_button("清空欄位", 82., false, true)
                .clicked()
        {
            page.composition.cancel();
            lookup.query.clear();
            ctx.memory_mut(|m| m.request_focus(id));
        }
        row.allocate_ui_with_layout(
            vec2(if wide { 290. } else { width }, 40.),
            egui::Layout::top_down(egui::Align::Min),
            |slot| {
                View::using(slot, bar.theme, bar.t).segments(&scopes, &mut lookup.scope);
            },
        );
    });
    let mut counts = SearchCounts::<1>::default();
    let includes = |group: &Group, word: &str| {
        group.title.contains(word) || group.controls.iter().any(|c| c.label.contains(word))
    };
    for (index, scope) in [1, 3, 2, 2, 2].into_iter().enumerate() {
        let found = lookup.query.split_whitespace().all(|term| match index {
            0 => {
                "工作區 名稱 取件站 地區".contains(term)
                    || STATIONS
                        .iter()
                        .any(|s| s.label.contains(term) || s.secondary.contains(term))
            }
            1 => {
                "版面細節 圓角 間距 密度".contains(term)
                    || includes(&content.radius, term)
                    || includes(&content.spacing, term)
            }
            2 => {
                "外觀 品牌 主題 明暗 深色 淺色".contains(term)
                    || includes(&content.brands, term)
                    || content.mode.label.contains(term)
            }
            3 => "外觀 卡片 材質 預覽 液態玻璃 霧面 清透 不透明度 減少透明度 背景模糊 邊緣折射 品牌染色 高光強度".contains(term) || includes(&content.materials, term),
            _ => "外觀 程式與元件配色 色票 色碼 複製".contains(term),
        });
        visible[index] = counts.record(found, [lookup.scope == 0 || lookup.scope == scope]);
    }
    if counts.visible() == 0 {
        if let Some(action) = bar.card("settings-empty", |ui| {
            ui.recovery_labels(id, "沒有相符設定", &counts, "區", |_| {
                "搜尋全部設定".into()
            })
        }) {
            if action != SearchAction::ClearQuery {
                lookup.scope = 0;
            }
            if matches!(action, SearchAction::ClearQuery | SearchAction::Reset) {
                page.composition.cancel();
                lookup.query.clear();
            }
        }
    } else if counts.visible() < visible.len() {
        let mut message = format!("找到 {} 個設定區塊", counts.visible());
        let word = lookup.query.trim();
        if !word.is_empty() {
            for (i, group) in [
                (0, &content.stations),
                (2, &content.brands),
                (3, &content.materials),
            ] {
                if visible[i] {
                    for option in &group.controls {
                        if option.label.contains(word) {
                            message.push_str("  ·  ");
                            message.push_str(&option.label);
                        }
                    }
                }
            }
        }
        bar.note(&message);
    }
    visible
}

/// <summary>工作區、外觀、材質和幾何選項共用展廳的自動分欄與卡片。每幀只送出一次操作。</summary>
pub(super) fn draw(
    ctx: &Context,
    grid: &mut bricks_behavior::ResponsiveGrid,
    mut page: Page<'_>,
) -> Events {
    let mut out = Events::default();
    let (required, warning, error) = page.data.name_feedback();
    let content = page.data.settings_page();
    let stations = &content.stations;
    let brand = &content.brands;
    let material = &content.materials;
    let dark = page.data.settings.draft.mode == ThemeMode::Dark;
    let mut theme = if dark { Theme::Midnight } else { Theme::Frost };
    let t = colors(&page.data.settings.draft);
    let inset = if ctx.content_rect().width() < 500. {
        12
    } else {
        20
    };
    let locked = page.data.overlay_open();
    egui::TopBottomPanel::top("settings-actions")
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
            let mut row = View::using(ui, &mut theme, t);
            row.ui.spacing_mut().item_spacing.y = 6.;
            header(&mut row, &page, &content, &mut out);
        });
    t.central_panel(ctx, inset, |ui| {
        if locked {
            ui.disable();
        }
        let parent_width = ui.available_width();
        egui::ScrollArea::vertical()
            .id_salt("settings-content")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut body = View::using(ui, &mut theme, t);
                if !page.data.notice.is_empty() && page.data.notice != error {
                    let ink = if page.data.error { t.danger } else { t.ok };
                    body.typography(&page.data.notice, 13., true, ink);
                }
                let visible = find_sections(&mut body, &mut page, &content, &mut out);
                if !visible[0] && !error.is_empty() {
                    // 篩選可能隱藏無效的欄位，仍應解釋為何不能儲存，並提供返回入口。
                    body.typography(error, 13., true, t.danger);
                    if body
                        .toolbar_button("返回工作區修正", 138., false, true)
                        .clicked()
                    {
                        *page.lookup = Lookup::default();
                        ctx.memory_mut(|m| m.request_focus(page.main_id));
                        ctx.request_repaint();
                    }
                }
                // 並排時配色跟在材質後方，收成一欄時讓材質維持在捲動底部。
                let mut sections = |index: usize, columns: usize, col: &mut View<'_>| {
                    let palette_column = usize::from(columns > 1);
                    if index == 0 {
                        if visible[0] {
                            col.card("workspace", |ui| {
                                ui.section(Icon::Office, SettingsPage::WORKSPACE);
                                ui.ui.spacing_mut().item_spacing.y = 8.;
                                out.field = Some(page.composition.edit(
                                    ctx,
                                    page.main_id,
                                    page.name,
                                    |v| {
                                        ui.validated_input(
                                            page.main_id,
                                            page.data.field_label(),
                                            "輸入工作區名稱",
                                            v,
                                            crate::FieldFeedback {
                                                required,
                                                warning,
                                                error,
                                                announce: page.data.error && !error.is_empty(),
                                                ..Default::default()
                                            },
                                        )
                                    },
                                ));
                                out.station = Some(page.composition.edit(
                                    ctx,
                                    page.station_id,
                                    page.station,
                                    |v| {
                                        field(
                                            ui,
                                            page.station_id,
                                            SettingsPage::SEARCH,
                                            SettingsPage::HINT,
                                            v,
                                            false,
                                        )
                                    },
                                ));
                                ui.typography(&stations.title, 13., true, t.dim);
                                tiles(ui, &page, stations, 1, &mut out);
                            });
                        }
                        if visible[1] {
                            col.card("geometry", |ui| {
                                ui.section(Icon::Settings, SettingsPage::GEOMETRY);
                                ui.ui.spacing_mut().item_spacing.y = 6.;
                                for group in [&content.radius, &content.spacing] {
                                    ui.note(&group.title);
                                    choices(ui, &mut page, &group.controls, &mut out);
                                }
                            });
                        }
                    } else {
                        if visible[2] {
                            col.card("brand", |ui| {
                                let w = (ui.ui.available_width() - 120.).max(105.);
                                ui.ui.horizontal_wrapped(|row| {
                                    let mut fitting = View {
                                        ui: row,
                                        theme: ui.theme,
                                        t,
                                    };
                                    fitting.ui.allocate_ui_with_layout(
                                        vec2(w, 26.),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |slot| {
                                            View {
                                                ui: slot,
                                                theme: fitting.theme,
                                                t,
                                            }
                                            .section(Icon::Tiles, &brand.title);
                                        },
                                    );
                                    choices(
                                        &mut fitting,
                                        &mut page,
                                        std::slice::from_ref(&content.mode),
                                        &mut out,
                                    );
                                });
                                tiles(ui, &page, brand, 4, &mut out);
                            });
                        }
                        if visible[3] {
                            col.card("surface", |ui| {
                                ui.section(Icon::Layout, &material.title);
                                tiles(ui, &page, material, 4, &mut out);
                                sample(ui, &page, &content);
                                if t.cards.material == bricks_tokens::SurfaceStyle::Glass {
                                    let mut glass = t.glass;
                                    if ui.glass_editor(&mut glass) {
                                        out.glass = Some(glass);
                                    }
                                }
                            });
                        }
                    }
                    if index == palette_column && visible[4] {
                        col.card("palette", |ui| {
                            ui.ui.spacing_mut().item_spacing.y = 8.;
                            ui.toolbar(|bar| {
                                bar.typography("程式與元件配色", 16., true, t.text);
                                bar.copy_button(
                                    "複製配色程式碼",
                                    &format!("let palette = {};", t.preset_code()),
                                );
                            });
                            ui.note("點色票複製色碼。儲存設定後，所有頁面會套用這組配色。");
                            ui.palette_strip();
                        });
                    }
                };
                if visible.iter().all(|v| *v) {
                    body.weighted_grid_in(
                        "preferences",
                        &SettingsPage::WEIGHTS,
                        280,
                        parent_width,
                        grid,
                        sections,
                    );
                } else {
                    // 只有一類命中時不保留空白欄。仍使用相同控制項和草稿。
                    sections(0, 2, &mut body);
                    sections(1, 2, &mut body);
                }
            });
    });
    out
}
