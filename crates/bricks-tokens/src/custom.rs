//! V5/V8 自定義色彩推導、自定義背景、自定義圖片安全驗證與自定義風格包（0GC、`#![no_std]`）。
//!
//! 本模組提供純 Rust、零堆積配置（熱路徑 `Copy`）且嚴格守住 WCAG 2.2 與 INV-12 安全邊界的客製化原語：
//! - `StyleArchetype`：跨風格美學原型（標準、賽博朋克、二次元、漫畫風、五大遊戲風格、Bento 與自定義）。
//! - `CustomColorSeed` 與 `derive_custom_palette`：由任意種子色確定性推導全合格語義色盤（含極端自訂紙面／表面自動收斂）。
//! - `BackgroundSpec`、`PatternKind`、`ImageLayerSpec`：結構化零注入背景與圖片圖層宣告。
//! - `validate_image_asset`：以魔術位元組、PNG IHDR 防解壓炸彈與嚴格無配置 SVG 語法掃描杜絕 XSS／XXE／SSRF。

use core::str::FromStr;

use crate::color::{Color, ContrastThreshold, auto_foreground};
use crate::error::BricksError;
use crate::id::ImageAssetId;
use crate::palette::{BrandPreset, Density, RadiusScale, SemanticPalette, SurfaceStyle, ThemeMode};

/// <summary>視覺美學原型（與品牌、材質正交，也可由一鍵風格包綁定）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StyleArchetype {
    /// 經典現代桌面與企業應用（鏽磚標準）。
    Standard,
    /// 賽博朋克：霓虹描邊、掃描線、切角硬光與高壓電感。
    Cyberpunk,
    /// 二次元／ACG：賽璐璐硬邊色塊、晴空漸層與高明快飾帶。
    Anime,
    /// 漫畫風：純墨粗框、網點陰影、速度線與硬切分鏡。
    Manga,
    /// 科幻戰術 HUD：雷達網格、裝甲切角與數據讀數。
    GameScifi,
    /// 奇幻史詩 RPG：羊皮紙質、雙層鎏金邊框與紋章裝飾。
    GameRpg,
    /// 復古像素街機：8-bit 階梯硬邊、像素網格與零模糊投影。
    GamePixel,
    /// 治癒休閒遊戲：柔和圓潤、糖果貼紙陰影與粉嫩暖光。
    GameCozy,
    /// 電競競技對戰：暗黑碳纖斜切、螢光戰隊條與高反差排行榜。
    GameEsports,
    /// V6 匠藝 Bento：冷白畫布、純白大圓角浮卡、柔霧擴散影與極致留白。
    Bento,
    /// 完全自定義風格包。
    Custom,
}

impl StyleArchetype {
    pub const ALL: [Self; 11] = [
        Self::Standard,
        Self::Cyberpunk,
        Self::Anime,
        Self::Manga,
        Self::GameScifi,
        Self::GameRpg,
        Self::GamePixel,
        Self::GameCozy,
        Self::GameEsports,
        Self::Bento,
        Self::Custom,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Cyberpunk => "cyberpunk",
            Self::Anime => "anime",
            Self::Manga => "manga",
            Self::GameScifi => "game-scifi",
            Self::GameRpg => "game-rpg",
            Self::GamePixel => "game-pixel",
            Self::GameCozy => "game-cozy",
            Self::GameEsports => "game-esports",
            Self::Bento => "bento",
            Self::Custom => "custom",
        }
    }
}

impl FromStr for StyleArchetype {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "standard" => Ok(Self::Standard),
            "cyberpunk" => Ok(Self::Cyberpunk),
            "anime" => Ok(Self::Anime),
            "manga" => Ok(Self::Manga),
            "game-scifi" => Ok(Self::GameScifi),
            "game-rpg" => Ok(Self::GameRpg),
            "game-pixel" => Ok(Self::GamePixel),
            "game-cozy" => Ok(Self::GameCozy),
            "game-esports" => Ok(Self::GameEsports),
            "bento" => Ok(Self::Bento),
            "custom" => Ok(Self::Custom),
            _ => Err(BricksError::format("archetype.unknown")),
        }
    }
}

/// <summary>程式化背景紋理類型（結構化枚舉，禁止任意 CSS 字串，INV-12）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PatternKind {
    None,
    DotGrid,
    CyberScanlines,
    ComicHalftone,
    PixelGrid,
    ParchmentGrain,
    SakuraPetals,
    HexMesh,
}

impl PatternKind {
    pub const ALL: [Self; 8] = [
        Self::None,
        Self::DotGrid,
        Self::CyberScanlines,
        Self::ComicHalftone,
        Self::PixelGrid,
        Self::ParchmentGrain,
        Self::SakuraPetals,
        Self::HexMesh,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::DotGrid => "dot-grid",
            Self::CyberScanlines => "cyber-scanlines",
            Self::ComicHalftone => "comic-halftone",
            Self::PixelGrid => "pixel-grid",
            Self::ParchmentGrain => "parchment-grain",
            Self::SakuraPetals => "sakura-petals",
            Self::HexMesh => "hex-mesh",
        }
    }
}

impl FromStr for PatternKind {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "none" => Ok(Self::None),
            "dot-grid" => Ok(Self::DotGrid),
            "cyber-scanlines" => Ok(Self::CyberScanlines),
            "comic-halftone" => Ok(Self::ComicHalftone),
            "pixel-grid" => Ok(Self::PixelGrid),
            "parchment-grain" => Ok(Self::ParchmentGrain),
            "sakura-petals" => Ok(Self::SakuraPetals),
            "hex-mesh" => Ok(Self::HexMesh),
            _ => Err(BricksError::format("pattern.unknown")),
        }
    }
}

/// <summary>圖片縮放填充模式。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageFit {
    Cover,
    Contain,
    Fill,
    Tile,
}

impl ImageFit {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cover => "cover",
            Self::Contain => "contain",
            Self::Fill => "fill",
            Self::Tile => "tile",
        }
    }
}

impl FromStr for ImageFit {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "cover" => Ok(Self::Cover),
            "contain" => Ok(Self::Contain),
            "fill" => Ok(Self::Fill),
            "tile" => Ok(Self::Tile),
            _ => Err(BricksError::format("image_fit.unknown")),
        }
    }
}

/// <summary>圖片對齊錨點。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageAnchor {
    Center,
    Top,
    Bottom,
    Left,
    Right,
}

impl ImageAnchor {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

impl FromStr for ImageAnchor {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "center" => Ok(Self::Center),
            "top" => Ok(Self::Top),
            "bottom" => Ok(Self::Bottom),
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            _ => Err(BricksError::format("image_anchor.unknown")),
        }
    }
}

/// <summary>圖片混合模式。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageBlend {
    Normal,
    Multiply,
    Screen,
    Overlay,
}

impl ImageBlend {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Multiply => "multiply",
            Self::Screen => "screen",
            Self::Overlay => "overlay",
        }
    }
}

impl FromStr for ImageBlend {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "normal" => Ok(Self::Normal),
            "multiply" => Ok(Self::Multiply),
            "screen" => Ok(Self::Screen),
            "overlay" => Ok(Self::Overlay),
            _ => Err(BricksError::format("image_blend.unknown")),
        }
    }
}

/// <summary>自定義圖片圖層規格（固定大小 Copy，0GC；內建保護性 Scrim 遮罩參數確保文字可讀）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImageLayerSpec {
    pub asset: ImageAssetId,
    pub fit: ImageFit,
    pub anchor: ImageAnchor,
    pub blend: ImageBlend,
    /// 圖片不透明度（0..=100）。
    pub opacity_pct: u8,
    /// 背景柔化半徑（0..=32 px）。
    pub blur_px: u8,
    /// 焦點 X 百分比（0..=100）。
    pub focal_x_pct: u8,
    /// 焦點 Y 百分比（0..=100）。
    pub focal_y_pct: u8,
    /// 保護性 Scrim 遮罩色（必須不透明）。
    pub scrim_color: Color,
    /// 保護性 Scrim 遮罩強度（0..=100）。
    pub scrim_opacity_pct: u8,
}

impl ImageLayerSpec {
    pub const fn new(asset: ImageAssetId, scrim_color: Color) -> Self {
        Self {
            asset,
            fit: ImageFit::Cover,
            anchor: ImageAnchor::Center,
            blend: ImageBlend::Normal,
            opacity_pct: 100,
            blur_px: 0,
            focal_x_pct: 50,
            focal_y_pct: 50,
            scrim_color,
            scrim_opacity_pct: 45,
        }
    }

    pub fn validate(&self) -> Result<(), BricksError> {
        if !self.asset.is_valid() {
            return Err(BricksError::invalid("image.invalid_asset_id"));
        }
        if self.opacity_pct > 100
            || self.blur_px > 32
            || self.focal_x_pct > 100
            || self.focal_y_pct > 100
            || self.scrim_opacity_pct > 100
        {
            return Err(BricksError::format("image.param_out_of_range"));
        }
        if !self.scrim_color.is_opaque() {
            return Err(BricksError::format("image.scrim_must_be_opaque"));
        }
        Ok(())
    }
}

/// <summary>自定義背景規格（純結構化 Copy，無 CSS 逃生口，0GC）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BackgroundSpec {
    Solid(Color),
    LinearGradient {
        angle_deg: u16,
        start: Color,
        end: Color,
    },
    RadialGlow {
        center_x_pct: u8,
        center_y_pct: u8,
        primary: Color,
        secondary: Color,
    },
    Pattern {
        kind: PatternKind,
        base: Color,
        ink: Color,
        opacity_pct: u8,
        cell_px: u8,
    },
    Image(ImageLayerSpec),
}

impl BackgroundSpec {
    pub fn validate(&self) -> Result<(), BricksError> {
        match *self {
            Self::Solid(c) => {
                if !c.is_opaque() {
                    return Err(BricksError::format("bg.solid_must_be_opaque"));
                }
                Ok(())
            }
            Self::LinearGradient {
                angle_deg,
                start,
                end,
            } => {
                if angle_deg >= 360 || !start.is_opaque() || !end.is_opaque() {
                    return Err(BricksError::format("bg.invalid_linear_gradient"));
                }
                Ok(())
            }
            Self::RadialGlow {
                center_x_pct,
                center_y_pct,
                primary,
                secondary,
            } => {
                if center_x_pct > 100
                    || center_y_pct > 100
                    || !primary.is_opaque()
                    || !secondary.is_opaque()
                {
                    return Err(BricksError::format("bg.invalid_radial_glow"));
                }
                Ok(())
            }
            Self::Pattern {
                base,
                ink,
                opacity_pct,
                cell_px,
                ..
            } => {
                if !base.is_opaque()
                    || !ink.is_opaque()
                    || opacity_pct > 100
                    || !(4..=128).contains(&cell_px)
                {
                    return Err(BricksError::format("bg.invalid_pattern"));
                }
                Ok(())
            }
            Self::Image(img) => img.validate(),
        }
    }
}

/// <summary>自定義色彩種子設定（可自動收斂至全 WCAG 2.2 合格色盤）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CustomColorSeed {
    pub accent: Color,
    pub secondary: Option<Color>,
    pub paper: Option<Color>,
    pub surface: Option<Color>,
    /// `true` 時自動將極端亮／暗強調色與表面收斂至符合 WCAG 2.2 全部對比；`false` 時採嚴格驗證。
    pub auto_adjust: bool,
}

impl CustomColorSeed {
    pub const fn from_accent(accent: Color) -> Self {
        Self {
            accent,
            secondary: None,
            paper: None,
            surface: None,
            auto_adjust: true,
        }
    }
}

/// <summary>可攜自定義風格包（固定大小 Copy，0GC）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CustomStylePack {
    pub archetype: StyleArchetype,
    pub brand: BrandPreset,
    pub surface: SurfaceStyle,
    pub radius: RadiusScale,
    pub density: Density,
    pub custom_colors: Option<CustomColorSeed>,
    pub background: Option<BackgroundSpec>,
    /// 卡片外框線寬（1..=4 px）。
    pub border_width_px: u8,
    /// 漫畫／像素／浮雕硬偏移陰影距離（0..=12 px）。
    pub shadow_offset_px: u8,
    /// 賽博／電競霓虹發光強度（0..=100）。
    pub glow_intensity_pct: u8,
}

impl CustomStylePack {
    pub const fn standard() -> Self {
        Self {
            archetype: StyleArchetype::Standard,
            brand: BrandPreset::Blue,
            surface: SurfaceStyle::Clean,
            radius: RadiusScale::Rounded,
            density: Density::Normal,
            custom_colors: None,
            background: None,
            border_width_px: 1,
            shadow_offset_px: 0,
            glow_intensity_pct: 0,
        }
    }

    /// V6 匠藝 Bento 預設風格包（冰川清透 × Bento 大圓角浮卡 × 寬適留白）。
    pub const fn bento_frost() -> Self {
        Self {
            archetype: StyleArchetype::Bento,
            brand: BrandPreset::Frost,
            surface: SurfaceStyle::Bento,
            radius: RadiusScale::Soft,
            density: Density::Comfortable,
            custom_colors: None,
            background: None,
            border_width_px: 1,
            shadow_offset_px: 0,
            glow_intensity_pct: 0,
        }
    }

    pub fn validate(&self) -> Result<(), BricksError> {
        if !(1..=4).contains(&self.border_width_px)
            || self.shadow_offset_px > 12
            || self.glow_intensity_pct > 100
        {
            return Err(BricksError::format("style_pack.metric_out_of_range"));
        }
        if let Some(bg) = self.background {
            bg.validate()?;
        }
        if let Some(seed) = self.custom_colors {
            let _ = derive_custom_palette(seed, ThemeMode::Light)?;
            let _ = derive_custom_palette(seed, ThemeMode::Dark)?;
        }
        Ok(())
    }
}

/// <summary>受支援之圖片資產格式。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Webp,
    SafeSvg,
}

const MAX_RASTER_DIM: u32 = 16_384;
const MAX_RASTER_PIXELS: u64 = 64_000_000;

/// <summary>驗證外部圖片資產魔術位元組、PNG IHDR 防解壓炸彈與 SVG XSS/XXE/SSRF 邊界（0GC）。</summary>
pub fn validate_image_asset(bytes: &[u8], max_bytes: usize) -> Result<ImageFormat, BricksError> {
    if bytes.is_empty() || bytes.len() > max_bytes {
        return Err(BricksError::format("image.size_out_of_bounds"));
    }
    if bytes.len() >= 8 && bytes[0..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        // 若完整攜帶 PNG IHDR 區段（24 位元組以上），嚴格檢查寬高防解壓炸彈
        if bytes.len() >= 24 {
            if &bytes[12..16] != b"IHDR" {
                return Err(BricksError::format("image.invalid_png_ihdr"));
            }
            let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
            let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
            let pixels = (width as u64).saturating_mul(height as u64);
            if width == 0
                || height == 0
                || width > MAX_RASTER_DIM
                || height > MAX_RASTER_DIM
                || pixels > MAX_RASTER_PIXELS
            {
                return Err(BricksError::limit_exceeded("image.png_dimensions_exceeded"));
            }
        }
        return Ok(ImageFormat::Png);
    }
    if bytes.len() >= 4 && bytes[0..3] == [0xFF, 0xD8, 0xFF] && bytes[3] >= 0xC0 && bytes[3] != 0xFF
    {
        return Ok(ImageFormat::Jpeg);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok(ImageFormat::Webp);
    }
    if let Ok(text) = core::str::from_utf8(bytes) {
        let trimmed = text.trim_start();
        if trimmed.starts_with("<svg") || trimmed.starts_with("<?xml") {
            if !has_valid_svg_root(trimmed) {
                return Err(BricksError::format("image.invalid_svg"));
            }
            if contains_unsafe_svg_construct(trimmed) {
                return Err(BricksError::format("image.unsafe_svg_rejected"));
            }
            return Ok(ImageFormat::SafeSvg);
        }
    }
    Err(BricksError::format("image.unsupported_format"))
}

/// 確認根節點為 `<svg`（略過開頭 `<?xml ...?>` 宣告與 `<!-- ... -->` 註解，禁止 `<!DOCTYPE` / `<svgfoo`）。
fn has_valid_svg_root(src: &str) -> bool {
    let mut rest = src.trim_start();
    loop {
        if rest.starts_with("<?xml") {
            let Some(end) = rest.find("?>") else {
                return false;
            };
            rest = rest[end + 2..].trim_start();
        } else if rest.starts_with("<!--") {
            let Some(end) = rest.find("-->") else {
                return false;
            };
            rest = rest[end + 3..].trim_start();
        } else {
            break;
        }
    }
    let bytes = rest.as_bytes();
    if bytes.len() < 5 {
        return false;
    }
    let starts_svg = bytes[0] == b'<'
        && bytes[1].eq_ignore_ascii_case(&b's')
        && bytes[2].eq_ignore_ascii_case(&b'v')
        && bytes[3].eq_ignore_ascii_case(&b'g')
        && matches!(bytes[4], b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/');
    starts_svg && contains_ascii_case_insensitive(bytes, b"</svg>")
        || (starts_svg && rest.contains("/>"))
}

/// 零堆積嚴格掃描 SVG 中的 XSS / XXE / SSRF / 外部連結與所有 `on[a-z]+\s*=` 事件處理器。
fn contains_unsafe_svg_construct(src: &str) -> bool {
    let bytes = src.as_bytes();
    // 1. 禁止 XXE / DTD / 危險標籤 / 腳本 URI / 數字字元實體混淆
    let forbidden_literals: [&[u8]; 24] = [
        b"<!doctype",
        b"<!entity",
        b"<!element",
        b"<script",
        b"</script",
        b"<foreignobject",
        b"<iframe",
        b"<embed",
        b"<object",
        b"<applet",
        b"<style",
        b"<animate",
        b"<set",
        b"<handler",
        b"<listener",
        b"<meta",
        b"<link",
        b"<base",
        b"<form",
        b"javascript:",
        b"vbscript:",
        b"data:",
        b"&#",
        b"url(",
    ];
    for needle in forbidden_literals {
        if contains_ascii_case_insensitive(bytes, needle) {
            return true;
        }
    }
    // 2. 掃描任何屬性名稱匹配 `on[a-z]+\s*=`（涵蓋全部 60+ SVG/HTML 事件處理器與空白變體）
    if has_event_handler_attr(bytes) {
        return true;
    }
    // 3. 禁止外部 href / xlink:href / src（只允許安全本機片段 `#id`；允許標準 xmlns 命名空間）
    if has_external_resource_attr(bytes) {
        return true;
    }
    false
}

fn has_event_handler_attr(bytes: &[u8]) -> bool {
    let n = bytes.len();
    let mut i = 0;
    while i + 4 <= n {
        let prev_is_sep = i == 0
            || matches!(
                bytes[i - 1],
                b' ' | b'\t' | b'\r' | b'\n' | b'<' | b'/' | b'"' | b'\''
            );
        if prev_is_sep
            && bytes[i].eq_ignore_ascii_case(&b'o')
            && bytes[i + 1].eq_ignore_ascii_case(&b'n')
            && bytes[i + 2].is_ascii_alphabetic()
        {
            let mut j = i + 2;
            while j < n && bytes[j].is_ascii_alphabetic() {
                j += 1;
            }
            while j < n && matches!(bytes[j], b' ' | b'\t' | b'\r' | b'\n') {
                j += 1;
            }
            if j < n && bytes[j] == b'=' {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn has_external_resource_attr(bytes: &[u8]) -> bool {
    let n = bytes.len();
    let attrs: [&[u8]; 3] = [b"href", b"xlink:href", b"src"];
    let mut i = 0;
    while i < n {
        let prev_is_sep = i == 0 || matches!(bytes[i - 1], b' ' | b'\t' | b'\r' | b'\n' | b'<');
        if prev_is_sep {
            for attr in attrs {
                let len = attr.len();
                if i + len < n && eq_ascii_ci(&bytes[i..i + len], attr) {
                    let mut j = i + len;
                    while j < n && matches!(bytes[j], b' ' | b'\t' | b'\r' | b'\n') {
                        j += 1;
                    }
                    if j < n && bytes[j] == b'=' {
                        j += 1;
                        while j < n && matches!(bytes[j], b' ' | b'\t' | b'\r' | b'\n') {
                            j += 1;
                        }
                        if j < n && (bytes[j] == b'"' || bytes[j] == b'\'') {
                            j += 1;
                        }
                        while j < n && matches!(bytes[j], b' ' | b'\t' | b'\r' | b'\n') {
                            j += 1;
                        }
                        // 只允許空值或本機片段引用 `#...`，其餘皆視為外部資源／潛在 SSRF
                        if j < n && bytes[j] != b'#' && bytes[j] != b'"' && bytes[j] != b'\'' {
                            return true;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    false
}

fn eq_ascii_ci(a: &[u8], b: &[u8]) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn contains_ascii_case_insensitive(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    let last = haystack.len() - needle.len();
    for start in 0..=last {
        let mut matched = true;
        for i in 0..needle.len() {
            if haystack[start + i].to_ascii_lowercase() != needle[i] {
                matched = false;
                break;
            }
        }
        if matched {
            return true;
        }
    }
    false
}

/// <summary>由自定義種子色推導完整語義色盤，並強制通過全部 WCAG 2.2 對比檢查（0GC）。</summary>
pub fn derive_custom_palette(
    seed: CustomColorSeed,
    mode: ThemeMode,
) -> Result<SemanticPalette, BricksError> {
    if !seed.accent.is_opaque() {
        return Err(BricksError::format("custom.accent_must_be_opaque"));
    }
    if seed.secondary.is_some_and(|color| !color.is_opaque()) {
        return Err(BricksError::format("custom.secondary_must_be_opaque"));
    }
    if seed.paper.is_some_and(|color| !color.is_opaque()) {
        return Err(BricksError::format("custom.paper_must_be_opaque"));
    }
    if seed.surface.is_some_and(|color| !color.is_opaque()) {
        return Err(BricksError::format("custom.surface_must_be_opaque"));
    }

    let tint = seed.secondary.unwrap_or(seed.accent);
    // 依據實際表面亮度推斷有效明暗基準（解決 Light 傳入深色自訂 surface 或 Dark 傳入淺色 surface 的衝突）
    let initial_surface = seed.surface.unwrap_or(match mode {
        ThemeMode::Light => Color::WHITE,
        ThemeMode::Dark => blend_opaque(Color::hex(0x191D28), tint, 18),
    });
    let eff_dark = initial_surface.relative_luminance().unwrap_or(0.5) < 0.35;
    let eff_mode = if seed.auto_adjust {
        if eff_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        }
    } else {
        mode
    };

    let mut pal = SemanticPalette::preset(BrandPreset::Blue, eff_mode);

    match eff_mode {
        ThemeMode::Light => {
            pal.paper = seed
                .paper
                .unwrap_or_else(|| blend_opaque(Color::hex(0xF5F6F8), tint, 12));
            pal.surface = seed.surface.unwrap_or(Color::WHITE);
            pal.surface_subtle = blend_opaque(pal.surface, tint, 7);
            pal.surface_raised = pal.surface;
            pal.neutral = blend_opaque(pal.surface, Color::hex(0x636E82), 26);
            pal.neutral_strong = blend_opaque(pal.surface, Color::hex(0x636E82), 42);
            pal.line = blend_opaque(pal.surface, Color::hex(0x636E82), 38);
            pal.line_strong = blend_opaque(pal.surface, Color::hex(0x475569), 64);
            pal.edge = blend_opaque(Color::hex(0x636E82), tint, 16);
            pal.chosen = blend_opaque(pal.surface, seed.accent, 28);
            pal.chosen_subtle = blend_opaque(pal.surface, seed.accent, 14);
        }
        ThemeMode::Dark => {
            pal.paper = seed
                .paper
                .unwrap_or_else(|| blend_opaque(Color::hex(0x101218), tint, 14));
            pal.surface = initial_surface;
            pal.surface_subtle = blend_opaque(pal.paper, pal.surface, 128);
            pal.surface_raised = blend_opaque(pal.surface, Color::WHITE, 14);
            pal.neutral = blend_opaque(pal.surface, Color::WHITE, 20);
            pal.neutral_strong = blend_opaque(pal.surface, Color::WHITE, 34);
            pal.line = blend_opaque(pal.surface, Color::WHITE, 36);
            pal.line_strong = blend_opaque(pal.surface, Color::WHITE, 58);
            pal.edge = blend_opaque(Color::hex(0x8E9BB2), tint, 20);
            pal.chosen = blend_opaque(pal.surface, seed.accent, 52);
            pal.chosen_subtle = blend_opaque(pal.surface, seed.accent, 32);
        }
    }

    if seed.auto_adjust {
        // 若使用者指定與 surface 亮度極端反向的 paper（如深紙配白卡），先確保中性基底一致
        let text_bgs = [
            pal.surface,
            pal.surface_subtle,
            pal.surface_raised,
            pal.paper,
            pal.chosen,
            pal.chosen_subtle,
            pal.neutral,
            pal.neutral_strong,
        ];
        // 若 paper 與 surface 極端對立（無法找到單一文字色同時 >= 4.5:1），將 paper 適度收斂至與 surface 同側
        if choose_best_text_color(&text_bgs).is_none() {
            pal.paper = if eff_dark {
                blend_opaque(pal.surface, Color::BLACK, 32)
            } else {
                blend_opaque(pal.surface, Color::hex(0xE2E8F0), 64)
            };
            pal.surface_subtle = blend_opaque(pal.paper, pal.surface, 128);
        }
        // 同步調整 chosen/chosen_subtle 避免過亮或過暗拉低文字對比
        let chosen_bgs = [
            pal.surface,
            pal.surface_subtle,
            pal.surface_raised,
            pal.paper,
            pal.chosen,
            pal.chosen_subtle,
            pal.neutral,
            pal.neutral_strong,
        ];
        if choose_best_text_color(&chosen_bgs).is_none() {
            pal.chosen = blend_opaque(pal.surface, seed.accent, 18);
            pal.chosen_subtle = blend_opaque(pal.surface, seed.accent, 10);
        }

        let final_text_bgs = [
            pal.surface,
            pal.surface_subtle,
            pal.surface_raised,
            pal.paper,
            pal.chosen,
            pal.chosen_subtle,
            pal.neutral,
            pal.neutral_strong,
        ];
        pal.text = choose_best_text_color(&final_text_bgs).unwrap_or(if eff_dark {
            Color::WHITE
        } else {
            Color::BLACK
        });
        pal.sub = tune_sub_color(
            pal.text,
            &[
                pal.surface,
                pal.surface_subtle,
                pal.surface_raised,
                pal.paper,
                pal.neutral,
                pal.chosen,
            ],
        );
        pal.edge = tune_edge_color(
            pal.edge,
            pal.text,
            &[
                pal.surface,
                pal.surface_subtle,
                pal.surface_raised,
                pal.paper,
                pal.chosen,
                pal.neutral,
            ],
        );

        // 調整語義狀態色（danger/ok/warn/info）使其對自定義 surface 亦必達 4.5:1
        pal.danger = tune_semantic_status(pal.danger, pal.surface, pal.danger_bg, eff_mode);
        pal.danger_hover = if eff_dark {
            blend_opaque(pal.danger, Color::WHITE, 22)
        } else {
            blend_opaque(pal.danger, Color::BLACK, 26)
        };
        pal.danger_press = blend_opaque(pal.danger, Color::BLACK, 44);
        if let Some(fg) = select_shared_foreground(pal.danger, pal.danger_hover, pal.danger_press) {
            pal.on_danger = fg;
        }
        pal.ok = tune_semantic_status(pal.ok, pal.surface, pal.ok_bg, eff_mode);
        pal.warn = tune_semantic_status(pal.warn, pal.surface, pal.warn_bg, eff_mode);
        pal.info = tune_semantic_status(pal.info, pal.surface, pal.info_bg, eff_mode);

        // 調整 accent 使其同時對 surface/surface_raised ≥ 4.5:1 且對 paper/chosen/neutral ≥ 3.0:1，且 on_accent ≥ 4.5:1
        let accent = tune_accent_color(seed.accent, eff_mode, &pal)?;
        let (hover, press) = derive_accent_states(accent, eff_mode);
        let on_accent = select_shared_foreground(accent, hover, press)
            .ok_or_else(|| BricksError::contrast("custom.auto_fg_failed"))?;

        pal.accent = accent;
        pal.accent_hover = hover;
        pal.accent_press = press;
        pal.on_accent = on_accent;
        pal.marked = tune_marked_color(accent, eff_mode, pal.chosen, pal.chosen_subtle, pal.text);
    } else {
        let (hover, press) = derive_accent_states(seed.accent, eff_mode);
        pal.accent = seed.accent;
        // 嚴格模式下若衍生 hover/press 可共享前景則提供區分態，否則回退至 seed.accent
        if let Some(fg) = select_shared_foreground(seed.accent, hover, press) {
            pal.accent_hover = hover;
            pal.accent_press = press;
            pal.on_accent = fg;
        } else {
            pal.accent_hover = seed.accent;
            pal.accent_press = seed.accent;
            pal.on_accent = auto_foreground(seed.accent, ContrastThreshold::Text)
                .ok_or_else(|| BricksError::contrast("custom.auto_fg_failed"))?;
        }
        pal.marked = match eff_mode {
            ThemeMode::Light => blend_opaque(seed.accent, Color::BLACK, 64),
            ThemeMode::Dark => blend_opaque(seed.accent, Color::WHITE, 110),
        };
    }

    pal.validate_contrast()?;
    Ok(pal)
}

const fn blend_opaque(base: Color, overlay: Color, weight_255: u16) -> Color {
    base.blend_opaque(overlay, weight_255)
}

fn min_ratio_across(fg: Color, bgs: &[Color]) -> f64 {
    let mut best = 21.0_f64;
    for &bg in bgs {
        match fg.contrast_ratio(bg) {
            Some(r) => {
                if r < best {
                    best = r;
                }
            }
            // Fail-closed：任何非不透明色彩即視為 0.0 對比，絕不假性通過
            None => return 0.0,
        }
    }
    best
}

fn choose_best_text_color(bgs: &[Color]) -> Option<Color> {
    let dark_ink = Color::hex(0x161D2B);
    let light_ink = Color::hex(0xF2F5FC);
    let d = min_ratio_across(dark_ink, bgs);
    let l = min_ratio_across(light_ink, bgs);
    if d >= l {
        if d >= 4.55 {
            Some(dark_ink)
        } else if min_ratio_across(Color::BLACK, bgs) >= 4.55 {
            Some(Color::BLACK)
        } else {
            None
        }
    } else if l >= 4.55 {
        Some(light_ink)
    } else if min_ratio_across(Color::WHITE, bgs) >= 4.55 {
        Some(Color::WHITE)
    } else {
        None
    }
}

fn tune_sub_color(text: Color, bgs: &[Color]) -> Color {
    let surface = bgs[0];
    for step in [88u16, 64, 42, 24, 0] {
        let candidate = blend_opaque(text, surface, step);
        if min_ratio_across(candidate, bgs) >= 4.6 {
            return candidate;
        }
    }
    text
}

fn tune_edge_color(initial: Color, anchor: Color, bgs: &[Color]) -> Color {
    if min_ratio_across(initial, bgs) >= 3.2 {
        return initial;
    }
    for step in 1u16..=16 {
        let candidate = blend_opaque(initial, anchor, (step * 16).min(255));
        if min_ratio_across(candidate, bgs) >= 3.2 {
            return candidate;
        }
    }
    anchor
}

fn tune_semantic_status(initial: Color, surface: Color, chip_bg: Color, mode: ThemeMode) -> Color {
    let bgs = [surface, chip_bg];
    if min_ratio_across(initial, &bgs) >= 4.55 {
        return initial;
    }
    let target = match mode {
        ThemeMode::Light => Color::hex(0x0B1020),
        ThemeMode::Dark => Color::hex(0xF5F8FF),
    };
    for step in 1u16..=24 {
        let w = ((step * 255) / 24).min(255);
        let candidate = blend_opaque(initial, target, w);
        if min_ratio_across(candidate, &bgs) >= 4.55 {
            return candidate;
        }
    }
    if min_ratio_across(Color::BLACK, &bgs) >= min_ratio_across(Color::WHITE, &bgs) {
        Color::BLACK
    } else {
        Color::WHITE
    }
}

fn select_shared_foreground(accent: Color, hover: Color, press: Color) -> Option<Color> {
    let states = [accent, hover, press];
    [Color::WHITE, Color::DEEP_INK, Color::BLACK]
        .into_iter()
        .find(|&fg| min_ratio_across(fg, &states) >= 4.5)
}

fn derive_accent_states(accent: Color, mode: ThemeMode) -> (Color, Color) {
    match mode {
        ThemeMode::Light => (
            blend_opaque(accent, Color::BLACK, 28),
            blend_opaque(accent, Color::BLACK, 54),
        ),
        ThemeMode::Dark => (
            blend_opaque(accent, Color::WHITE, 28),
            blend_opaque(accent, Color::BLACK, 26),
        ),
    }
}

fn accent_satisfies(candidate: Color, mode: ThemeMode, pal: &SemanticPalette) -> bool {
    let (hover, press) = derive_accent_states(candidate, mode);
    if select_shared_foreground(candidate, hover, press).is_none() {
        return false;
    }
    let ok_surface = min_ratio_across(candidate, &[pal.surface, pal.surface_raised]) >= 4.55;
    let ok_ui = min_ratio_across(candidate, &[pal.paper, pal.chosen, pal.neutral]) >= 3.05;
    ok_surface && ok_ui
}

fn tune_accent_color(
    seed: Color,
    mode: ThemeMode,
    pal: &SemanticPalette,
) -> Result<Color, BricksError> {
    if accent_satisfies(seed, mode, pal) {
        return Ok(seed);
    }
    // 依據表面亮度方向做有界 32 步細粒度搜尋（保留更多原始色相，零堆積 O(1)）
    let surface_lum = pal.surface.relative_luminance().unwrap_or(0.5);
    let primary_target = if surface_lum >= 0.45 {
        Color::hex(0x0B1020)
    } else {
        Color::hex(0xF5F8FF)
    };
    let secondary_target = if surface_lum >= 0.45 {
        Color::BLACK
    } else {
        Color::WHITE
    };

    for target in [primary_target, secondary_target] {
        for step in 1u16..=32 {
            let w = ((step * 255) / 32).min(255);
            let candidate = blend_opaque(seed, target, w);
            if accent_satisfies(candidate, mode, pal) {
                return Ok(candidate);
            }
        }
    }
    // 最後保證：回退至對應該模式已知安全高對比端點
    let fallback = if surface_lum >= 0.45 {
        Color::hex(0x1E3A8A)
    } else {
        Color::hex(0x93C5FD)
    };
    if accent_satisfies(fallback, mode, pal) {
        Ok(fallback)
    } else {
        Err(BricksError::contrast("custom.accent_unresolvable"))
    }
}

fn tune_marked_color(
    accent: Color,
    mode: ThemeMode,
    chosen: Color,
    subtle: Color,
    fallback_text: Color,
) -> Color {
    let target = match mode {
        ThemeMode::Light => Color::hex(0x0F172A),
        ThemeMode::Dark => Color::hex(0xF8FAFC),
    };
    let bgs = [chosen, subtle];
    if min_ratio_across(accent, &bgs) >= 4.6 {
        return accent;
    }
    for step in 1u16..=24 {
        let w = ((step * 255) / 24).min(255);
        let candidate = blend_opaque(accent, target, w);
        if min_ratio_across(candidate, &bgs) >= 4.6 {
            return candidate;
        }
    }
    choose_best_text_color(&bgs).unwrap_or(fallback_text)
}
