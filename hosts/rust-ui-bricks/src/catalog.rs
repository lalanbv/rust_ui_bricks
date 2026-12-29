//! 共用原生圖鑑。清單直接來自公開登錄表，只有已掛載範例的項目能操作和複製。
//! 啟用 catalog 功能後可在應用內掛載。建立專案及檢查工具只編入命令列範例。
#[path = "../examples/catalog_ui/samples/mod.rs"]
mod samples;
pub(crate) use rust_ui_bricks::{
    components::{
        COMPONENT_REGISTRY, ComponentCategory, ComponentDescriptor, ComponentKind, ComponentTier,
    },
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
/// <summary>每個註冊鍵對應一份獨立程式，組合案例以另外的穩定名稱收錄。</summary>
pub(crate) fn sample(kind: ComponentKind) -> Option<&'static Sample> {
    EXAMPLES
        .iter()
        .find(|item| item.extra.is_none() && item.kinds == [kind])
}

const LEVELS: [&str; 5] = ["全部", "基礎件", "互動件", "組合件", "場景件"];

/// <summary>圖鑑項目可以是核心註冊元件、獨立小元件或多元件組合。只有註冊元件具有跨宿主規格。</summary>
#[derive(Clone, Copy)]
pub struct Entry {
    pub id: &'static str,
    pub display_name: &'static str,
    pub category: ComponentCategory,
    pub descriptor: Option<ComponentDescriptor>,
    pub tier: ComponentTier,
    pub(crate) example: &'static Sample,
}
impl Entry {
    /// <summary>回傳圖鑑顯示的元件層級。</summary>
    pub fn level(self) -> &'static str {
        match self.tier {
            ComponentTier::CorePrimitive => LEVELS[1],
            ComponentTier::StatefulEngine => LEVELS[2],
            ComponentTier::CompositePattern => LEVELS[3],
            ComponentTier::DomainShowcase => LEVELS[4],
        }
    }
    /// <summary>除登錄元件外，將縮圖、數值與固定區塊連到使用它們的上層範例。</summary>
    fn includes(self, part: &Entry) -> bool {
        if let Some(d) = part.descriptor {
            return self.descriptor.is_none() && self.example.kinds.contains(&d.kind);
        }
        matches!(
            (self.example.name, part.example.name),
            ("slides" | "labels", "cover")
                | ("blocks", "cover" | "metric" | "pinned")
                | ("card" | "stat_card", "metric")
        )
    }
    /// <summary>顯示組合由哪些元件構成。從單件也能返回相應的完整範例。</summary>
    pub fn related(self) -> impl Iterator<Item = &'static Entry> {
        entries()
            .iter()
            .filter(move |other| self.includes(other) || other.includes(&self))
    }
}
/// <summary>按登錄順序建立索引一次。組合的主要分類取自第一個構成元件，搜尋仍涵蓋其餘部分。</summary>
pub fn entries() -> &'static [Entry] {
    static INDEX: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| {
        let mut all = Vec::with_capacity(EXAMPLES.len());
        for d in COMPONENT_REGISTRY {
            if let Some(example) = sample(d.kind) {
                // 圖鑑按使用者拿取的單位分類，技術登錄仍保留引擎層級。
                use ComponentKind::*;
                let tier = match d.kind {
                    Button | Switch | Checkbox | Slider | TextField | Password | Textarea
                    | NumberStepper | Progress | Link | Badge | Tag | Kbd | Divider | Avatar
                    | Card | FilterChip => ComponentTier::CorePrimitive,
                    DataTable => ComponentTier::StatefulEngine,
                    _ => d.tier,
                };
                all.push(Entry {
                    id: d.id,
                    display_name: d.display_name,
                    category: d.category,
                    descriptor: Some(d),
                    tier,
                    example,
                });
            }
        }
        for example in EXAMPLES {
            let Some((id, display_name)) = example.extra else {
                continue;
            };
            let (category, tier) = if let Some(d) = COMPONENT_REGISTRY
                .iter()
                .find(|d| Some(&d.kind) == example.kinds.first())
            {
                (d.category, ComponentTier::CompositePattern)
            } else {
                use ComponentCategory::*;
                use ComponentTier::*;
                match id {
                    "bricks.account" => (Navigation, CorePrimitive),
                    "bricks.metric" | "bricks.cover" => (DataDisplay, CorePrimitive),
                    "bricks.vector_preview" => (DataDisplay, StatefulEngine),
                    "bricks.pinned" => (LayoutTheme, CompositePattern),
                    _ => (LayoutTheme, CorePrimitive),
                }
            };
            all.push(Entry {
                id,
                display_name,
                category,
                tier,
                descriptor: None,
                example,
            });
        }
        all.sort_by_key(|e| e.category as usize);
        all
    })
}
/// <summary>以完整元件鍵取得可直接用作 src/main.rs 的原文，未知鍵不會自動選取第一項。</summary>
pub fn program(id: &str) -> Option<String> {
    entries()
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.example.program())
}
/// <summary>用指定品牌與版面產生可貼到應用的完整範例。只包含選項，不讀寫設定檔。</summary>
pub fn program_styled(id: &str, palette: Palette) -> Option<String> {
    entries()
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.example.source(Some(palette)))
}
/// <summary>建立一份帶獨立狀態的原生示範，呼叫端應在繪製回合之間保留回傳的閉包。</summary>
pub fn preview(id: &str) -> Option<impl FnMut(&mut View<'_>)> {
    entries()
        .iter()
        .find(|e| e.id == id)
        .map(|e| (e.example.build)())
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
/// <summary>圖鑑登錄固定不變。僅建立一次小寫索引，關聯元件名稱也只展開一次，不儲存使用者查詢。</summary>
fn search_index() -> &'static [String] {
    static FIELDS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    FIELDS.get_or_init(|| {
        let mut fields = Vec::with_capacity(entries().len());
        for &d in entries() {
            let aliases = match d.id {
                "bricks.account" => "海岸設計室 帳戶 組織 工作區",
                "bricks.glass" => "liquid glass 玻璃效果 霧面 毛玻璃 模糊 透明度 高光 染色 折射",
                "bricks.vector_preview" => "向量圖 標誌動畫 圖片 SVG svg",
                "bricks.combobox" => "站點快選 北站 搜尋站名或地區 取件站",
                "bricks.data_table" => "紀錄 記錄 清單",
                "bricks.combo.labels" => "搜尋 放寬條件 查無結果 空狀態 航班",
                _ => "",
            };
            let mut field = [
                d.display_name,
                d.id,
                category(d.category),
                d.level(),
                d.example.api,
                aliases,
                d.descriptor.and_then(|v| v.engine).unwrap_or_default(),
            ]
            .join("\n");
            if d.descriptor.is_none() {
                for related in d.related() {
                    field.push('\n');
                    field.push_str(related.display_name);
                }
            }
            fields.push(field.to_lowercase());
        }
        fields
    })
}

/// <summary>只保留目前一組條件的結果。候選字、游標與動畫重繪不必反覆轉換全部範例的大小寫。</summary>
struct SearchResults {
    query: String,
    mode: usize,
    domain: Option<ComponentCategory>,
    items: std::sync::Arc<[Entry]>,
    counts: SearchCounts<2>,
}
pub struct Catalog {
    embedded: bool,
    gallery: bool,
    pub(crate) query: String,
    composition: rust_ui_bricks::controls::Composition,
    results: Option<SearchResults>,
    pub(crate) mode: usize,
    pub(crate) selected: &'static str,
    pub(crate) domain: Option<ComponentCategory>,
    reveal: bool,
    pub(crate) preview: Option<(Draw, String)>,
    pub(crate) meta: bool,
    shortcuts: bool,
    style: Option<Palette>,
    pub vector: VectorPreview,
    vector_reduced: bool,
    notices: Notices,
}
impl Catalog {
    /// <summary>從可直接複製的基礎按鈕開始。其他範例只在選取時建立。</summary>
    pub fn new(embedded: bool) -> Self {
        let mut result = Self {
            embedded,
            gallery: false,
            query: String::new(),
            composition: Default::default(),
            results: None,
            mode: 0,
            selected: "bricks.button",
            domain: None,
            style: None,
            vector: Default::default(),
            vector_reduced: false,
            reveal: false,
            preview: None,
            meta: false,
            shortcuts: false,
            notices: Notices::default(),
        };
        result.focus("bricks.button");
        result
    }
    /// <summary>專供完整展廳使用。一般內嵌圖鑑只顯示返回鍵，避免把旅程捷徑帶入其他業務。</summary>
    pub fn gallery() -> Self {
        Self {
            gallery: true,
            ..Self::new(false)
        }
    }

    /// <summary>回傳目前顯示的元件鍵。沒有相符結果時不回傳已隱藏的先前選取。</summary>
    pub fn current(&self) -> Option<&'static str> {
        self.contains(self.selected).then_some(self.selected)
    }
    /// <summary>外部定位可能發生在重繪前。三個條件完全一致才可借用上一次的清單。</summary>
    fn cached_results(&self) -> Option<&SearchResults> {
        self.results.as_ref().filter(|r| {
            r.mode == self.mode && r.domain == self.domain && r.query == self.query.trim()
        })
    }
    /// <summary>查詢及分類一旦改變，立即以當前條件判斷，避免外部跳轉沿用過期結果。</summary>
    fn contains(&self, id: &str) -> bool {
        if let Some(results) = self.cached_results() {
            return results.items.iter().any(|entry| entry.id == id);
        }
        self.matches().iter().any(|entry| entry.id == id)
    }
    /// <summary>列表和點擊共用本輪快照。列的回呼能安全改動圖鑑狀態，無需複製每一列。</summary>
    fn visible_results(&mut self) -> (std::sync::Arc<[Entry]>, SearchCounts<2>) {
        if let Some(results) = self.cached_results() {
            return (results.items.clone(), results.counts);
        }
        let (matches, counts) = self.search();
        let items: std::sync::Arc<[Entry]> = matches.into();
        self.results = Some(SearchResults {
            query: self.query.trim().to_owned(),
            mode: self.mode,
            domain: self.domain,
            items: items.clone(),
            counts,
        });
        (items, counts)
    }
    /// <summary>從外部應用或命令列用完整登錄鍵定位。盡量保留分類與搜尋，只有目標被篩掉時才清空。</summary>
    pub fn focus(&mut self, id: &str) -> bool {
        let Some(&item) = entries().iter().find(|d| d.id == id) else {
            return false;
        };
        if !self.contains(id) {
            self.reset_filters();
        }
        if self.selected != id || self.preview.is_none() {
            self.start(item);
        }
        self.reveal = true;
        true
    }
    /// <summary>重設搜尋與兩種分類，不改動範例資料。</summary>
    fn reset_filters(&mut self) {
        self.composition.cancel();
        self.results = None;
        self.query.clear();
        self.mode = 0;
        self.domain = None;
    }
    /// <summary>離開圖鑑時中止組字及釋放圖片。返回後保留正式查詢和分類。</summary>
    pub fn leave(&mut self) {
        self.composition.cancel();
        self.results = None;
        self.reset_vector();
    }
    /// <summary>離開或重設向量範例時同步釋放紋理和區域選項，保留整個視窗的暫停與定位。</summary>
    pub fn reset_vector(&mut self) {
        self.vector = Default::default();
        self.vector_reduced = false;
    }
    /// <summary>切換範例時釋放上一個回呼。來源文字只在切換、變更正式外觀或重設時產生。</summary>
    fn start(&mut self, item: Entry) {
        self.reset_vector();
        self.selected = item.id;
        self.preview = Some(((item.example.build)(), item.example.source(self.style)));
        self.meta = false;
    }
    /// <summary>依中文、識別、分類、引擎和公開呼叫名稱搜尋。精確的名稱與鍵優先。</summary>
    pub(crate) fn matches(&self) -> Vec<Entry> {
        self.search().0
    }
    /// <summary>每個關鍵字可命中不同欄位。顯示列與放寬條件後的筆數來自同一輪比對。</summary>
    fn search(&self) -> (Vec<Entry>, SearchCounts<2>) {
        let q = self.query.trim().to_lowercase();
        let mut counts = SearchCounts::default();
        let mut result = Vec::new();
        for (&d, field) in entries().iter().zip(search_index()) {
            let matches_query = q.split_whitespace().all(|word| field.contains(word));
            let filters = [
                self.mode == 0 || d.level() == LEVELS[self.mode],
                self.domain.is_none_or(|c| c == d.category),
            ];
            if counts.record(matches_query, filters) {
                result.push(d);
            }
        }
        if !q.is_empty() {
            result.sort_by_key(|d| {
                (
                    d.id != q && !d.display_name.eq_ignore_ascii_case(&q),
                    d.descriptor.is_none(),
                )
            });
        }
        (result, counts)
    }
    /// <summary>只放寬使用者指定的部分。取消可能晚到的組字，保留未清除的正式搜尋與範例狀態。</summary>
    fn relax(&mut self, action: SearchAction) {
        self.composition.cancel();
        self.reveal = true;
        match action {
            SearchAction::RemoveFilter(0) => {
                self.mode = 0;
            }
            SearchAction::RemoveFilter(1) => {
                self.domain = None;
            }
            SearchAction::RemoveFilter(_) => {}
            SearchAction::ClearFilters => {
                self.domain = None;
                self.mode = 0;
            }
            SearchAction::ClearQuery => {
                self.query.clear();
            }
            SearchAction::Reset => {
                self.reset_filters();
            }
        }
    }
    /// <summary>寬窗左側與窄窗頂部使用同一搜尋、列表和空結果處理。</summary>
    fn index(
        &mut self,
        view: &mut View<'_>,
        narrow: bool,
    ) -> Result<Entry, (egui::Id, SearchCounts<2>)> {
        view.card("catalog-index", |ui| {
            let id = ui.native().make_persistent_id("catalog-search");
            let input = ui.clearable_search(
                id,
                "搜尋元件",
                "搜尋元件、分類或方法",
                &mut self.query,
                &mut self.composition,
            );
            let mut changed = ui.segments(&LEVELS, &mut self.mode);
            let previous = self.domain;
            ui.native().horizontal_wrapped(|row| {
                row.spacing_mut().interact_size.y = 32.;
                row.spacing_mut().button_padding.x = 10.;
                egui::ComboBox::from_id_salt("category")
                    .selected_text(self.domain.map_or("全部分類", category))
                    .width(128.)
                    .show_ui(row, |menu| {
                        menu.selectable_value(&mut self.domain, None, "全部分類");
                        for item in ComponentCategory::ALL {
                            menu.selectable_value(&mut self.domain, Some(item), category(item));
                        }
                    });
                let clear = row.add_enabled(
                    self.mode != 0 || self.domain.is_some() || !self.query.is_empty(),
                    egui::Button::new("清除全部"),
                );
                let help = "清除搜尋文字、層級與分類";
                row.ctx()
                    .accesskit_node_builder(clear.id, |node| node.set_description(help));
                if clear.on_hover_text(help).clicked() {
                    self.reset_filters();
                    input.request_focus();
                    changed = true;
                }
            });
            changed |= self.domain != previous;
            if self.mode != 0 || self.domain.is_some() {
                ui.toolbar(|bar| {
                    if self.mode != 0 && bar.tag(LEVELS[self.mode]) {
                        self.relax(SearchAction::RemoveFilter(0));
                        input.request_focus();
                        changed = true;
                    }
                    if let Some(domain) = self.domain
                        && bar.tag(category(domain))
                    {
                        self.relax(SearchAction::RemoveFilter(1));
                        input.request_focus();
                        changed = true;
                    }
                });
            }
            let (matches, counts) = self.visible_results();
            if self.query.trim().is_empty() {
                ui.note(&format!("{} 項結果", counts.visible()));
            } else {
                ui.note(&format!(
                    "{} 項結果   ·   範圍內共 {} 項",
                    counts.visible(),
                    counts.in_scope()
                ));
            }
            let Some(first) = matches.first() else {
                self.reset_vector();
                return Err((id, counts));
            };
            // 新關鍵字優先定位最相關的結果。清除文字或調整範圍時，能繼續使用原範例就保留其資料。
            let new_query = input.changed() && !self.query.trim().is_empty();
            if first.id != self.selected
                && (new_query || !matches.iter().any(|d| d.id == self.selected))
            {
                self.start(*first);
            }
            self.reveal |= changed || input.changed();
            let t = ui.palette();
            ui.native().spacing_mut().item_spacing.y = 6.;
            ui.scroll_area(
                (
                    "catalog-results",
                    self.mode,
                    self.domain,
                    egui::Id::new(self.query.trim()),
                ),
                if narrow { 116. } else { 432. },
                |rows| {
                    for d in matches.iter() {
                        let active = d.id == self.selected;
                        let text = egui::RichText::new(d.display_name)
                            .size(13.5)
                            .color(if active { t.marked } else { t.text });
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
                            self.start(*d);
                        }
                    }
                },
            );
            Ok(*matches
                .iter()
                .find(|d| d.id == self.selected)
                .unwrap_or(first))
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
                    "行程摘要與動畫",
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
    fn detail(&mut self, ui: &mut View<'_>, d: Entry) {
        let item = d.example;
        let style = self.gallery.then(|| ui.palette());
        if style != self.style {
            self.style = style;
            if let Some((_, source)) = &mut self.preview {
                *source = item.source(style);
            }
        }
        let mut target = None;
        ui.card(("preview", d.id), |card| {
            card.toolbar(|bar| {
                bar.badge(d.level());
                bar.note(&format!("{}  /  {}", category(d.category), d.id));
            });
            card.section(Icon::Tiles, d.display_name);
            card.note(item.hint);
            if d.id == "bricks.vector_preview" {
                // 保留外部匯入和視窗取樣所持有的物件，畫面與複製範例使用同一介面。
                self.vector
                    .show_with_motion_control(card, &mut self.vector_reduced);
            } else if let Some((draw, _)) = self.preview.as_mut() {
                draw(card);
            }
            card.toolbar(|bar| {
                if bar.toolbar_button("重設範例", 86., false, true).clicked() {
                    self.start(d);
                    bar.native().ctx().request_repaint();
                }
                bar.note(item.api);
            });
            if d.related().next().is_some() {
                card.toolbar(|bar| {
                    bar.note(
                        match (
                            d.related().any(|e| d.includes(e)),
                            d.related().any(|e| e.includes(&d)),
                        ) {
                            (true, false) => "拆開使用",
                            (false, true) => "查看組合",
                            _ => "相關範例",
                        },
                    );
                    for link in d.related() {
                        let width =
                            (link.display_name.chars().count() as f32 * 14. + 24.).clamp(68., 210.);
                        let button = bar.toolbar_button(link.display_name, width, false, true);
                        bar.native()
                            .ctx()
                            .accesskit_node_builder(button.id, |node| {
                                node.set_label(format!("開啟 {}", link.display_name))
                            });
                        if button.clicked() {
                            target = Some(link.id);
                        }
                    }
                });
            }
            card.accordion("spec", "元件規格", &mut self.meta, |section| {
                if let Some(spec) = d.descriptor {
                    section.note(&format!(
                        "語義角色  {}     ·     引擎  {}",
                        spec.aria_role,
                        spec.engine.unwrap_or("無獨立引擎")
                    ));
                    if let Some((script, check)) = evidence(d.id) {
                        section
                            .note("原登錄案例的歷史驗收 · macOS · egui、GTK4、iced、GPUI、Tauri");
                        section.note(&format!("操作　{}", script.replace('|', " → ")));
                        section.note(&format!("判定　{}", check.replace('&', "、")));
                    }
                }
                section.note("目前程式使用的語義色");
                section.palette_strip();
            });
        });
        if let Some((_, program)) = &self.preview {
            ui.card(("code", d.id), |card| {
                if card.source_code(
                    d.id,
                    if self.gallery {
                        "src/main.rs · 含目前配色"
                    } else {
                        "src/main.rs"
                    },
                    program,
                    252.,
                ) {
                    self.notices.push("已送出完整程式碼至剪貼簿");
                }
            });
        }
        if let Some(id) = target {
            self.focus(id);
            ui.scroll_to_top();
            ui.native().ctx().request_repaint();
        }
    }
    /// <summary>圖鑑可單獨開窗，也可在展廳裡返回。每幀最多繪製一個範例。</summary>
    pub fn draw(&mut self, ui: &mut View<'_>) -> Option<Action> {
        let mut action = None;
        let width = ui.native().available_width();
        let narrow = width.floor() < 650. + ui.native().spacing().item_spacing.x.ceil();
        let combinations = EXAMPLES.iter().filter(|e| e.kinds.len() > 1).count();
        let count = format!(
            "{} 個單件   ·   {combinations} 組搭配   ·   {} 份程式",
            entries().len() - combinations,
            entries().len()
        );
        ui.toolbar(|bar| {
            if bar.page_title(
                width,
                "元件圖鑑",
                if narrow { "" } else { &count },
                false,
                self.embedded,
            ) {
                action = Some(Action::Back);
            }
        });
        if narrow {
            ui.note(&count);
        }
        let mut current = None;
        ui.weighted_grid("catalog", &[300, 660], 325, |i, col| {
            if i == 0 {
                current = Some(self.index(col, narrow));
                if self.gallery
                    && let Some(jump) = self.shortcuts(col)
                {
                    action = Some(jump);
                }
            } else if let Some(result) = current {
                match result {
                    Ok(d) => {
                        self.detail(col, d);
                    }
                    Err((id, counts)) => {
                        col.card("catalog-recovery", |card| {
                            let filters =
                                [LEVELS[self.mode], self.domain.map_or("全部分類", category)];
                            if let Some(action) =
                                card.search_recovery(id, "沒有相符元件", &counts, filters)
                            {
                                self.relax(action);
                            }
                        });
                    }
                }
            }
        });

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
        self.draw_at(self.index, page);
    }
    /// <summary>外層已有範例選單時，只掛載內容，不再額外繪製第二套頁籤。</summary>
    pub fn draw_at(&mut self, index: usize, page: &mut View<'_>) {
        let Some(slot) = self.pages.get_mut(index) else {
            return;
        };
        self.index = index;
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
