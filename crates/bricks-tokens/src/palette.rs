//! Rust UI Bricks（鏽磚）V8 十八套調和品牌色盤（36 組明暗、1,476 對 WCAG 2.2 驗證）與十二種材質、三種圓角、三階密度權杖。
//!
//! 8 套經典商務與工坊品牌 + V6 冰川清透／北歐原木 + 8 套風格化主題（賽博朋克、二次元、漫畫風、五大遊戲風格），
//! 所有色值與瀏覽器原型的 `bricks.css` 嚴格一對一對齊，並經自動化 41 組／盤 WCAG 2.2 對比驗證。

use core::str::FromStr;

use crate::color::{Color, ContrastThreshold};
use crate::error::BricksError;
use crate::id::EnvironmentRevision;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

impl FromStr for ThemeMode {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "light" => Ok(Self::Light),
            "dark" => Ok(Self::Dark),
            _ => Err(BricksError::format("mode.unknown")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrandPreset {
    /// 靛藍（Indigo）：現代桌面生產力。
    Blue,
    /// 陶土（Terracotta）：溫潤手作與編輯感。
    Clay,
    /// 松綠（Forest Sage）：營運儀表板與自然專注。
    Sage,
    /// 紫韻（Royal Plum）：創意與視覺工坊。
    Plum,
    /// 墨石（Obsidian Slate）：極簡工程與 IDE 風格。
    Slate,
    /// 海青（Oceanic Teal）：清澈海洋與數據儀表板。
    Teal,
    /// 緋櫻（Crimson Rose）：典雅編輯與高識別品牌。
    Rose,
    /// 琥珀（Warm Amber）：溫煦建築與金琥珀光影。
    Amber,
    /// 賽博朋克（Cyberpunk Neon）：高壓電青與霓虹洋紅的未來感控制台。
    Cyberpunk,
    /// 二次元（Anime Cel）：櫻粉晴空與賽璐璐高飽和輕快視覺。
    Anime,
    /// 漫畫風（Manga Ink）：純墨粗框、網點紙感與朱紅強調。
    Manga,
    /// 科幻戰術（Sci-Fi HUD）：雷達青與裝甲鈦灰的戰術介面。
    GameScifi,
    /// 奇幻史詩（Fantasy RPG）：羊皮紙卷軸、鎏金古銅與公會徽章。
    GameRpg,
    /// 復古像素（Retro Pixel）：8-bit 勇者藍與 CRT 街機金。
    GamePixel,
    /// 治癒休閒（Cozy Island）：清新薄荷奶油與溫柔手遊配色。
    GameCozy,
    /// 電競競技（Esports Arena）：碳纖暗黑與極光戰隊螢光綠。
    GameEsports,
    /// 冰川清透（Frost Bento）：Apple / macOS 風格冷白畫布、純白浮卡與清澈湛藍。
    Frost,
    /// 北歐原木（Nordic Craft）：溫潤石白與深松杉木的靜謐高雅質感。
    Nordic,
}

impl BrandPreset {
    pub const ALL: [Self; 18] = [
        Self::Blue,
        Self::Clay,
        Self::Sage,
        Self::Plum,
        Self::Slate,
        Self::Teal,
        Self::Rose,
        Self::Amber,
        Self::Cyberpunk,
        Self::Anime,
        Self::Manga,
        Self::GameScifi,
        Self::GameRpg,
        Self::GamePixel,
        Self::GameCozy,
        Self::GameEsports,
        Self::Frost,
        Self::Nordic,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Clay => "clay",
            Self::Sage => "sage",
            Self::Plum => "plum",
            Self::Slate => "slate",
            Self::Teal => "teal",
            Self::Rose => "rose",
            Self::Amber => "amber",
            Self::Cyberpunk => "cyberpunk",
            Self::Anime => "anime",
            Self::Manga => "manga",
            Self::GameScifi => "game-scifi",
            Self::GameRpg => "game-rpg",
            Self::GamePixel => "game-pixel",
            Self::GameCozy => "game-cozy",
            Self::GameEsports => "game-esports",
            Self::Frost => "frost",
            Self::Nordic => "nordic",
        }
    }
}

impl FromStr for BrandPreset {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "blue" => Ok(Self::Blue),
            "clay" => Ok(Self::Clay),
            "sage" => Ok(Self::Sage),
            "plum" => Ok(Self::Plum),
            "slate" => Ok(Self::Slate),
            "teal" => Ok(Self::Teal),
            "rose" => Ok(Self::Rose),
            "amber" => Ok(Self::Amber),
            "cyberpunk" => Ok(Self::Cyberpunk),
            "anime" => Ok(Self::Anime),
            "manga" => Ok(Self::Manga),
            "game-scifi" => Ok(Self::GameScifi),
            "game-rpg" => Ok(Self::GameRpg),
            "game-pixel" => Ok(Self::GamePixel),
            "game-cozy" => Ok(Self::GameCozy),
            "game-esports" => Ok(Self::GameEsports),
            "frost" => Ok(Self::Frost),
            "nordic" => Ok(Self::Nordic),
            _ => Err(BricksError::format("brand.unknown")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SurfaceStyle {
    Clean,
    Elevated,
    Flat,
    Glass,
    Outlined,
    /// 賽博霓虹發光線框與斜角掃描線。
    Neon,
    /// 二次元賽璐璐硬邊陰影與亮色高光帶。
    Cel,
    /// 漫畫粗墨外框與網點硬切位移陰影。
    Comic,
    /// 復古像素階梯邊框與零模糊硬陰影。
    Pixel,
    /// 科幻戰術 HUD 切角裝甲面板。
    Hud,
    /// 奇幻 RPG 雙層鎏金紋飾面板。
    Gilded,
    /// V6 匠藝 Bento 卡片：細緻髮絲框、大圓角與多層柔霧擴散陰影。
    Bento,
}

impl SurfaceStyle {
    /// <summary>卡片的最終圓角。像素與漫畫沿用固定輪廓，Bento 至少保留 16 點圓角。</summary>
    pub const fn card_radius(self, radius: RadiusTokens) -> u16 {
        match self {
            Self::Pixel => 0,
            Self::Comic => 4,
            Self::Bento if radius.lg < 16 => 16,
            _ => radius.lg,
        }
    }

    pub const ALL: [Self; 12] = [
        Self::Clean,
        Self::Elevated,
        Self::Flat,
        Self::Glass,
        Self::Outlined,
        Self::Neon,
        Self::Cel,
        Self::Comic,
        Self::Pixel,
        Self::Hud,
        Self::Gilded,
        Self::Bento,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Elevated => "elevated",
            Self::Flat => "flat",
            Self::Glass => "glass",
            Self::Outlined => "outlined",
            Self::Neon => "neon",
            Self::Cel => "cel",
            Self::Comic => "comic",
            Self::Pixel => "pixel",
            Self::Hud => "hud",
            Self::Gilded => "gilded",
            Self::Bento => "bento",
        }
    }
}

impl FromStr for SurfaceStyle {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "clean" => Ok(Self::Clean),
            "elevated" => Ok(Self::Elevated),
            "flat" => Ok(Self::Flat),
            "glass" => Ok(Self::Glass),
            "outlined" => Ok(Self::Outlined),
            "neon" => Ok(Self::Neon),
            "cel" => Ok(Self::Cel),
            "comic" => Ok(Self::Comic),
            "pixel" => Ok(Self::Pixel),
            "hud" => Ok(Self::Hud),
            "gilded" => Ok(Self::Gilded),
            "bento" => Ok(Self::Bento),
            _ => Err(BricksError::format("surface.unknown")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RadiusScale {
    Sharp,
    Rounded,
    Soft,
}

impl RadiusScale {
    pub const ALL: [Self; 3] = [Self::Sharp, Self::Rounded, Self::Soft];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sharp => "sharp",
            Self::Rounded => "rounded",
            Self::Soft => "soft",
        }
    }
}

impl FromStr for RadiusScale {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "sharp" => Ok(Self::Sharp),
            "rounded" => Ok(Self::Rounded),
            "soft" => Ok(Self::Soft),
            _ => Err(BricksError::format("radius.unknown")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Density {
    Comfortable,
    Normal,
    Compact,
}

impl Density {
    pub const ALL: [Self; 3] = [Self::Comfortable, Self::Normal, Self::Compact];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Comfortable => "comfortable",
            Self::Normal => "normal",
            Self::Compact => "compact",
        }
    }
}

impl FromStr for Density {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "comfortable" => Ok(Self::Comfortable),
            "normal" => Ok(Self::Normal),
            "compact" => Ok(Self::Compact),
            _ => Err(BricksError::format("density.unknown")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    Ltr,
    Rtl,
}

impl Direction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ltr => "ltr",
            Self::Rtl => "rtl",
        }
    }

    pub const fn is_rtl(self) -> bool {
        matches!(self, Self::Rtl)
    }
}

impl FromStr for Direction {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "ltr" => Ok(Self::Ltr),
            "rtl" => Ok(Self::Rtl),
            _ => Err(BricksError::format("direction.unknown")),
        }
    }
}

/// <summary>跨元件統一語義色調（按鈕、徽章、提示橫幅、通知與進度條共用）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SemanticTone {
    Neutral,
    Accent,
    Info,
    Success,
    Warning,
    Danger,
}

impl SemanticTone {
    pub const ALL: [Self; 6] = [
        Self::Neutral,
        Self::Accent,
        Self::Info,
        Self::Success,
        Self::Warning,
        Self::Danger,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Accent => "accent",
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Danger => "danger",
        }
    }
}

impl FromStr for SemanticTone {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "neutral" => Ok(Self::Neutral),
            "accent" => Ok(Self::Accent),
            "info" => Ok(Self::Info),
            "success" => Ok(Self::Success),
            "warning" => Ok(Self::Warning),
            "danger" => Ok(Self::Danger),
            _ => Err(BricksError::format("tone.unknown")),
        }
    }
}

/// <summary>帶環境版次的執行期外觀輸入，不寫入主題快照雜湊（INV-24）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppearanceInput {
    pub revision: EnvironmentRevision,
    pub mode: ThemeMode,
    pub high_contrast: bool,
    pub forced_colors: bool,
    pub reduced_motion: bool,
    pub scale_percent: u16,
    pub direction: Direction,
}

impl AppearanceInput {
    pub const fn default_light(revision: EnvironmentRevision) -> Self {
        Self {
            revision,
            mode: ThemeMode::Light,
            high_contrast: false,
            forced_colors: false,
            reduced_motion: false,
            scale_percent: 100,
            direction: Direction::Ltr,
        }
    }

    /// 夾緊至安全字體／介面縮放區間（50%..=400%），防止 0 或極端值導致除以零或溢位。
    pub const fn normalized_scale_percent(&self) -> u16 {
        if self.scale_percent < 50 {
            50
        } else if self.scale_percent > 400 {
            400
        } else {
            self.scale_percent
        }
    }

    /// 判斷與另一外觀輸入相比是否改變視覺呈現（供 `ThemePublisher` 決定是否需發新發布，TH-27）。
    pub const fn visual_presentation_differs(&self, other: &Self) -> bool {
        (self.mode as u8) != (other.mode as u8)
            || self.high_contrast != other.high_contrast
            || self.forced_colors != other.forced_colors
            || self.reduced_motion != other.reduced_motion
            || self.normalized_scale_percent() != other.normalized_scale_percent()
            || (self.direction as u8) != (other.direction as u8)
    }
}

/// <summary>圓角邏輯單位度量（不依賴浮點數）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadiusTokens {
    pub sm: u16,
    pub md: u16,
    pub lg: u16,
}

impl RadiusTokens {
    pub const fn for_scale(scale: RadiusScale) -> Self {
        match scale {
            RadiusScale::Sharp => Self {
                sm: 3,
                md: 4,
                lg: 6,
            },
            RadiusScale::Rounded => Self {
                sm: 6,
                md: 9,
                lg: 14,
            },
            RadiusScale::Soft => Self {
                sm: 10,
                md: 14,
                lg: 20,
            },
        }
    }
}

/// <summary>密度與間距邏輯單位度量（4 邏輯單位階梯）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpacingTokens {
    pub pad: u16,
    pub gap: u16,
    pub section: u16,
    pub min_tap: u16,
    pub coarse_tap: u16,
}

impl SpacingTokens {
    pub const fn for_density(density: Density) -> Self {
        match density {
            Density::Comfortable => Self {
                pad: 28,
                gap: 20,
                section: 36,
                min_tap: 40,
                coarse_tap: 44,
            },
            Density::Normal => Self {
                pad: 24,
                gap: 16,
                section: 32,
                min_tap: 36,
                coarse_tap: 44,
            },
            Density::Compact => Self {
                pad: 16,
                gap: 12,
                section: 24,
                min_tap: 34,
                coarse_tap: 44,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TypographyRole {
    PageTitle,
    SectionTitle,
    CardTitle,
    Body,
    Caption,
    Badge,
}

impl TypographyRole {
    pub const ALL: [Self; 6] = [
        Self::PageTitle,
        Self::SectionTitle,
        Self::CardTitle,
        Self::Body,
        Self::Caption,
        Self::Badge,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PageTitle => "page-title",
            Self::SectionTitle => "section-title",
            Self::CardTitle => "card-title",
            Self::Body => "body",
            Self::Caption => "caption",
            Self::Badge => "badge",
        }
    }
}

impl FromStr for TypographyRole {
    type Err = BricksError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "page-title" => Ok(Self::PageTitle),
            "section-title" => Ok(Self::SectionTitle),
            "card-title" => Ok(Self::CardTitle),
            "body" => Ok(Self::Body),
            "caption" => Ok(Self::Caption),
            "badge" => Ok(Self::Badge),
            _ => Err(BricksError::format("typography.unknown")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TypographySpec {
    pub size_px: u16,
    pub line_height_px: u16,
    pub weight: u16,
    pub tabular_nums: bool,
}

impl TypographySpec {
    pub const fn for_role(role: TypographyRole) -> Self {
        match role {
            TypographyRole::PageTitle => Self {
                size_px: 27,
                line_height_px: 35,
                weight: 700,
                tabular_nums: false,
            },
            TypographyRole::SectionTitle => Self {
                size_px: 18,
                line_height_px: 26,
                weight: 660,
                tabular_nums: false,
            },
            TypographyRole::CardTitle => Self {
                size_px: 15,
                line_height_px: 22,
                weight: 630,
                tabular_nums: false,
            },
            TypographyRole::Body => Self {
                size_px: 14,
                line_height_px: 22,
                weight: 400,
                tabular_nums: false,
            },
            TypographyRole::Caption => Self {
                size_px: 13,
                line_height_px: 20,
                weight: 500,
                tabular_nums: true,
            },
            TypographyRole::Badge => Self {
                size_px: 12,
                line_height_px: 18,
                weight: 580,
                tabular_nums: true,
            },
        }
    }
}

/// <summary>完整語義色盤（Copy 固定佈局，熱路徑零配置）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SemanticPalette {
    pub paper: Color,
    pub surface: Color,
    pub surface_subtle: Color,
    pub surface_raised: Color,
    pub text: Color,
    pub sub: Color,
    pub line: Color,
    pub line_strong: Color,
    pub edge: Color,
    pub neutral: Color,
    pub neutral_strong: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_press: Color,
    pub on_accent: Color,
    pub chosen: Color,
    pub chosen_subtle: Color,
    pub marked: Color,
    pub danger: Color,
    pub danger_hover: Color,
    pub danger_press: Color,
    pub danger_bg: Color,
    pub on_danger: Color,
    pub ok: Color,
    pub ok_bg: Color,
    pub warn: Color,
    pub warn_bg: Color,
    pub info: Color,
    pub info_bg: Color,
}

impl SemanticPalette {
    /// 取得 16 品牌 × 2 明暗（32 組）的任一內建完整語義色盤。
    pub const fn preset(brand: BrandPreset, mode: ThemeMode) -> Self {
        match (brand, mode) {
            (BrandPreset::Blue, ThemeMode::Light) => Self {
                paper: Color::hex(0xF3F6FB),
                surface: Color::hex(0xFFFFFF),
                surface_subtle: Color::hex(0xF7F9FD),
                surface_raised: Color::hex(0xFFFFFF),
                text: Color::hex(0x182030),
                sub: Color::hex(0x4A5970),
                line: Color::hex(0xDCE3EE),
                line_strong: Color::hex(0xC2CDDF),
                edge: Color::hex(0x68768E),
                neutral: Color::hex(0xEDF1F7),
                neutral_strong: Color::hex(0xDFE5F0),
                accent: Color::hex(0x3154B8),
                accent_hover: Color::hex(0x2847A1),
                accent_press: Color::hex(0x1F3B8C),
                on_accent: Color::hex(0xFFFFFF),
                chosen: Color::hex(0xE8EEFF),
                chosen_subtle: Color::hex(0xF2F5FF),
                marked: Color::hex(0x203B88),
                danger: Color::hex(0xA32236),
                danger_hover: Color::hex(0x8C1B2C),
                danger_press: Color::hex(0x741422),
                danger_bg: Color::hex(0xFCE8EC),
                on_danger: Color::hex(0xFFFFFF),
                ok: Color::hex(0x146247),
                ok_bg: Color::hex(0xE5F5EE),
                warn: Color::hex(0x71440A),
                warn_bg: Color::hex(0xFFF1D6),
                info: Color::hex(0x1C4F96),
                info_bg: Color::hex(0xE8F2FF),
            },
            (BrandPreset::Blue, ThemeMode::Dark) => Self {
                paper: Color::hex(0x11151D),
                surface: Color::hex(0x1A212D),
                surface_subtle: Color::hex(0x151B25),
                surface_raised: Color::hex(0x222B3A),
                text: Color::hex(0xF0F3FA),
                sub: Color::hex(0xB0BDD1),
                line: Color::hex(0x2E3849),
                line_strong: Color::hex(0x425066),
                edge: Color::hex(0x8694AE),
                neutral: Color::hex(0x262F3E),
                neutral_strong: Color::hex(0x323E52),
                accent: Color::hex(0xA8B9FF),
                accent_hover: Color::hex(0xBDC9FF),
                accent_press: Color::hex(0x93A6F3),
                on_accent: Color::hex(0x151E39),
                chosen: Color::hex(0x29365B),
                chosen_subtle: Color::hex(0x1E2845),
                marked: Color::hex(0xDCE4FF),
                danger: Color::hex(0xFFADB9),
                danger_hover: Color::hex(0xFFC2CB),
                danger_press: Color::hex(0xF493A4),
                danger_bg: Color::hex(0x48242D),
                on_danger: Color::hex(0x281218),
                ok: Color::hex(0xA3E4CB),
                ok_bg: Color::hex(0x1D3B33),
                warn: Color::hex(0xFFD184),
                warn_bg: Color::hex(0x442F16),
                info: Color::hex(0xA9CBFF),
                info_bg: Color::hex(0x213753),
            },
            (BrandPreset::Clay, ThemeMode::Light) => Self {
                paper: Color::hex(0xF7F4F0),
                surface_subtle: Color::hex(0xFAF7F3),
                line: Color::hex(0xE5DDD5),
                line_strong: Color::hex(0xCFC3B8),
                edge: Color::hex(0x796B61),
                neutral: Color::hex(0xF1EBE4),
                neutral_strong: Color::hex(0xE4DBD1),
                accent: Color::hex(0x9C4B27),
                accent_hover: Color::hex(0x863D1C),
                accent_press: Color::hex(0x702F14),
                chosen: Color::hex(0xF9EAE1),
                chosen_subtle: Color::hex(0xFDF5F0),
                marked: Color::hex(0x763317),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::Clay, ThemeMode::Dark) => Self {
                paper: Color::hex(0x161312),
                surface: Color::hex(0x211C1A),
                surface_subtle: Color::hex(0x1B1715),
                surface_raised: Color::hex(0x2A2421),
                line: Color::hex(0x3B322D),
                line_strong: Color::hex(0x51453E),
                edge: Color::hex(0x988B83),
                neutral: Color::hex(0x2D2623),
                neutral_strong: Color::hex(0x3B322E),
                accent: Color::hex(0xFFB996),
                accent_hover: Color::hex(0xFFCAA9),
                accent_press: Color::hex(0xEAA47F),
                on_accent: Color::hex(0x291A13),
                chosen: Color::hex(0x463127),
                chosen_subtle: Color::hex(0x34241D),
                marked: Color::hex(0xFFE0CD),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::Sage, ThemeMode::Light) => Self {
                paper: Color::hex(0xF2F7F4),
                surface_subtle: Color::hex(0xF6FAF7),
                line: Color::hex(0xD6E4DC),
                line_strong: Color::hex(0xB9CEC2),
                edge: Color::hex(0x5D776B),
                neutral: Color::hex(0xE8F1EC),
                neutral_strong: Color::hex(0xD9E7DF),
                accent: Color::hex(0x1A6B4F),
                accent_hover: Color::hex(0x145941),
                accent_press: Color::hex(0x0F4734),
                chosen: Color::hex(0xE1F4EC),
                chosen_subtle: Color::hex(0xEEF9F4),
                marked: Color::hex(0x104E38),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::Sage, ThemeMode::Dark) => Self {
                paper: Color::hex(0x101715),
                surface: Color::hex(0x18231F),
                surface_subtle: Color::hex(0x141D1A),
                surface_raised: Color::hex(0x202E29),
                line: Color::hex(0x2D3E37),
                line_strong: Color::hex(0x3F554C),
                edge: Color::hex(0x809B90),
                neutral: Color::hex(0x22302B),
                neutral_strong: Color::hex(0x2D4039),
                accent: Color::hex(0x8AE0BD),
                accent_hover: Color::hex(0xA3EBD0),
                accent_press: Color::hex(0x70CFAB),
                on_accent: Color::hex(0x0F261E),
                chosen: Color::hex(0x1F3E34),
                chosen_subtle: Color::hex(0x183028),
                marked: Color::hex(0xCCF5E4),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::Plum, ThemeMode::Light) => Self {
                paper: Color::hex(0xF6F4FA),
                surface_subtle: Color::hex(0xFAF8FD),
                line: Color::hex(0xE2DCED),
                line_strong: Color::hex(0xCBC1DD),
                edge: Color::hex(0x6F6685),
                neutral: Color::hex(0xEFEAF6),
                neutral_strong: Color::hex(0xE3DBED),
                accent: Color::hex(0x6B3FA0),
                accent_hover: Color::hex(0x59328A),
                accent_press: Color::hex(0x482773),
                chosen: Color::hex(0xF0E8FB),
                chosen_subtle: Color::hex(0xF7F3FD),
                marked: Color::hex(0x4D297A),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::Plum, ThemeMode::Dark) => Self {
                paper: Color::hex(0x14121B),
                surface: Color::hex(0x1E1A28),
                surface_subtle: Color::hex(0x181521),
                surface_raised: Color::hex(0x272234),
                line: Color::hex(0x362F47),
                line_strong: Color::hex(0x4B4261),
                edge: Color::hex(0x9188A8),
                neutral: Color::hex(0x292436),
                neutral_strong: Color::hex(0x362F47),
                accent: Color::hex(0xD2B3FF),
                accent_hover: Color::hex(0xDFC8FF),
                accent_press: Color::hex(0xBF99F8),
                on_accent: Color::hex(0x231438),
                chosen: Color::hex(0x382A54),
                chosen_subtle: Color::hex(0x2B2042),
                marked: Color::hex(0xECE0FF),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::Slate, ThemeMode::Light) => Self {
                paper: Color::hex(0xF4F5F6),
                surface_subtle: Color::hex(0xF8F9FA),
                line: Color::hex(0xDFE2E6),
                line_strong: Color::hex(0xC5CBD3),
                edge: Color::hex(0x646C78),
                neutral: Color::hex(0xECEEF1),
                neutral_strong: Color::hex(0xDFE2E7),
                accent: Color::hex(0x232A36),
                accent_hover: Color::hex(0x161B24),
                accent_press: Color::hex(0x0D1016),
                chosen: Color::hex(0xE6E9EF),
                chosen_subtle: Color::hex(0xF1F3F6),
                marked: Color::hex(0x161C26),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::Slate, ThemeMode::Dark) => Self {
                paper: Color::hex(0x101215),
                surface: Color::hex(0x191C21),
                surface_subtle: Color::hex(0x14171B),
                surface_raised: Color::hex(0x22262D),
                line: Color::hex(0x2D323B),
                line_strong: Color::hex(0x424956),
                edge: Color::hex(0x8B93A1),
                neutral: Color::hex(0x242830),
                neutral_strong: Color::hex(0x313742),
                accent: Color::hex(0xE2E8F0),
                accent_hover: Color::hex(0xF1F5F9),
                accent_press: Color::hex(0xCBD5E1),
                on_accent: Color::hex(0x111419),
                chosen: Color::hex(0x2C323D),
                chosen_subtle: Color::hex(0x21262E),
                marked: Color::hex(0xF1F5F9),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::Teal, ThemeMode::Light) => Self {
                paper: Color::hex(0xF1F8F9),
                surface_subtle: Color::hex(0xF6FBFB),
                line: Color::hex(0xD3E5E8),
                line_strong: Color::hex(0xB4D1D6),
                edge: Color::hex(0x52757C),
                neutral: Color::hex(0xE6F2F4),
                neutral_strong: Color::hex(0xD5E8EB),
                accent: Color::hex(0x0E6B74),
                accent_hover: Color::hex(0x0A5860),
                accent_press: Color::hex(0x07464D),
                chosen: Color::hex(0xDDF3F6),
                chosen_subtle: Color::hex(0xEDF9FA),
                marked: Color::hex(0x094C53),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::Teal, ThemeMode::Dark) => Self {
                paper: Color::hex(0x0F1719),
                surface: Color::hex(0x162226),
                surface_subtle: Color::hex(0x121C1F),
                surface_raised: Color::hex(0x1E2D32),
                line: Color::hex(0x2A3D43),
                line_strong: Color::hex(0x3C555D),
                edge: Color::hex(0x7A9CA5),
                neutral: Color::hex(0x1F2F34),
                neutral_strong: Color::hex(0x2A3F46),
                accent: Color::hex(0x7CE0E8),
                accent_hover: Color::hex(0x98EAF0),
                accent_press: Color::hex(0x61CFD8),
                on_accent: Color::hex(0x0B2327),
                chosen: Color::hex(0x1B3B42),
                chosen_subtle: Color::hex(0x152E34),
                marked: Color::hex(0xC9F6FA),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::Rose, ThemeMode::Light) => Self {
                paper: Color::hex(0xFAF3F6),
                surface_subtle: Color::hex(0xFCF8FA),
                line: Color::hex(0xEADAE1),
                line_strong: Color::hex(0xD6BDC8),
                edge: Color::hex(0x806370),
                neutral: Color::hex(0xF4E8EE),
                neutral_strong: Color::hex(0xEAD8E1),
                accent: Color::hex(0xA62958),
                accent_hover: Color::hex(0x8E2049),
                accent_press: Color::hex(0x75183B),
                chosen: Color::hex(0xFCE6EF),
                chosen_subtle: Color::hex(0xFEF2F7),
                marked: Color::hex(0x7A1B3E),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::Rose, ThemeMode::Dark) => Self {
                paper: Color::hex(0x181115),
                surface: Color::hex(0x241920),
                surface_subtle: Color::hex(0x1D151A),
                surface_raised: Color::hex(0x2E2029),
                line: Color::hex(0x412E3A),
                line_strong: Color::hex(0x5A4050),
                edge: Color::hex(0xA38697),
                neutral: Color::hex(0x31232C),
                neutral_strong: Color::hex(0x412F3B),
                accent: Color::hex(0xFFABC9),
                accent_hover: Color::hex(0xFFC2D7),
                accent_press: Color::hex(0xF092B4),
                on_accent: Color::hex(0x310F1D),
                chosen: Color::hex(0x4A2637),
                chosen_subtle: Color::hex(0x371D29),
                marked: Color::hex(0xFFDFE9),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::Amber, ThemeMode::Light) => Self {
                paper: Color::hex(0xF9F6F0),
                surface_subtle: Color::hex(0xFCF9F4),
                line: Color::hex(0xE8DFCF),
                line_strong: Color::hex(0xD2C4AB),
                edge: Color::hex(0x7A6D57),
                neutral: Color::hex(0xF2ECE0),
                neutral_strong: Color::hex(0xE6DCCB),
                accent: Color::hex(0x8C500B),
                accent_hover: Color::hex(0x754207),
                accent_press: Color::hex(0x5E3404),
                chosen: Color::hex(0xFBEEDB),
                chosen_subtle: Color::hex(0xFDF6EC),
                marked: Color::hex(0x663906),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::Amber, ThemeMode::Dark) => Self {
                paper: Color::hex(0x16140F),
                surface: Color::hex(0x211D16),
                surface_subtle: Color::hex(0x1B1812),
                surface_raised: Color::hex(0x2B261D),
                line: Color::hex(0x3D3629),
                line_strong: Color::hex(0x544A38),
                edge: Color::hex(0x9C907A),
                neutral: Color::hex(0x2E291F),
                neutral_strong: Color::hex(0x3E3729),
                accent: Color::hex(0xF6C67A),
                accent_hover: Color::hex(0xFAD59A),
                accent_press: Color::hex(0xE5B261),
                on_accent: Color::hex(0x291D09),
                chosen: Color::hex(0x45351D),
                chosen_subtle: Color::hex(0x332716),
                marked: Color::hex(0xFCE8C5),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::Cyberpunk, ThemeMode::Light) => Self {
                paper: Color::hex(0xEEF7FA),
                surface_subtle: Color::hex(0xF5FBFD),
                line: Color::hex(0xCBE3EC),
                line_strong: Color::hex(0xA6CEDD),
                edge: Color::hex(0x4B6B7A),
                neutral: Color::hex(0xE0F0F6),
                neutral_strong: Color::hex(0xCBE4EE),
                accent: Color::hex(0x00677A),
                accent_hover: Color::hex(0x005464),
                accent_press: Color::hex(0x004350),
                on_accent: Color::hex(0xFFFFFF),
                chosen: Color::hex(0xD7F3FA),
                chosen_subtle: Color::hex(0xEBF9FD),
                marked: Color::hex(0x004B59),
                danger: Color::hex(0xB3125A),
                danger_hover: Color::hex(0x960E4B),
                danger_press: Color::hex(0x7A0A3C),
                danger_bg: Color::hex(0xFCE5F0),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::Cyberpunk, ThemeMode::Dark) => Self {
                paper: Color::hex(0x0A0B14),
                surface: Color::hex(0x121426),
                surface_subtle: Color::hex(0x0E101E),
                surface_raised: Color::hex(0x1A1E36),
                text: Color::hex(0xF0F6FF),
                sub: Color::hex(0xA8B7D8),
                line: Color::hex(0x283052),
                line_strong: Color::hex(0x3C4878),
                edge: Color::hex(0x7A8FC2),
                neutral: Color::hex(0x1B203B),
                neutral_strong: Color::hex(0x262D52),
                accent: Color::hex(0x4BF2FF),
                accent_hover: Color::hex(0x7CF6FF),
                accent_press: Color::hex(0x1EE0F0),
                on_accent: Color::hex(0x061A20),
                chosen: Color::hex(0x133447),
                chosen_subtle: Color::hex(0x0E2736),
                marked: Color::hex(0xB8FAFF),
                danger: Color::hex(0xFF8CC4),
                danger_hover: Color::hex(0xFFA6D2),
                danger_press: Color::hex(0xF56DB0),
                danger_bg: Color::hex(0x471632),
                on_danger: Color::hex(0x29071A),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::Anime, ThemeMode::Light) => Self {
                paper: Color::hex(0xF4F6FF),
                surface_subtle: Color::hex(0xFAF9FF),
                line: Color::hex(0xDFDCF2),
                line_strong: Color::hex(0xC6C0E4),
                edge: Color::hex(0x6B6588),
                neutral: Color::hex(0xEFEBF9),
                neutral_strong: Color::hex(0xE2DCF5),
                accent: Color::hex(0xBA246E),
                accent_hover: Color::hex(0x9E1C5D),
                accent_press: Color::hex(0x82144B),
                on_accent: Color::hex(0xFFFFFF),
                chosen: Color::hex(0xFFE6F3),
                chosen_subtle: Color::hex(0xFFF2F9),
                marked: Color::hex(0x84154C),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::Anime, ThemeMode::Dark) => Self {
                paper: Color::hex(0x101024),
                surface: Color::hex(0x191936),
                surface_subtle: Color::hex(0x14142C),
                surface_raised: Color::hex(0x222248),
                text: Color::hex(0xF4F4FF),
                sub: Color::hex(0xB6B8DC),
                line: Color::hex(0x30325E),
                line_strong: Color::hex(0x464982),
                edge: Color::hex(0x8A8EC4),
                neutral: Color::hex(0x24264A),
                neutral_strong: Color::hex(0x323564),
                accent: Color::hex(0xFF9CD0),
                accent_hover: Color::hex(0xFFB5DC),
                accent_press: Color::hex(0xF080BC),
                on_accent: Color::hex(0x2E081E),
                chosen: Color::hex(0x422146),
                chosen_subtle: Color::hex(0x311836),
                marked: Color::hex(0xFFD9EE),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::Manga, ThemeMode::Light) => Self {
                paper: Color::hex(0xF7F6F2),
                surface: Color::hex(0xFFFFFF),
                surface_subtle: Color::hex(0xFAF9F6),
                surface_raised: Color::hex(0xFFFFFF),
                text: Color::hex(0x111111),
                sub: Color::hex(0x474747),
                line: Color::hex(0xD4D2CC),
                line_strong: Color::hex(0x8A8882),
                edge: Color::hex(0x525252),
                neutral: Color::hex(0xECEAE4),
                neutral_strong: Color::hex(0xDDDAD2),
                accent: Color::hex(0x141414),
                accent_hover: Color::hex(0x2B2B2B),
                accent_press: Color::hex(0x000000),
                on_accent: Color::hex(0xFFFFFF),
                chosen: Color::hex(0xE8E6E0),
                chosen_subtle: Color::hex(0xF2F0EB),
                marked: Color::hex(0x111111),
                danger: Color::hex(0xB31922),
                danger_hover: Color::hex(0x96121A),
                danger_press: Color::hex(0x7A0C13),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::Manga, ThemeMode::Dark) => Self {
                paper: Color::hex(0x0D0D0F),
                surface: Color::hex(0x17171A),
                surface_subtle: Color::hex(0x121215),
                surface_raised: Color::hex(0x222226),
                text: Color::hex(0xF7F7F5),
                sub: Color::hex(0xB8B8B4),
                line: Color::hex(0x333338),
                line_strong: Color::hex(0x525259),
                edge: Color::hex(0x94949C),
                neutral: Color::hex(0x25252A),
                neutral_strong: Color::hex(0x35353C),
                accent: Color::hex(0xF5F5F0),
                accent_hover: Color::hex(0xFFFFFF),
                accent_press: Color::hex(0xD9D9D2),
                on_accent: Color::hex(0x111111),
                chosen: Color::hex(0x2F2F36),
                chosen_subtle: Color::hex(0x232329),
                marked: Color::hex(0xFFFFFF),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::GameScifi, ThemeMode::Light) => Self {
                paper: Color::hex(0xEEF3F6),
                surface_subtle: Color::hex(0xF5F8FA),
                line: Color::hex(0xCFDCE3),
                line_strong: Color::hex(0xAEC3CF),
                edge: Color::hex(0x526C7A),
                neutral: Color::hex(0xE2ECF1),
                neutral_strong: Color::hex(0xD0DFE7),
                accent: Color::hex(0x0B618C),
                accent_hover: Color::hex(0x084F73),
                accent_press: Color::hex(0x063E5B),
                on_accent: Color::hex(0xFFFFFF),
                chosen: Color::hex(0xDCF0FA),
                chosen_subtle: Color::hex(0xEDF7FC),
                marked: Color::hex(0x064463),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::GameScifi, ThemeMode::Dark) => Self {
                paper: Color::hex(0x0A1016),
                surface: Color::hex(0x111B24),
                surface_subtle: Color::hex(0x0D151D),
                surface_raised: Color::hex(0x182633),
                text: Color::hex(0xEBF6FF),
                sub: Color::hex(0x9BBAD0),
                line: Color::hex(0x233747),
                line_strong: Color::hex(0x345066),
                edge: Color::hex(0x7398B3),
                neutral: Color::hex(0x1A2936),
                neutral_strong: Color::hex(0x24384A),
                accent: Color::hex(0x6ED9FF),
                accent_hover: Color::hex(0x91E3FF),
                accent_press: Color::hex(0x4CC9F5),
                on_accent: Color::hex(0x061E29),
                chosen: Color::hex(0x13354A),
                chosen_subtle: Color::hex(0x0E2738),
                marked: Color::hex(0xC4EEFF),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::GameRpg, ThemeMode::Light) => Self {
                paper: Color::hex(0xF8F2E6),
                surface: Color::hex(0xFFFDF8),
                surface_subtle: Color::hex(0xFBF6EC),
                surface_raised: Color::hex(0xFFFDF8),
                text: Color::hex(0x241B12),
                sub: Color::hex(0x5C4B38),
                line: Color::hex(0xE2D4BC),
                line_strong: Color::hex(0xC7B290),
                edge: Color::hex(0x7A6548),
                neutral: Color::hex(0xEFE5D3),
                neutral_strong: Color::hex(0xE2D3BA),
                accent: Color::hex(0x8C4E0E),
                accent_hover: Color::hex(0x753F0A),
                accent_press: Color::hex(0x5E3107),
                on_accent: Color::hex(0xFFFFFF),
                chosen: Color::hex(0xF7E8CC),
                chosen_subtle: Color::hex(0xFBF2E1),
                marked: Color::hex(0x633508),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::GameRpg, ThemeMode::Dark) => Self {
                paper: Color::hex(0x14100C),
                surface: Color::hex(0x201A13),
                surface_subtle: Color::hex(0x19140F),
                surface_raised: Color::hex(0x2B2219),
                text: Color::hex(0xFAF2E4),
                sub: Color::hex(0xC7B59B),
                line: Color::hex(0x3E3224),
                line_strong: Color::hex(0x594834),
                edge: Color::hex(0xA68F6F),
                neutral: Color::hex(0x2D241B),
                neutral_strong: Color::hex(0x3E3225),
                accent: Color::hex(0xF5C45E),
                accent_hover: Color::hex(0xFAD27D),
                accent_press: Color::hex(0xE0AF48),
                on_accent: Color::hex(0x261A05),
                chosen: Color::hex(0x423117),
                chosen_subtle: Color::hex(0x322411),
                marked: Color::hex(0xFCE6B6),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::GamePixel, ThemeMode::Light) => Self {
                paper: Color::hex(0xF0F2F8),
                surface_subtle: Color::hex(0xF6F8FC),
                line: Color::hex(0xD0D7E8),
                line_strong: Color::hex(0xAEBAD6),
                edge: Color::hex(0x5A6685),
                neutral: Color::hex(0xE4E9F5),
                neutral_strong: Color::hex(0xD3DCF0),
                accent: Color::hex(0x2844C7),
                accent_hover: Color::hex(0x1E36AD),
                accent_press: Color::hex(0x16298F),
                on_accent: Color::hex(0xFFFFFF),
                chosen: Color::hex(0xE0E8FF),
                chosen_subtle: Color::hex(0xEEF2FF),
                marked: Color::hex(0x1A2E94),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::GamePixel, ThemeMode::Dark) => Self {
                paper: Color::hex(0x0D0E1C),
                surface: Color::hex(0x161830),
                surface_subtle: Color::hex(0x111326),
                surface_raised: Color::hex(0x202344),
                text: Color::hex(0xF2F4FF),
                sub: Color::hex(0xB2B8E0),
                line: Color::hex(0x2D3260),
                line_strong: Color::hex(0x434A8A),
                edge: Color::hex(0x858EC7),
                neutral: Color::hex(0x222548),
                neutral_strong: Color::hex(0x2F3463),
                accent: Color::hex(0xFFE047),
                accent_hover: Color::hex(0xFFEA75),
                accent_press: Color::hex(0xE8C82E),
                on_accent: Color::hex(0x1E1803),
                chosen: Color::hex(0x3D3616),
                chosen_subtle: Color::hex(0x2C2710),
                marked: Color::hex(0xFFF3B0),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::GameCozy, ThemeMode::Light) => Self {
                paper: Color::hex(0xF3FAF6),
                surface_subtle: Color::hex(0xF7FCF9),
                line: Color::hex(0xD3E9DD),
                line_strong: Color::hex(0xB2D6C3),
                edge: Color::hex(0x547867),
                neutral: Color::hex(0xE6F4EC),
                neutral_strong: Color::hex(0xD4EBDE),
                accent: Color::hex(0x1E7358),
                accent_hover: Color::hex(0x175E47),
                accent_press: Color::hex(0x114B38),
                on_accent: Color::hex(0xFFFFFF),
                chosen: Color::hex(0xDDF5EB),
                chosen_subtle: Color::hex(0xECFBF4),
                marked: Color::hex(0x12523D),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::GameCozy, ThemeMode::Dark) => Self {
                paper: Color::hex(0x111916),
                surface: Color::hex(0x1A2622),
                surface_subtle: Color::hex(0x151F1C),
                surface_raised: Color::hex(0x23332D),
                text: Color::hex(0xF0FAF5),
                sub: Color::hex(0xA8C9BA),
                line: Color::hex(0x2E443C),
                line_strong: Color::hex(0x426055),
                edge: Color::hex(0x7FA697),
                neutral: Color::hex(0x24342E),
                neutral_strong: Color::hex(0x31463E),
                accent: Color::hex(0x8CE8C3),
                accent_hover: Color::hex(0xA6F0D2),
                accent_press: Color::hex(0x72D6AE),
                on_accent: Color::hex(0x0C261D),
                chosen: Color::hex(0x1F4236),
                chosen_subtle: Color::hex(0x183329),
                marked: Color::hex(0xD0FAE8),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::GameEsports, ThemeMode::Light) => Self {
                paper: Color::hex(0xF3F5F4),
                surface_subtle: Color::hex(0xF8FAF9),
                line: Color::hex(0xD4DDD8),
                line_strong: Color::hex(0xB6C4BC),
                edge: Color::hex(0x576E62),
                neutral: Color::hex(0xE6ECE8),
                neutral_strong: Color::hex(0xD6E0DA),
                accent: Color::hex(0x0C6E3B),
                accent_hover: Color::hex(0x08592F),
                accent_press: Color::hex(0x064725),
                on_accent: Color::hex(0xFFFFFF),
                chosen: Color::hex(0xDCF5E7),
                chosen_subtle: Color::hex(0xEDFBF3),
                marked: Color::hex(0x074D29),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::GameEsports, ThemeMode::Dark) => Self {
                paper: Color::hex(0x0B0E0E),
                surface: Color::hex(0x141A1A),
                surface_subtle: Color::hex(0x101414),
                surface_raised: Color::hex(0x1D2626),
                text: Color::hex(0xF0FAF6),
                sub: Color::hex(0xA3BDB5),
                line: Color::hex(0x293836),
                line_strong: Color::hex(0x3C524F),
                edge: Color::hex(0x7A9993),
                neutral: Color::hex(0x1F2928),
                neutral_strong: Color::hex(0x2B3A38),
                accent: Color::hex(0x5FF59E),
                accent_hover: Color::hex(0x85F9B5),
                accent_press: Color::hex(0x3EE082),
                on_accent: Color::hex(0x062413),
                chosen: Color::hex(0x153D28),
                chosen_subtle: Color::hex(0x0F2E1E),
                marked: Color::hex(0xC8FDE0),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::Frost, ThemeMode::Light) => Self {
                paper: Color::hex(0xF3F5F9),
                surface: Color::hex(0xFFFFFF),
                surface_subtle: Color::hex(0xF7F9FC),
                surface_raised: Color::hex(0xFFFFFF),
                text: Color::hex(0x111827),
                sub: Color::hex(0x475569),
                line: Color::hex(0xE2E8F0),
                line_strong: Color::hex(0xCBD5E1),
                edge: Color::hex(0x5C6B82),
                neutral: Color::hex(0xEBF0F7),
                neutral_strong: Color::hex(0xDCE4F0),
                accent: Color::hex(0x225CE3),
                accent_hover: Color::hex(0x1A4CC9),
                accent_press: Color::hex(0x143DA8),
                on_accent: Color::hex(0xFFFFFF),
                chosen: Color::hex(0xE2ECFF),
                chosen_subtle: Color::hex(0xEFF5FF),
                marked: Color::hex(0x1640A8),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::Frost, ThemeMode::Dark) => Self {
                paper: Color::hex(0x0D1117),
                surface: Color::hex(0x151B24),
                surface_subtle: Color::hex(0x11161E),
                surface_raised: Color::hex(0x1D2532),
                text: Color::hex(0xF1F5F9),
                sub: Color::hex(0xA5B4CB),
                line: Color::hex(0x273244),
                line_strong: Color::hex(0x394861),
                edge: Color::hex(0x7A8CA8),
                neutral: Color::hex(0x1E2736),
                neutral_strong: Color::hex(0x2A3649),
                accent: Color::hex(0x73B2FF),
                accent_hover: Color::hex(0x94C5FF),
                accent_press: Color::hex(0x579EF5),
                on_accent: Color::hex(0x091B36),
                chosen: Color::hex(0x1B3152),
                chosen_subtle: Color::hex(0x152540),
                marked: Color::hex(0xCBE2FF),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
            (BrandPreset::Nordic, ThemeMode::Light) => Self {
                paper: Color::hex(0xF5F3EE),
                surface: Color::hex(0xFFFFFF),
                surface_subtle: Color::hex(0xF9F7F3),
                surface_raised: Color::hex(0xFFFFFF),
                text: Color::hex(0x1B211E),
                sub: Color::hex(0x4E5953),
                line: Color::hex(0xDFDCD3),
                line_strong: Color::hex(0xC6C1B5),
                edge: Color::hex(0x666F68),
                neutral: Color::hex(0xECE9E1),
                neutral_strong: Color::hex(0xDFDBD0),
                accent: Color::hex(0x225E4A),
                accent_hover: Color::hex(0x1A4C3B),
                accent_press: Color::hex(0x133C2E),
                on_accent: Color::hex(0xFFFFFF),
                chosen: Color::hex(0xDFEFE8),
                chosen_subtle: Color::hex(0xEDF7F3),
                marked: Color::hex(0x164435),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Light)
            },
            (BrandPreset::Nordic, ThemeMode::Dark) => Self {
                paper: Color::hex(0x121513),
                surface: Color::hex(0x1B201D),
                surface_subtle: Color::hex(0x161A18),
                surface_raised: Color::hex(0x232A26),
                text: Color::hex(0xF2F4F1),
                sub: Color::hex(0xB0BDB5),
                line: Color::hex(0x303934),
                line_strong: Color::hex(0x445049),
                edge: Color::hex(0x83948B),
                neutral: Color::hex(0x242B27),
                neutral_strong: Color::hex(0x323B36),
                accent: Color::hex(0x7CD6B1),
                accent_hover: Color::hex(0x9AE2C4),
                accent_press: Color::hex(0x5EC29B),
                on_accent: Color::hex(0x0C241A),
                chosen: Color::hex(0x1E3A30),
                chosen_subtle: Color::hex(0x172D25),
                marked: Color::hex(0xCEF5E5),
                ..Self::preset(BrandPreset::Blue, ThemeMode::Dark)
            },
        }
    }

    /// 驗證全部 41 組核心文字與邊界配對是否滿足 WCAG 2.2 門檻（未四捨五入判定）。
    pub fn validate_contrast(&self) -> Result<(), BricksError> {
        let text_pairs: [(Color, Color, &'static str); 31] = [
            (self.text, self.paper, "contrast.text_paper"),
            (self.text, self.surface, "contrast.text_surface"),
            (self.text, self.surface_subtle, "contrast.text_subtle"),
            (self.text, self.surface_raised, "contrast.text_raised"),
            (self.text, self.chosen, "contrast.text_chosen"),
            (self.text, self.chosen_subtle, "contrast.text_chosen_subtle"),
            (self.text, self.neutral, "contrast.text_neutral"),
            (
                self.text,
                self.neutral_strong,
                "contrast.text_neutral_strong",
            ),
            (self.sub, self.surface, "contrast.sub_surface"),
            (self.sub, self.surface_subtle, "contrast.sub_subtle"),
            (self.sub, self.surface_raised, "contrast.sub_raised"),
            (self.sub, self.paper, "contrast.sub_paper"),
            (self.sub, self.neutral, "contrast.sub_neutral"),
            (self.sub, self.chosen, "contrast.sub_chosen"),
            (self.marked, self.chosen, "contrast.marked_chosen"),
            (self.marked, self.chosen_subtle, "contrast.marked_subtle"),
            (self.accent, self.surface, "contrast.accent_surface"),
            (self.accent, self.surface_raised, "contrast.accent_raised"),
            (self.danger, self.surface, "contrast.danger_surface"),
            (self.danger, self.danger_bg, "contrast.danger_bg"),
            (self.on_accent, self.accent, "contrast.on_accent"),
            (
                self.on_accent,
                self.accent_hover,
                "contrast.on_accent_hover",
            ),
            (
                self.on_accent,
                self.accent_press,
                "contrast.on_accent_press",
            ),
            (self.on_danger, self.danger, "contrast.on_danger"),
            (
                self.on_danger,
                self.danger_hover,
                "contrast.on_danger_hover",
            ),
            (
                self.on_danger,
                self.danger_press,
                "contrast.on_danger_press",
            ),
            (self.ok, self.ok_bg, "contrast.ok_bg"),
            (self.ok, self.surface, "contrast.ok_surface"),
            (self.warn, self.warn_bg, "contrast.warn_bg"),
            (self.warn, self.surface, "contrast.warn_surface"),
            (self.info, self.info_bg, "contrast.info_bg"),
        ];
        for (fg, bg, code) in text_pairs {
            if fg.meets_contrast_on(bg, ContrastThreshold::Text) != Some(true) {
                return Err(BricksError::contrast(code));
            }
        }
        if self
            .info
            .meets_contrast_on(self.surface, ContrastThreshold::Text)
            != Some(true)
        {
            return Err(BricksError::contrast("contrast.info_surface"));
        }
        let ui_pairs: [(Color, Color, &'static str); 9] = [
            (self.edge, self.surface, "contrast.edge_surface"),
            (self.edge, self.surface_subtle, "contrast.edge_subtle"),
            (self.edge, self.surface_raised, "contrast.edge_raised"),
            (self.edge, self.paper, "contrast.edge_paper"),
            (self.edge, self.chosen, "contrast.edge_chosen"),
            (self.accent, self.paper, "contrast.accent_paper"),
            (self.accent, self.chosen, "contrast.accent_chosen"),
            (self.accent, self.neutral, "contrast.accent_neutral"),
            (self.edge, self.neutral, "contrast.edge_neutral"),
        ];
        for (fg, bg, code) in ui_pairs {
            if fg.meets_contrast_on(bg, ContrastThreshold::NonText) != Some(true) {
                return Err(BricksError::contrast(code));
            }
        }
        Ok(())
    }
}
