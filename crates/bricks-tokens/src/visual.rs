//! V8 視覺資源、字體、語義圖示、動態曲線與立體幾何權杖（0GC、`#![no_std]`）。
//!
//! 實作《視覺資源與動態契約》中與宿主渲染解耦之純值權杖：
//! - `TextResourceState` / `TextRoleSpec`：字型資源載入生命週期與字重／字距／OpenType 規格
//! - `IconSize` / `IconDirectionRule` / `IconChoice` / `SemanticIcon`：語義圖示詞彙與自動 RTL 鏡射規則
//! - `MotionCurve` / `MotionPreset` / `MotionSpec`：具 `reduced_motion` 收斂與關鍵動態保護之動效契約
//! - `ShadowSpec` / `BorderSpec` / `FocusRingSpec`：確定性邊框、陰影與無障礙焦點環權杖

use crate::color::Color;
use crate::palette::{Direction, TypographyRole, TypographySpec};

/// <summary>玻璃表面的五項光學強度均為 0 到 100。減少透明時保留數值供下次復原。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlassStyle {
    /// 材質底色的不透明度，零會露出完整背景。
    pub opacity: u8,
    /// 背景柔化強度，零直接取樣原圖。
    pub blur: u8,
    /// 輪廓附近的折射強度，不改變控制項位置。
    pub refraction: u8,
    /// 品牌色染色強度。
    pub tint: u8,
    /// 輪廓和指標反光強度。
    pub highlight: u8,
    pub reduce_transparency: bool,
}

impl GlassStyle {
    /// 日常工具列與卡片。
    pub const REGULAR: Self = Self {
        opacity: 52,
        blur: 44,
        refraction: 64,
        tint: 12,
        highlight: 78,
        reduce_transparency: false,
    };
    /// 圖片上的短標題及操作列。
    pub const CLEAR: Self = Self {
        opacity: 20,
        blur: 10,
        refraction: 84,
        tint: 4,
        highlight: 90,
        reduce_transparency: false,
    };
    /// 承載較多文字的穩定底面。
    pub const FROSTED: Self = Self {
        opacity: 76,
        blur: 88,
        refraction: 32,
        tint: 20,
        highlight: 56,
        reduce_transparency: false,
    };

    /// <summary>程式直接指定超過百分之百的值時飽和到上限，不溢位回捲。</summary>
    pub fn normalized(self) -> Self {
        Self {
            opacity: self.opacity.min(100),
            blur: self.blur.min(100),
            refraction: self.refraction.min(100),
            tint: self.tint.min(100),
            highlight: self.highlight.min(100),
            ..self
        }
    }
}

impl Default for GlassStyle {
    /// <summary>既有玻璃材質和未寫入玻璃參數的工作區使用標準款。</summary>
    fn default() -> Self {
        Self::REGULAR
    }
}

/// <summary>字型或圖示資源載入生命週期狀態（《視覺資源與動態契約》§6）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextResourceState {
    /// 尚未載入完成，暫用系統字體量測，就緒後須觸發單一新發布。
    Pending,
    /// 指定字型資源已就緒且完成度量化驗證。
    Ready,
    /// 字型缺失或不可用，已安全替換為宿主備援字型。
    Substituted,
    /// 資源驗證或載入失敗，維持備援字型並記錄診斷。
    Failed,
}

/// <summary>完整排版角色規格（擴充 `TypographySpec`，補齊字距、斜體與字型族類別）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextRoleSpec {
    pub role: TypographyRole,
    pub base: TypographySpec,
    /// 追蹤字距（千分之一 em，可為負值）。
    pub letter_spacing_milli_em: i16,
    pub monospace: bool,
    pub italic: bool,
}

impl TextRoleSpec {
    pub const fn for_role(role: TypographyRole) -> Self {
        let base = TypographySpec::for_role(role);
        let letter_spacing_milli_em = match role {
            TypographyRole::PageTitle => -20,
            TypographyRole::SectionTitle => -12,
            TypographyRole::CardTitle => -6,
            TypographyRole::Body => 0,
            TypographyRole::Caption => 5,
            TypographyRole::Badge => 15,
        };
        Self {
            role,
            base,
            letter_spacing_milli_em,
            monospace: false,
            italic: false,
        }
    }

    /// 依 `scale_percent`（50..=400）以整數四捨五入縮放字級與行高（0GC、跨平台確定）。
    pub const fn scaled(self, scale_percent: u16) -> Self {
        let s = if scale_percent < 50 {
            50
        } else if scale_percent > 400 {
            400
        } else {
            scale_percent
        } as u32;
        let size_px = ((self.base.size_px as u32 * s + 50) / 100) as u16;
        let line_height_px = ((self.base.line_height_px as u32 * s + 50) / 100) as u16;
        Self {
            base: TypographySpec {
                size_px: if size_px < 10 { 10 } else { size_px },
                line_height_px: if line_height_px < 14 {
                    14
                } else {
                    line_height_px
                },
                ..self.base
            },
            ..self
        }
    }
}

/// <summary>標準圖示邏輯尺寸階梯（16 / 20 / 24 邏輯單位）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconSize {
    Sm,
    Md,
    Lg,
}

impl IconSize {
    pub const fn px(self) -> u16 {
        match self {
            Self::Sm => 16,
            Self::Md => 20,
            Self::Lg => 24,
        }
    }

    pub const fn scaled_px(self, scale_percent: u16) -> u16 {
        let s = if scale_percent < 50 {
            50
        } else if scale_percent > 400 {
            400
        } else {
            scale_percent
        } as u32;
        ((self.px() as u32 * s + 50) / 100) as u16
    }
}

/// <summary>圖示於 RTL 書寫方向下的鏡射契約。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconDirectionRule {
    /// 方向無關（如核取、搜尋、閉合、警告），RTL 不翻轉。
    Fixed,
    /// 具閱讀／導覽方向性（如前進、返回、折疊箭頭、外部連結），RTL 必須水平鏡射。
    MirrorRtl,
    /// 由元件上下文決定（如自訂箭頭）。
    Context,
}

/// <summary>跨宿主共享的標準語義圖示詞彙（不強制各宿主使用同一向量檔）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SemanticIcon {
    Check,
    Close,
    ChevronRight,
    ChevronDown,
    ArrowBack,
    ArrowForward,
    Search,
    Plus,
    Minus,
    Info,
    Success,
    Warning,
    Danger,
    Copy,
    Upload,
    Calendar,
    Clock,
    Filter,
    SortAsc,
    SortDesc,
    MoreVertical,
    ExternalLink,
    Eye,
    EyeOff,
    Trash,
    Settings,
}

impl SemanticIcon {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Check => "check",
            Self::Close => "close",
            Self::ChevronRight => "chevron-right",
            Self::ChevronDown => "chevron-down",
            Self::ArrowBack => "arrow-back",
            Self::ArrowForward => "arrow-forward",
            Self::Search => "search",
            Self::Plus => "plus",
            Self::Minus => "minus",
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Danger => "danger",
            Self::Copy => "copy",
            Self::Upload => "upload",
            Self::Calendar => "calendar",
            Self::Clock => "clock",
            Self::Filter => "filter",
            Self::SortAsc => "sort-asc",
            Self::SortDesc => "sort-desc",
            Self::MoreVertical => "more-vertical",
            Self::ExternalLink => "external-link",
            Self::Eye => "eye",
            Self::EyeOff => "eye-off",
            Self::Trash => "trash",
            Self::Settings => "settings",
        }
    }

    pub const fn direction_rule(self) -> IconDirectionRule {
        match self {
            Self::ChevronRight | Self::ArrowBack | Self::ArrowForward | Self::ExternalLink => {
                IconDirectionRule::MirrorRtl
            }
            _ => IconDirectionRule::Fixed,
        }
    }

    pub const fn should_mirror(self, direction: Direction) -> bool {
        matches!(
            (self.direction_rule(), direction),
            (IconDirectionRule::MirrorRtl, Direction::Rtl)
        )
    }
}

/// <summary>元件圖示選擇模式（《視覺資源與動態契約》§7）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconChoice {
    /// 使用元件預設語義圖示。
    Default(SemanticIcon),
    /// 宿主自訂圖示鍵值（正整數槽位，0GC）。
    Custom(u32),
    /// 明確隱藏圖示。
    Hidden,
}

/// <summary>標準動效緩動曲線類別（不含任意 JS/CSS 函式字串）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MotionCurve {
    Linear,
    Standard,
    Decelerate,
    Accelerate,
    SpringSnappy,
}

/// <summary>標準動效層級預設。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MotionPreset {
    /// 即時微回饋（按鈕懸停／按下，100ms）。
    Micro,
    /// 標準控制項狀態切換（160ms）。
    Standard,
    /// 彈層／抽屜／選單進出（220ms）。
    Overlay,
    /// 強調型轉場（輪播／數字滾動，300ms）。
    Emphasis,
}

/// <summary>結構化動效契約（0GC，明確保護 `reduced_motion` 規則）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MotionSpec {
    pub preset: MotionPreset,
    pub duration_ms: u16,
    pub delay_ms: u16,
    pub curve: MotionCurve,
    /// 是否為傳達進度／焦點不可或缺之功能性動態；非必要動態在 `reduced_motion` 下必縮為 0ms。
    pub essential: bool,
}

impl MotionSpec {
    pub const fn for_preset(preset: MotionPreset) -> Self {
        match preset {
            MotionPreset::Micro => Self {
                preset,
                duration_ms: 100,
                delay_ms: 0,
                curve: MotionCurve::Standard,
                essential: false,
            },
            MotionPreset::Standard => Self {
                preset,
                duration_ms: 160,
                delay_ms: 0,
                curve: MotionCurve::Standard,
                essential: false,
            },
            MotionPreset::Overlay => Self {
                preset,
                duration_ms: 220,
                delay_ms: 0,
                curve: MotionCurve::Decelerate,
                essential: false,
            },
            MotionPreset::Emphasis => Self {
                preset,
                duration_ms: 300,
                delay_ms: 0,
                curve: MotionCurve::SpringSnappy,
                essential: false,
            },
        }
    }

    /// 計算考量 `reduced_motion` 後的實際執行時間（毫秒）。
    pub const fn effective_duration_ms(self, reduced_motion: bool) -> u16 {
        if !reduced_motion {
            return self.duration_ms;
        }
        if self.essential {
            // 必要動態仍大幅縮短為短瞬淡變
            if self.duration_ms > 80 {
                80
            } else {
                self.duration_ms
            }
        } else {
            0
        }
    }
}

/// <summary>結構化陰影規格（0GC，適用於原生 Canvas/wgpu 與 CSS 投影）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShadowSpec {
    pub offset_x_px: i16,
    pub offset_y_px: i16,
    pub blur_px: u16,
    pub spread_px: i16,
    pub color: Color,
    pub inset: bool,
}

impl ShadowSpec {
    pub const NONE: Self = Self {
        offset_x_px: 0,
        offset_y_px: 0,
        blur_px: 0,
        spread_px: 0,
        color: Color::TRANSPARENT,
        inset: false,
    };
}

/// <summary>結構化邊框規格（0GC）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BorderSpec {
    pub width_px: u8,
    pub color: Color,
}

/// <summary>結構化焦點環規格（WCAG 2.2 Focus Appearance 3.0:1+）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FocusRingSpec {
    pub width_px: u8,
    pub offset_px: u8,
    pub color: Color,
}
