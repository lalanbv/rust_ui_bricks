//! 共用原生圖鑑。清單直接來自公開登錄表，只有已掛載範例的項目能操作和複製。
//! 啟用 catalog 功能後可在應用內掛載。建立專案及檢查工具只編入命令列範例。
#[path = "../examples/catalog_ui/samples/mod.rs"]
mod samples;
pub(crate) use rust_ui_bricks::{
    components::{COMPONENT_REGISTRY, ComponentCategory, ComponentDescriptor, ComponentKind},
    egui,
    prelude::*,
};
pub(crate) use samples::{Draw, EXAMPLES, Sample};

/// <summary>顯示用分類直接依登錄列舉配對。新增分類時必須補上標題。</summary>
fn category(category: ComponentCategory) -> &'static str {
    use ComponentCategory::*;
    match category {
        Actions => "操作",
        Forms => "表單",
        Navigation => "導覽",
        DataDisplay => "資料",
        Overlays => "浮層",
        Feedback => "回饋",
        DirectManipulation => "互動",
        DateTime => "日期",
        LayoutTheme => "版面",
        StylizedGame => "遊戲",
    }
}
/// <summary>對應已實作的示範。登錄項目和範例可以多對一。</summary>
pub(crate) fn sample(kind: ComponentKind) -> Option<&'static Sample> {
    EXAMPLES.iter().find(|item| item.kinds.contains(&kind))
}
/// <summary>以完整元件鍵取得可直接用作 src/main.rs 的原文，未知鍵不會自動選取第一項。</summary>
pub fn program(id: &str) -> Option<String> {
    let d = COMPONENT_REGISTRY.iter().find(|d| d.id == id)?;
    sample(d.kind).map(Sample::program)
}

/// <summary>建立一份帶獨立狀態的原生示範，呼叫端應在繪製回合之間保留回傳的閉包。</summary>
pub fn preview(id: &str) -> Option<impl FnMut(&mut View<'_>)> {
    let d = COMPONENT_REGISTRY.iter().find(|d| d.id == id)?;
    sample(d.kind).map(|item| (item.build)())
}

/// <summary>用同一份編譯結果輸出完整原文。建立新的目錄，不覆蓋任何既有程式。</summary>
pub fn export(dir: &std::path::Path) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir(dir)?;
    for item in EXAMPLES {
        let mut file = std::fs::File::create_new(dir.join(format!("{}.rs", item.name)))?;
        file.write_all(item.program().as_bytes())?;
    }
    Ok(())
}

/// <summary>只顯示交付時附帶的實測紀錄，逐一核對宿主與狀態，不能用框架能力推算代替。</summary>
pub(crate) fn evidence(id: &str) -> Option<(&'static str, &'static str)> {
    const DATA: &str = include_str!("../../evidence/bricks-pairs.tsv");
    let mut rows = DATA
        .lines()
        .skip(1)
        .filter(|line| line.split_once('\t').is_some_and(|(name, _)| name == id));
    let mut scenario = None;
    for host in ["Egui", "Gtk4", "Iced", "Gpui", "Tauri"] {
        let cells: Vec<_> = rows.next()?.split('\t').collect();
        if cells.len() != 9
            || cells[1] != host
            || cells[2].parse::<usize>().ok()? == 0
            || cells[3] == cells[4]
            || cells[5] == cells[6]
        {
            return None;
        }
        let check = (cells[7], cells[8]);
        if scenario.is_some_and(|s| s != check) {
            return None;
        }
        scenario = Some(check);
    }
    if rows.next().is_some() {
        return None;
    }
    scenario
}

/// <summary>由外層應用處理切頁，圖鑑不直接控制應用導覽。</summary>
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Back,
    Jump(usize),
}
pub struct Catalog {
    embedded: bool,
    gallery: bool,
    pub(crate) query: String,
    pub(crate) mode: usize,
    pub(crate) selected: ComponentKind,
    reveal: bool,
    pub(crate) preview: Option<(Draw, String)>,
    pub(crate) meta: bool,
    shortcuts: bool,
    notices: Notices,
}
impl Catalog {
    /// <summary>先顯示與展廳相同的雪山輪播。其他範例只在選取時建立。</summary>
    pub fn new(embedded: bool) -> Self {
        let mut result = Self {
            embedded,
            gallery: false,
            query: String::new(),
            mode: 0,
            selected: ComponentKind::Carousel,
            reveal: false,
            preview: None,
            meta: false,
            shortcuts: false,
            notices: Notices::default(),
        };
        result.start(ComponentKind::Carousel);
        result
    }
    /// <summary>專供完整展廳使用。一般內嵌圖鑑只顯示返回鍵，避免把旅程捷徑帶入其他業務。</summary>
    pub fn gallery() -> Self {
        Self {
            gallery: true,
            ..Self::new(true)
        }
    }

    /// <summary>回傳目前顯示的元件鍵。沒有相符結果時不回傳已隱藏的先前選取。</summary>
    pub fn current(&self) -> Option<&'static str> {
        self.matches()
            .into_iter()
            .find(|d| d.kind == self.selected)
            .map(|d| d.id)
    }

    /// <summary>從外部應用或命令列用完整登錄鍵定位。盡量保留分類與搜尋，只有目標被篩掉時才清空。</summary>
    pub fn focus(&mut self, id: &str) -> bool {
        let Some(item) = COMPONENT_REGISTRY.iter().find(|d| d.id == id) else {
            return false;
        };
        if !self.matches().iter().any(|d| d.id == id) {
            self.query.clear();
            self.mode = 0;
        }
        if self.selected != item.kind {
            self.start(item.kind);
        }
        self.reveal = true;
        true
    }
    /// <summary>切換範例時釋放上一個回呼。來源文字只在切換或重設時產生。</summary>
    fn start(&mut self, kind: ComponentKind) {
        self.selected = kind;
        self.preview = sample(kind).map(|item| ((item.build)(), item.program()));
        self.meta = false;
    }
    /// <summary>依中文、識別、分類、引擎和公開呼叫名稱搜尋。優先列出含範例的元件。</summary>
    pub(crate) fn matches(&self) -> Vec<ComponentDescriptor> {
        let q = self.query.trim().to_lowercase();
        let mut entries = Vec::new();
        for d in COMPONENT_REGISTRY {
            let example = sample(d.kind);
            let game = d.category == ComponentCategory::StylizedGame;
            if (self.mode == 1 && game) || (self.mode == 2 && !game) {
                continue;
            }
            if q.is_empty()
                || [
                    d.display_name,
                    d.id,
                    category(d.category),
                    d.engine.unwrap_or_default(),
                    example.map_or("", |v| v.api),
                ]
                .iter()
                .any(|s| s.to_lowercase().contains(&q))
            {
                entries.push(d);
            }
        }
        entries.sort_by_key(|d| {
            (
                d.id != q && !d.display_name.eq_ignore_ascii_case(&q),
                EXAMPLES
                    .iter()
                    .position(|e| e.kinds.contains(&d.kind))
                    .unwrap_or(usize::MAX),
            )
        });
        entries
    }
    /// <summary>寬窗左側與窄窗頂部使用同一搜尋、列表和空結果處理。</summary>
    fn index(&mut self, view: &mut View<'_>, narrow: bool) -> Option<ComponentDescriptor> {
        view.card("catalog-index", |ui| {
            let id = ui.native().make_persistent_id("catalog-search");
            let input = ui.input_response(id, "搜尋元件、分類或方法", &mut self.query, false);
            ui.native()
                .ctx()
                .accesskit_node_builder(input.id, |node| node.set_label("搜尋元件"));
            let changed = ui.segments(&["全部", "應用", "遊戲"], &mut self.mode);
            let matches = self.matches();
            let Some(first) = matches.first() else {
                if ui.empty_state("沒有相符元件", "換個關鍵字，或顯示全部分類。", "清除篩選")
                {
                    self.query.clear();
                    self.mode = 0;
                    input.request_focus();
                }
                return None;
            };
            if (changed || input.changed() || !matches.iter().any(|d| d.kind == self.selected))
                && first.kind != self.selected
            {
                self.start(first.kind);
            }
            let t = ui.palette();
            ui.native().spacing_mut().item_spacing.y = 6.;
            ui.note(&format!("{} 項結果", matches.len()));
            ui.scroll_area(
                (
                    "catalog-results",
                    self.mode,
                    egui::Id::new(self.query.trim()),
                ),
                if narrow { 120. } else { 498. },
                |rows| {
                    for d in &matches {
                        let active = d.kind == self.selected;
                        let text =
                            egui::RichText::new(d.display_name)
                                .size(13.5)
                                .color(if active {
                                    t.marked
                                } else if sample(d.kind).is_some() {
                                    t.text
                                } else {
                                    t.dim
                                });
                        let slot = rows.native();
                        let button = slot
                            .push_id(d.id, |ui| {
                                ui.spacing_mut().button_padding.x = 12.;
                                let fill = if active { t.chosen } else { t.faint };
                                ui.add(
                                    egui::Button::new(text)
                                        .wrap()
                                        .min_size(egui::vec2(ui.available_width(), 36.))
                                        .corner_radius(t.cards.control_radius(10))
                                        .fill(fill)
                                        .stroke(egui::Stroke::new(
                                            1_f32,
                                            if active { t.blue } else { t.line },
                                        )),
                                )
                            })
                            .inner;
                        if slot
                            .painter()
                            .layout_no_wrap(
                                d.display_name.into(),
                                egui::FontId::proportional(13.5),
                                t.text,
                            )
                            .size()
                            .x
                            + 75.
                            < button.rect.width()
                        {
                            slot.painter().text(
                                button.rect.right_center() - egui::vec2(12., 0.),
                                egui::Align2::RIGHT_CENTER,
                                category(d.category),
                                egui::FontId::proportional(11.5),
                                if active { t.marked } else { t.dim },
                            );
                        }
                        slot.ctx().accesskit_node_builder(button.id, |node| {
                            node.set_label(d.display_name);
                            node.set_selected(active);
                            node.set_description(d.id);
                        });
                        if button.hovered() || button.has_focus() {
                            slot.painter().rect_stroke(
                                button.rect,
                                t.cards.control_radius(10),
                                egui::Stroke::new(1.5_f32, t.blue),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if active && self.reveal {
                            // 外部指定元件應在首個可見畫面對齊，避免短暫停留在其他項目。
                            button.scroll_to_me_animation(
                                Some(egui::Align::Center),
                                egui::style::ScrollAnimation::none(),
                            );
                            self.reveal = false;
                        }
                        if button.clicked() && !active {
                            self.start(d.kind);
                        }
                    }
                },
            );
            matches.into_iter().find(|d| d.kind == self.selected)
        })
    }
    /// <summary>回報展廳原有的六個跳轉位置。獨立圖鑑不產生不存在的導覽目標。</summary>
    fn shortcuts(&mut self, ui: &mut View<'_>) -> Option<Action> {
        ui.accordion(
            "shortcuts",
            "展廳快速定位",
            &mut self.shortcuts,
            |menu| {
                let items = [
                    "標題與主題",
                    "驗證碼、航程與滑桿",
                    "輪播、行程與趨勢",
                    "區間日曆、票價與選座",
                    "篩選、排序與分頁",
                    "拖放、箭頭與通知",
                ]
                .map(|label| OptionTile::new(label, label, false));
                menu.option_grid("jump", &items, 2).map(Action::Jump)
            },
        )
        .flatten()
    }
    /// <summary>預覽使用與外部應用相同的公開介面。切換元件識別會隔離捲動與焦點。</summary>
    fn detail(&mut self, ui: &mut View<'_>, d: ComponentDescriptor) {
        let spec = sample(d.kind);
        ui.card(("preview", d.id), |card| {
            card.section(Icon::Tiles, d.display_name);
            if let Some(item) = spec {
                card.note(item.hint);
                if let Some((draw, _)) = self.preview.as_mut() {
                    draw(card);
                }
                card.toolbar(|bar| {
                    if bar.toolbar_button("重設範例", 86., false, true).clicked() {
                        self.start(d.kind);
                        bar.native().ctx().request_repaint();
                    }
                    bar.badge(item.api);
                });
            } else {
                card.badge("僅登錄規格");
                card.label("此項尚未提供可複製的圖鑑範例。");
            }
            let meta = |section: &mut View<'_>| {
                section.label(&format!("{}  /  {}", category(d.category), d.id));
                section.note(&format!(
                    "語義角色  {}     ·     引擎  {}",
                    d.aria_role,
                    d.engine.unwrap_or("無獨立引擎")
                ));
                if let Some((script, check)) = evidence(d.id) {
                    section.divider();
                    section.badge("明暗操作通過 · 5 個宿主");
                    section.note("macOS · egui、GTK4、iced、GPUI、Tauri");
                    section.note("共用畫布，檢查操作前後的文字、位置和畫面變化。");
                    section.note(&format!("操作　{}", script.replace('|', " → ")));
                    section.note(&format!("判定　{}", check.replace('&', "、")));
                }
            };
            if spec.is_some() {
                card.accordion("spec", "元件規格", &mut self.meta, meta);
            } else {
                meta(card);
            }
        });
        if let Some((_, program)) = &self.preview {
            ui.card(("code", d.id), |card| {
                if card.source_code(d.id, "src/main.rs", program, 252.) {
                    self.notices.push("已送出完整程式碼至剪貼簿");
                }
            });
        }
    }
    /// <summary>圖鑑可單獨開窗，也可在展廳裡返回。每幀最多繪製一個範例。</summary>
    pub fn draw(&mut self, ui: &mut View<'_>) -> Option<Action> {
        let mut action = None;
        let width = ui.native().available_width();
        let narrow = width.floor() < 650. + ui.native().spacing().item_spacing.x.ceil();
        let total = COMPONENT_REGISTRY.len();
        let linked = EXAMPLES.iter().map(|e| e.kinds.len()).sum::<usize>();
        let count = format!(
            "{total} 個元件   ·   {linked} 項可複製   ·   {} 份程式",
            EXAMPLES.len()
        );
        let inline = width >= 744.;
        ui.toolbar(|bar| {
            if bar.page_title(
                if inline { width - 340. } else { width },
                "元件圖鑑",
                if narrow { "" } else { &count },
                false,
                self.embedded,
            ) {
                action = Some(Action::Back);
            }
            if inline {
                bar.themes();
            }
        });
        if narrow {
            ui.note(&count);
        }
        let mut current = None;
        ui.weighted_grid("catalog", &[300, 660], 325, |i, col| {
            if i == 0 {
                current = self.index(col, narrow);
                if self.gallery
                    && let Some(jump) = self.shortcuts(col)
                {
                    action = Some(jump);
                }
                if !narrow && !inline {
                    col.themes();
                }
            } else if let Some(d) = current {
                self.detail(col, d);
            }
        });
        if narrow {
            ui.themes();
        }
        ui.notices(&mut self.notices);
        action
    }
}

#[path = "../examples/catalog_ui/booking.rs"]
pub mod booking;
#[path = "../examples/dates.rs"]
#[allow(dead_code)]
mod dates;
#[path = "../examples/preferences.rs"]
#[allow(dead_code)]
mod preferences;
#[path = "../examples/surfaces.rs"]
#[allow(dead_code)]
mod surfaces;

/// <summary>同一視窗中的四種完整組合。首次進入才建立，切換時保留每份表單和預約紀錄。</summary>
#[derive(Default)]
pub struct Templates {
    index: usize,
    pages: [Option<Draw>; 4],
}
impl Templates {
    pub const TITLES: [&'static str; 4] = ["空間預約", "旅程偏好", "選擇日期", "卡片材質"];
    /// <summary>依穩定的入口名稱指定頁面，未知入口保持原選擇。</summary>
    pub fn select(&mut self, name: &str) -> bool {
        if let Some(index) = ["dashboard", "preferences", "dates", "surfaces"]
            .iter()
            .position(|&id| id == name)
        {
            self.index = index;
            return true;
        }
        false
    }
    /// <summary>各頁擁有各自的編輯狀態與掛載識別，外觀由呼叫端統一提供。</summary>
    pub fn draw(&mut self, page: &mut View<'_>) {
        page.segments(&Self::TITLES, &mut self.index);
        let slot = &mut self.pages[self.index];
        if slot.is_none() {
            *slot = match self.index {
                0 => Some(Box::new(booking::workspace(true))),
                1 => preferences::preferences()
                    .ok()
                    .map(|draw| Box::new(draw) as Draw),
                2 => dates::dates().ok().map(|draw| Box::new(draw) as Draw),
                _ => Some(Box::new(surfaces::catalog())),
            };
        }
        if let Some(draw) = slot {
            // 各範本本身已有卡片和欄列，沿用頁面底色，避免整頁重複外框。
            draw(page);
        } else {
            page.note("範本無法載入，請檢查日期與選項。");
        }
    }
}
