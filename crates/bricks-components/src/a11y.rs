//! V8 跨宿主無障礙節點投影（0GC，同時相容 AccessKit、GTK4 AT-SPI 與 Web/Tauri WAI-ARIA）。
//!
//! 任何 Rust UI 框架皆可於單幀熱路徑呼叫 `A11yNodeSnapshot::for_component`，取得固定大小 `Copy`
//! 結構，免去重複維護 ARIA 角色、狀態旗標與即時通知區（Live Region）禮貌等級。

use bricks_tokens::{Direction, MountId};

use crate::registry::{ComponentKind, descriptor_of};

/// <summary>標準化無障礙語義角色（對應 WAI-ARIA / AccessKit Role / AT-SPI Role）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum A11yRole {
    Button,
    Link,
    Group,
    RadioGroup,
    TextBox,
    SpinButton,
    Switch,
    CheckBox,
    ComboBox,
    Slider,
    TabList,
    Navigation,
    List,
    ListItem,
    Region,
    Menu,
    Dialog,
    AlertDialog,
    Tree,
    Grid,
    Table,
    Status,
    Image,
    ProgressBar,
    Tooltip,
    Note,
    Separator,
    Figure,
    Article,
    Toolbar,
    Feed,
    Presentation,
}

impl A11yRole {
    pub const fn from_aria_str(s: &str) -> Self {
        match s.as_bytes() {
            b"button" => Self::Button,
            b"link" => Self::Link,
            b"group" => Self::Group,
            b"radiogroup" => Self::RadioGroup,
            b"textbox" => Self::TextBox,
            b"spinbutton" => Self::SpinButton,
            b"switch" => Self::Switch,
            b"checkbox" => Self::CheckBox,
            b"combobox" => Self::ComboBox,
            b"slider" => Self::Slider,
            b"tablist" => Self::TabList,
            b"navigation" => Self::Navigation,
            b"list" => Self::List,
            b"listitem" => Self::ListItem,
            b"region" => Self::Region,
            b"menu" => Self::Menu,
            b"dialog" => Self::Dialog,
            b"alertdialog" => Self::AlertDialog,
            b"tree" => Self::Tree,
            b"grid" => Self::Grid,
            b"table" => Self::Table,
            b"status" => Self::Status,
            b"img" => Self::Image,
            b"progressbar" => Self::ProgressBar,
            b"tooltip" => Self::Tooltip,
            b"note" => Self::Note,
            b"separator" => Self::Separator,
            b"figure" => Self::Figure,
            b"article" => Self::Article,
            b"toolbar" => Self::Toolbar,
            b"feed" => Self::Feed,
            _ => Self::Presentation,
        }
    }

    pub const fn as_aria_str(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Link => "link",
            Self::Group => "group",
            Self::RadioGroup => "radiogroup",
            Self::TextBox => "textbox",
            Self::SpinButton => "spinbutton",
            Self::Switch => "switch",
            Self::CheckBox => "checkbox",
            Self::ComboBox => "combobox",
            Self::Slider => "slider",
            Self::TabList => "tablist",
            Self::Navigation => "navigation",
            Self::List => "list",
            Self::ListItem => "listitem",
            Self::Region => "region",
            Self::Menu => "menu",
            Self::Dialog => "dialog",
            Self::AlertDialog => "alertdialog",
            Self::Tree => "tree",
            Self::Grid => "grid",
            Self::Table => "table",
            Self::Status => "status",
            Self::Image => "img",
            Self::ProgressBar => "progressbar",
            Self::Tooltip => "tooltip",
            Self::Note => "note",
            Self::Separator => "separator",
            Self::Figure => "figure",
            Self::Article => "article",
            Self::Toolbar => "toolbar",
            Self::Feed => "feed",
            Self::Presentation => "presentation",
        }
    }
}

/// <summary>輔助技術即時廣播區禮貌等級（`aria-live` / AccessKit `Live`）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LivePoliteness {
    Off,
    Polite,
    Assertive,
}

/// <summary>無障礙布林狀態位元遮罩（0GC Copy）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct A11yStateFlags(u32);

impl A11yStateFlags {
    pub const NONE: Self = Self(0);
    pub const DISABLED: u32 = 1 << 0;
    pub const EXPANDED: u32 = 1 << 1;
    pub const SELECTED: u32 = 1 << 2;
    pub const CHECKED: u32 = 1 << 3;
    pub const MIXED: u32 = 1 << 4;
    pub const INVALID: u32 = 1 << 5;
    pub const BUSY: u32 = 1 << 6;
    pub const MODAL: u32 = 1 << 7;
    pub const PRESSED: u32 = 1 << 8;
    pub const READ_ONLY: u32 = 1 << 9;
    pub const REQUIRED: u32 = 1 << 10;
    pub const HIDDEN: u32 = 1 << 11;
    pub const FOCUSED: u32 = 1 << 12;
    pub const MULTI_SELECTABLE: u32 = 1 << 13;

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn has(self, flag: u32) -> bool {
        (self.0 & flag) == flag
    }

    pub const fn with(self, flag: u32) -> Self {
        Self(self.0 | flag)
    }

    pub const fn without(self, flag: u32) -> Self {
        Self(self.0 & !flag)
    }
}

/// <summary>單一元件掛載之 0GC 無障礙節點投影快照。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct A11yNodeSnapshot {
    pub mount: MountId,
    pub kind: ComponentKind,
    pub role: A11yRole,
    pub aria_role: &'static str,
    pub flags: A11yStateFlags,
    pub live: LivePoliteness,
    pub value_now: Option<i64>,
    pub value_min: Option<i64>,
    pub value_max: Option<i64>,
    pub pos_in_set: Option<u32>,
    pub set_size: Option<u32>,
    pub active_descendant: Option<MountId>,
    pub direction: Direction,
}

impl A11yNodeSnapshot {
    /// 依靜態元件註冊表與當下互動狀態旗標建構 0GC 無障礙節點投影。
    pub const fn for_component(
        mount: MountId,
        kind: ComponentKind,
        flags: A11yStateFlags,
        direction: Direction,
    ) -> Self {
        let desc = descriptor_of(kind);
        let role = A11yRole::from_aria_str(desc.aria_role);
        let live = match kind {
            ComponentKind::AlertDialog => LivePoliteness::Assertive,
            ComponentKind::Toast
            | ComponentKind::SonnerStack
            | ComponentKind::AchievementToast
            | ComponentKind::NumberFlow
            | ComponentKind::PullRefresh
            | ComponentKind::InfiniteScroll
            | ComponentKind::Skeleton
            | ComponentKind::Result => LivePoliteness::Polite,
            _ => LivePoliteness::Off,
        };
        let eff_flags = if matches!(
            kind,
            ComponentKind::Dialog | ComponentKind::AlertDialog | ComponentKind::Drawer
        ) {
            flags.with(A11yStateFlags::MODAL)
        } else {
            flags
        };
        Self {
            mount,
            kind,
            role,
            aria_role: desc.aria_role,
            flags: eff_flags,
            live,
            value_now: None,
            value_min: None,
            value_max: None,
            pos_in_set: None,
            set_size: None,
            active_descendant: None,
            direction,
        }
    }

    pub const fn with_range(mut self, now: i64, min: i64, max: i64) -> Self {
        self.value_now = Some(now);
        self.value_min = Some(min);
        self.value_max = Some(max);
        self
    }

    pub const fn with_set_position(mut self, pos_in_set: u32, set_size: u32) -> Self {
        self.pos_in_set = Some(pos_in_set);
        self.set_size = Some(set_size);
        self
    }

    pub const fn with_active_descendant(mut self, active: MountId) -> Self {
        self.active_descendant = Some(active);
        self
    }
}
