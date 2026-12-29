//! 使用邏輯點排版。所有文字、線條、卡片和焦點框均為原生繪製。
use egui::{
    Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Response, Sense,
    Shape, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, vec2,
};
use std::path::PathBuf;
pub type Ink = Color32;

/// <summary>完整發布的按鈕顏色。兩種動作各保留常態、懸停、按下、按下且懸停與停用。</summary>
#[cfg(feature = "settings")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublishedColors {
    pub(crate) environment: bricks_tokens::AppearanceInput,
    pub(crate) buttons: [[(Ink, Ink, Ink); 5]; 2],
    pub(crate) hover: bricks_tokens::Color,
    pub(crate) press: bricks_tokens::Color,
    pub(crate) focus: Ink,
}
pub type Box2 = (i32, i32, i32, i32);
pub const WHITE: Ink = Ink::WHITE;
pub const CLEAR: Ink = Ink::TRANSPARENT;
pub const FACES: [&str; 4] = ["冰川清透", "北歐原木", "深空冰川", "紫韻通透"];
pub const L: Align2 = Align2::LEFT_CENTER;
pub const C: Align2 = Align2::CENTER_CENTER;
pub const R: Align2 = Align2::RIGHT_CENTER;
/// <summary>將設計稿的六位色碼轉為不透明顏色。</summary>
pub const fn hex(n: u32) -> Ink {
    Ink::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
/// <summary>在兩個不透明色彩間做線性插值，供天空與主題色階使用。</summary>
pub fn mix(a: Ink, b: Ink, t: f32) -> Ink {
    let f = |u: u8, v: u8| (u as f32 + (v as f32 - u as f32) * t.clamp(0., 1.)).round() as u8;
    Ink::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub brand: bricks_tokens::BrandPreset,
    pub mode: bricks_tokens::ThemeMode,
    pub cards: crate::CardStyle,
    pub glass: crate::GlassStyle,
    pub bg: Ink,
    pub paper: Ink,
    pub text: Ink,
    pub dim: Ink,
    pub line: Ink,
    pub border: Ink,
    pub edge: Ink,
    pub faint: Ink,
    pub neutral: Ink,
    pub sold: Ink,
    pub blue: Ink,
    pub chosen: Ink,
    pub marked: Ink,
    pub danger: Ink,
    pub ok: Ink,
    pub on: Ink,
    #[cfg(feature = "settings")]
    pub published: Option<PublishedColors>,
}
impl Palette {
    /// <summary>原生與自繪控制項共用工作區發布的焦點色。</summary>
    pub(crate) fn focus_ink(self) -> Ink {
        #[cfg(feature = "settings")]
        if let Some(colors) = self.published {
            return colors.focus;
        }
        self.blue
    }
    /// <summary>只讀取正式發布的區域偏好。換色、視窗偏好及控制項本身的開關各自保留。</summary>
    pub(crate) fn reduce_in_scope(&self) -> bool {
        #[cfg(feature = "settings")]
        if let Some(colors) = self.published {
            return colors.environment.reduced_motion;
        }
        false
    }
    /// <summary>供自行繪製的數字與浮層合併目前色盤及系統的減少動效要求。</summary>
    pub fn reduced_motion(&self) -> bool {
        self.reduce_in_scope() || crate::svg::system_reduces_motion()
    }
    /// <summary>主題一次換整個色盤，選中、不可用與一般文字各有自己的顏色。</summary>
    pub fn new(theme: usize) -> Self {
        use bricks_tokens::{BrandPreset, ThemeMode};
        let (brand, mode) = match theme {
            1 => (BrandPreset::Nordic, ThemeMode::Light),
            2 => (BrandPreset::Frost, ThemeMode::Dark),
            3 => (BrandPreset::Plum, ThemeMode::Light),
            _ => (BrandPreset::Frost, ThemeMode::Light),
        };
        Self::brand(brand, mode)
    }
}

/// <summary>內建主題與設定中心共用語義色盤。原生文字編輯、選取、彈窗和焦點跟隨同一組顏色。</summary>
impl Palette {
    /// <summary>原生控制項可以直接套用，避免深色外觀繼承宿主的淺色輸入背景。</summary>
    pub fn visuals(self) -> egui::Visuals {
        let mut v = if self.mode == bricks_tokens::ThemeMode::Dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.override_text_color = Some(self.text);
        v.panel_fill = self.bg;
        v.window_fill = self.paper;
        v.extreme_bg_color = self.faint;
        v.faint_bg_color = self.neutral;
        v.hyperlink_color = self.marked;
        v.selection.bg_fill = self.chosen;
        v.selection.stroke = Stroke::new(1.5_f32, self.marked);
        v.error_fg_color = self.danger;
        v.warn_fg_color = bricks_egui::color(self.semantic().warn);
        v.window_stroke = Stroke::new(1_f32, self.border);
        v.text_cursor.stroke.color = self.blue;
        for (widget, bg, edge, text) in [
            (
                &mut v.widgets.noninteractive,
                self.paper,
                self.line,
                self.text,
            ),
            (&mut v.widgets.inactive, self.faint, self.border, self.text),
            (&mut v.widgets.hovered, self.chosen, self.blue, self.marked),
            (&mut v.widgets.active, self.chosen, self.blue, self.marked),
            (&mut v.widgets.open, self.chosen, self.blue, self.marked),
        ] {
            widget.bg_fill = bg;
            widget.weak_bg_fill = bg;
            widget.fg_stroke.color = text;
            widget.bg_stroke.color = edge;
            widget.corner_radius = self.cards.control_radius(8).into();
        }
        v
    }
}

/// <summary>優先使用系統的繁體蘋方。資產編號隨系統變動，從字型集合內的名稱識別字重。</summary>
pub(crate) fn chinese() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("BRICKS_FONT") {
        return Some(PathBuf::from(path));
    }
    let library = std::path::Path::new("/System/Library/AssetsV2");
    for dir in std::fs::read_dir(library).into_iter().flatten().flatten() {
        if !dir
            .file_name()
            .to_string_lossy()
            .starts_with("com_apple_MobileAsset_Font")
        {
            continue;
        }
        for asset in std::fs::read_dir(dir.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = asset.path().join("AssetData/PingFang.ttc");
            if path.is_file() {
                return Some(path);
            }
        }
    }
    [
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/STHeiti Medium.ttc",
        "C:/Windows/Fonts/msjh.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|p| p.is_file())
}
/// <summary>按字型的 PostScript 名稱取出對應面。沒有該名稱時，仍可用預設字面顯示中文。</summary>
fn face(bytes: &[u8], name: &str) -> u32 {
    (0..ttf_parser::fonts_in_collection(bytes).unwrap_or(1))
        .find(|&i| {
            ttf_parser::Face::parse(bytes, i).is_ok_and(|f| {
                f.names()
                    .into_iter()
                    .any(|n| n.name_id == 6 && n.to_string().as_deref() == Some(name))
            })
        })
        .unwrap_or(0)
}
/// <summary>從主機載入兩個字重，保留框架的符號後備字體。程式包不包含系統字型。</summary>
pub fn fonts(ctx: &egui::Context) {
    let mut d = FontDefinitions::default();
    let cjk = chinese();
    for (bold, name) in [(false, "Regular"), (true, "Semibold")] {
        let mut family = Vec::new();
        let mut add = |bytes: Vec<u8>, index: u32, key: &str| {
            if ttf_parser::Face::parse(&bytes, index).is_err() {
                return;
            }
            let mut data = FontData::from_owned(bytes);
            data.index = index;
            let id = format!("{key}-{name}");
            d.font_data.insert(id.clone(), data.into());
            family.push(id);
        };
        if let Ok(bytes) = std::fs::read("/System/Library/Fonts/HelveticaNeue.ttc") {
            add(bytes, u32::from(bold), "Latin");
        }
        if let Some(bytes) = cjk.as_ref().and_then(|p| std::fs::read(p).ok()) {
            let index = face(&bytes, &format!("PingFangTC-{name}"));
            add(bytes, index, "Han");
        }
        // 取件站名稱含日文分隔點。沿用本機字形備援，不修改可搜尋的原始文字。
        if let Ok(bytes) = std::fs::read("/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc")
        {
            add(bytes, 0, "Kana");
        }
        family.extend(d.families[&FontFamily::Proportional].iter().cloned());
        d.families.insert(
            if bold {
                FontFamily::Name("strong".into())
            } else {
                FontFamily::Proportional
            },
            family,
        );
    }
    if let Ok(bytes) = std::fs::read("/System/Library/Fonts/Menlo.ttc")
        && ttf_parser::Face::parse(&bytes, 1).is_ok()
    {
        let mut data = FontData::from_owned(bytes);
        data.index = 1;
        d.font_data.insert("figures".into(), data.into());
        d.families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "figures".into());
    }
    // 等寬的價格和程式碼共用字型組。拉丁字形仍由等寬字型優先，中文註解沿用現有字型，不重複載入檔案。
    let fallback = d.families[&FontFamily::Proportional].clone();
    let mono = d.families.entry(FontFamily::Monospace).or_default();
    for name in fallback {
        if !mono.contains(&name) {
            mono.push(name);
        }
    }
    ctx.set_fonts(d);
}
/// <summary>依實際字寬把字型高度換算為設計稿的方塊字寬。</summary>
pub fn sized(ui: &Ui, size: f32, bold: bool) -> FontId {
    let family = if bold
        && ui.fonts(|f| {
            f.definitions()
                .families
                .contains_key(&FontFamily::Name("strong".into()))
        }) {
        FontFamily::Name("strong".into())
    } else {
        FontFamily::Proportional
    };
    let probe = FontId::new(32., family.clone());
    let width = ui.fonts_mut(|f| f.glyph_width(&probe, '澄'));
    FontId::new(size * (32. / width.max(1.)).clamp(0.9, 1.5), family)
}

pub struct Sheet<'a> {
    pub ui: &'a mut Ui,
    pub origin: Pos2,
    pub zoom: f32,
    pub t: Palette,
    pub key: &'static str,
}
impl Sheet<'_> {
    /// <summary>讓卡片內的繪圖點與滑鼠命中點共用轉換。</summary>
    pub fn p(&self, x: i32, y: i32) -> Pos2 {
        self.origin + vec2(x as f32, y as f32) * self.zoom
    }
    /// <summary>建立目前卡片中的相對矩形。</summary>
    pub fn rect(&self, b: Box2) -> Rect {
        Rect::from_min_size(self.p(b.0, b.1), vec2(b.2 as f32, b.3 as f32) * self.zoom)
    }
    /// <summary>在同一個裁剪區內繪製圓角底色和邊線。</summary>
    pub fn tile(&self, b: Box2, r: u8, bg: Ink, line: Ink) {
        self.ui.painter().rect(
            self.rect(b),
            (r as f32 * self.zoom).round() as u8,
            bg,
            Stroke::new(self.zoom, line),
            StrokeKind::Inside,
        );
    }
    /// <summary>使用模糊陰影，保留表面和環境之間的低對比邊界。</summary>
    pub fn shadow(&self, b: Box2, r: u8, dy: i8, blur: u8, alpha: u8) {
        let shadow = egui::epaint::Shadow {
            offset: [0, dy],
            blur,
            spread: 0,
            color: Ink::from_rgba_unmultiplied(17, 24, 39, alpha),
        };
        self.ui
            .painter()
            .add(shadow.as_shape(self.rect(b), (r as f32 * self.zoom).round() as u8));
    }
    /// <summary>展廳卡片共用外框、圓角與兩層陰影。</summary>
    pub fn card(&self, b: Box2) {
        self.ui
            .painter()
            .add(self.t.card_shape(self.ui, self.rect(b), self.zoom));
    }
    /// <summary>以置中基線排版單行文字，標題與數值使用較粗的獨立字面。</summary>
    pub fn text(
        &self,
        point: (i32, i32),
        a: Align2,
        label: &str,
        size: f32,
        bold: bool,
        color: Ink,
    ) {
        let (x, y) = point;
        let id = sized(self.ui, size * self.zoom, bold);
        self.ui.painter().text(self.p(x, y), a, label, id, color);
    }
    /// <summary>價格、時間和外幣使用等寬數字，避免報價改變造成字元橫移。</summary>
    pub fn number(&self, x: i32, y: i32, a: Align2, label: &str, size: f32, color: Ink) {
        self.ui.painter().text(
            self.p(x, y),
            a,
            label,
            FontId::monospace(size * self.zoom),
            color,
        );
    }
    /// <summary>一般說明文字。</summary>
    pub fn note(&self, x: i32, y: i32, v: &str) {
        self.text((x, y), L, v, 12.3, false, self.t.dim);
    }
    /// <summary>以圓頭端點連接圖示筆畫。</summary>
    pub fn path(&self, v: &[(i32, i32)], width: f32, color: Ink) {
        self.ui.painter().add(Shape::line(
            v.iter().map(|&(x, y)| self.p(x, y)).collect(),
            Stroke::new(width * self.zoom, color),
        ));
    }
    /// <summary>繪製實心圖案。</summary>
    pub fn fill(&self, v: &[(i32, i32)], color: Ink) {
        self.ui.painter().add(Shape::convex_polygon(
            v.iter().map(|&(x, y)| self.p(x, y)).collect(),
            color,
            Stroke::NONE,
        ));
    }
    /// <summary>繪製圓形節點。</summary>
    pub fn dot(&self, x: i32, y: i32, r: f32, c: Ink) {
        self.ui
            .painter()
            .circle_filled(self.p(x, y), r * self.zoom, c);
    }
    /// <summary>外圈用於圖示和趨勢節點。</summary>
    pub fn ring(&self, x: i32, y: i32, r: f32, w: f32, c: Ink) {
        self.ui
            .painter()
            .circle_stroke(self.p(x, y), r * self.zoom, Stroke::new(w * self.zoom, c));
    }
    /// <summary>穩定的區域識別讓捲動和欄位重排後仍能追蹤點擊、焦點及拖曳。</summary>
    pub fn hit(&self, b: Box2, label: &str, sense: Sense) -> Response {
        self.hit_with_id(b, label, sense, self.ui.id().with((self.key, b.0, b.1)))
    }
    /// <summary>由控制項決定穩定識別，視窗縮放使按鈕改變座標時保留焦點。</summary>
    pub(crate) fn hit_with_id(&self, b: Box2, label: &str, sense: Sense, id: egui::Id) -> Response {
        self.hit_with_ring(b, label, sense, id, false)
    }
    /// <summary>緊貼裁切邊界的表頭使用內框，保留完整命中區。一般按鈕仍使用原有外框。</summary>
    pub(crate) fn hit_with_ring(
        &self,
        b: Box2,
        label: &str,
        sense: Sense,
        id: egui::Id,
        inset: bool,
    ) -> Response {
        let r = self
            .ui
            .interact(self.rect(b), id, sense)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, self.ui.is_enabled(), label));
        if r.has_focus() {
            let focus = self.t.focus_ink();
            self.ui.painter().rect_stroke(
                if inset {
                    r.rect.shrink(2.)
                } else {
                    r.rect.expand(2.)
                },
                8,
                Stroke::new(2_f32, focus),
                if inset {
                    StrokeKind::Inside
                } else {
                    StrokeKind::Outside
                },
            );
        }
        r
    }
    /// <summary>命中測試與輕微指向回饋，不改變排版尺寸。</summary>
    pub fn click(&self, b: Box2, label: &str) -> bool {
        let r = self.hit(b, label, Sense::click());
        if r.enabled() && (r.hovered() || r.is_pointer_button_down_on()) {
            let opacity = if r.is_pointer_button_down_on() {
                0.16
            } else {
                0.07
            };
            self.tile(
                b,
                self.t.cards.control_radius(9),
                self.t.blue.gamma_multiply(opacity),
                CLEAR,
            );
        }
        r.clicked()
    }
    /// <summary>主要動作與次要動作共用按壓、鍵盤和視覺焦點處理。</summary>
    pub fn button(&self, b: Box2, label: &str, primary: bool, r: u8) -> bool {
        let t = self.t;
        let r = t.cards.control_radius(r);
        let response = self.hit(b, label, Sense::click());
        // 游標離開視窗的最後一輪仍可能命中舊位置，沒有實際指標時立即恢復常態。
        let hover = response.hovered() && self.ui.ctx().pointer_hover_pos().is_some();
        let pressed = response.is_pointer_button_down_on();
        if primary && response.enabled() && !pressed {
            self.shadow(b, r, 3, 8, 22);
        }
        let base = if primary { t.blue } else { t.paper };
        let colors = if response.enabled() {
            (
                if pressed {
                    mix(base, t.text, 0.16)
                } else if hover {
                    mix(base, t.text, 0.08)
                } else {
                    base
                },
                if primary { t.on } else { t.text },
                if primary { CLEAR } else { t.edge },
            )
        } else {
            (t.neutral, t.dim, t.line)
        };
        #[cfg(feature = "settings")]
        let colors = t.published.map_or(colors, |p| {
            let state = if !response.enabled() {
                4
            } else {
                usize::from(hover) + 2 * usize::from(response.is_pointer_button_down_on())
            };
            p.buttons[usize::from(!primary)][state]
        });
        self.tile(b, r, colors.0, colors.2);
        self.fitted(b, label, if b.3 > 40 { 14.5 } else { 13. }, true, colors.1);
        response.clicked()
    }
}
impl Sheet<'_> {
    /// <summary>短標籤置中。超長時在元件內省略，不穿透相鄰欄位。</summary>
    pub fn fitted(&self, b: Box2, label: &str, size: f32, bold: bool, ink: Ink) {
        self.bounded(b, label, sized(self.ui, size * self.zoom, bold), ink, C);
    }
    /// <summary>在限定欄寬中靠左顯示一行文字。</summary>
    pub fn leading(&self, b: Box2, label: &str, size: f32, bold: bool, ink: Ink) {
        self.bounded(b, label, sized(self.ui, size * self.zoom, bold), ink, L);
    }
    /// <summary>以實際字型量測並截斷，完整文字仍保留在無障礙標籤。</summary>
    pub(crate) fn bounded(&self, b: Box2, label: &str, font: FontId, ink: Ink, align: Align2) {
        let rect = self.rect(b);
        if rect.width() <= 2. {
            return;
        }
        let mut job = egui::text::LayoutJob::simple_singleline(label.into(), font, ink);
        job.wrap.max_width = rect.width() - 2.;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = self.ui.fonts_mut(|f| f.layout_job(job));
        let pos = if align == L {
            rect.left_center() - vec2(0., galley.size().y / 2.)
        } else if align == R {
            rect.right_center() - vec2(galley.size().x, galley.size().y / 2.)
        } else {
            rect.center() - galley.size() / 2.
        };
        self.ui
            .painter()
            .with_clip_rect(rect)
            .galley(pos, galley, ink);
    }
}
