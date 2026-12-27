//! 借用優先的純 Rust 元件規格集合（零堆積配置，整合 23 套開源庫、V5 風格／遊戲／自定義、V6 十庫精粹與 V7/V8 統一註冊表共 89 種零孤兒元件）。

pub use bricks_tokens::SemanticTone;

#[cfg(feature = "button")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    Md,
    Lg,
}

#[cfg(feature = "tabs")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabsVariant {
    Underline,
    Pill,
}

#[cfg(feature = "button")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub action: bricks_tokens::ActionId,
    pub scope: Option<bricks_tokens::ScopeId>,
    pub label: &'a str,
    pub shortcut_hint: Option<&'a str>,
    pub variant: bricks_resolve::ComponentVariant,
    pub size: ButtonSize,
    pub disabled: bool,
    pub busy: bool,
}

#[cfg(feature = "text_field")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextFieldSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub field: bricks_tokens::FieldKey,
    pub label: &'a str,
    pub value: &'a str,
    pub placeholder: &'a str,
    pub error: Option<&'a str>,
    pub max_chars: Option<usize>,
    pub readonly: bool,
    pub disabled: bool,
}

#[cfg(feature = "textarea")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextareaSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub field: bricks_tokens::FieldKey,
    pub label: &'a str,
    pub value: &'a str,
    pub max_chars: Option<usize>,
    pub rows: u8,
    pub disabled: bool,
}

#[cfg(feature = "password")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PasswordSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub field: bricks_tokens::FieldKey,
    pub label: &'a str,
    pub value: &'a str,
    pub revealed: bool,
    pub disabled: bool,
}

#[cfg(feature = "number_stepper")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberStepperSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub value: i32,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub disabled: bool,
}

#[cfg(feature = "switch")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwitchSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub checked: bool,
    pub disabled: bool,
}

#[cfg(feature = "checkbox")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckboxSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub checked: bool,
    pub indeterminate: bool,
    pub disabled: bool,
}

#[cfg(feature = "radio_group")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadioGroupSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub legend: &'a str,
    pub options: &'a [&'a str],
    pub selected_index: usize,
}

#[cfg(feature = "combobox")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComboboxSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub confirmed_summary: &'a str,
    pub input_text: &'a str,
    pub expanded: bool,
    pub unresolved: bool,
}

#[cfg(feature = "filter_chip")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilterChipSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub pressed: bool,
}

#[cfg(feature = "tabs")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabsSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub variant: TabsVariant,
    pub labels: &'a [&'a str],
    pub active_index: usize,
}

#[cfg(feature = "breadcrumb")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreadcrumbSpec<'a> {
    pub items: &'a [&'a str],
}

#[cfg(feature = "pagination")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaginationSpec {
    pub current_page: usize,
    pub total_pages: Option<usize>,
    pub has_next: bool,
}

#[cfg(feature = "stepper")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepperSpec<'a> {
    pub labels: &'a [&'a str],
    pub active_step: usize,
}

#[cfg(feature = "accordion")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccordionSpec<'a> {
    pub title: &'a str,
    pub expanded: bool,
}

#[cfg(feature = "callout")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalloutSpec<'a> {
    pub tone: SemanticTone,
    pub title: &'a str,
    pub body: &'a str,
    pub dismissible: bool,
}

#[cfg(feature = "toast")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToastSpec<'a> {
    pub tone: SemanticTone,
    pub title: &'a str,
    pub detail: Option<&'a str>,
    pub action_label: Option<&'a str>,
}

#[cfg(feature = "dialog")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub scope: Option<bricks_tokens::ScopeId>,
    pub title: &'a str,
    pub description: &'a str,
    pub modality: bricks_behavior::Modality,
    pub focus_scope: bricks_behavior::FocusScope,
    pub dismiss: bricks_behavior::DismissPolicy,
    pub scroll: bricks_behavior::ScrollPolicy,
}

#[cfg(feature = "drawer")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawerSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub scope: Option<bricks_tokens::ScopeId>,
    pub title: &'a str,
    pub width_px: u16,
    pub dismiss: bricks_behavior::DismissPolicy,
}

#[cfg(feature = "popover")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopoverSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub anchor: bricks_tokens::MountId,
    pub title: &'a str,
    pub open: bool,
}

#[cfg(feature = "menu")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub items: &'a [&'a str],
    pub active_index: Option<usize>,
}

#[cfg(feature = "tooltip")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooltipSpec<'a> {
    pub text: &'a str,
    pub kind: bricks_behavior::OverlayKind,
}

#[cfg(feature = "command_palette")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandPaletteSpec<'a> {
    pub query: &'a str,
    pub open: bool,
    pub matched_count: usize,
}

#[cfg(feature = "slider")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliderSpec<'a> {
    pub label: &'a str,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub value: i32,
}

#[cfg(feature = "split_pane")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitPaneSpec {
    pub total_px: i32,
    pub min_first_px: i32,
    pub max_first_px: i32,
    pub first_px: i32,
}

#[cfg(feature = "data_list")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataListSpec<'a> {
    pub view_title: &'a str,
    pub card_grid: bool,
    pub selected_total: usize,
    pub selected_on_page: usize,
}

#[cfg(feature = "stat_card")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatCardSpec<'a> {
    pub label: &'a str,
    pub value: &'a str,
    pub trend: &'a str,
    pub tone: SemanticTone,
}

#[cfg(feature = "progress")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgressSpec<'a> {
    pub label: &'a str,
    pub percent: u8,
    pub circular: bool,
    pub tone: SemanticTone,
}

#[cfg(feature = "avatar")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AvatarSpec<'a> {
    pub initials: &'a str,
    pub online: bool,
    pub tone: SemanticTone,
}

#[cfg(feature = "skeleton")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkeletonSpec {
    pub loading: bool,
    pub reduced_motion: bool,
}

/* ==========================================================================
擴展 14 種企業級與行動端元件家族規格（合計 44 種，完整覆蓋 13 套 Web 元件庫）
========================================================================== */

#[cfg(feature = "tree")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub checkable: bool,
    pub check_strictly: bool,
    pub node_count: usize,
}

#[cfg(feature = "cascader")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CascaderSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub selected_path: &'a [&'a str],
    pub separator: &'a str,
    pub disabled: bool,
}

#[cfg(feature = "date_picker")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DatePickerSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub value: Option<bricks_behavior::CivilDate>,
    pub placeholder: &'a str,
    pub disabled: bool,
}

#[cfg(feature = "date_range_picker")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateRangePickerSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub start: Option<bricks_behavior::CivilDate>,
    pub end: Option<bricks_behavior::CivilDate>,
    pub disabled: bool,
}

#[cfg(feature = "time_picker")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimePickerSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub hour: u8,
    pub minute: u8,
    pub second: Option<u8>,
    pub use_24h: bool,
    pub disabled: bool,
}

#[cfg(feature = "transfer")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransferSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub source_title: &'a str,
    pub target_title: &'a str,
    pub source_count: usize,
    pub target_count: usize,
}

#[cfg(feature = "rate")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub value_tenths: u8,
    pub max_stars: u8,
    pub allow_half: bool,
    pub readonly: bool,
}

#[cfg(feature = "upload")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UploadSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub accept_extensions: &'a [&'a str],
    pub max_files: u16,
    pub disabled: bool,
}

#[cfg(feature = "timeline")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineItemSpec<'a> {
    pub timestamp: &'a str,
    pub title: &'a str,
    pub detail: Option<&'a str>,
    pub tone: SemanticTone,
}

#[cfg(feature = "timeline")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineSpec<'a> {
    pub items: &'a [TimelineItemSpec<'a>],
    pub reverse: bool,
}

#[cfg(feature = "empty_state")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmptyStateSpec<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub action_label: Option<&'a str>,
}

#[cfg(feature = "result")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResultSpec<'a> {
    pub tone: SemanticTone,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub primary_action: Option<&'a str>,
}

#[cfg(feature = "pull_refresh")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PullRefreshSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub phase: bricks_behavior::PullRefreshPhase,
    pub pull_text: &'a str,
    pub release_text: &'a str,
    pub loading_text: &'a str,
}

#[cfg(feature = "swipe_cell")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwipeCellSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub row_id: u64,
    pub side: bricks_behavior::SwipeSide,
    pub left_label: Option<&'a str>,
    pub right_label: Option<&'a str>,
}

#[cfg(feature = "action_sheet")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionSheetSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub title: Option<&'a str>,
    pub actions: &'a [&'a str],
    pub cancel_label: &'a str,
    pub open: bool,
}

/* ==========================================================================
V5 新增 16 種遊戲 HUD、二次元／漫畫分鏡與自定義色彩／背景／圖片／分區／區塊元件規格
（合計 60 種零堆積配置純 Rust 借用元件規格）
========================================================================== */

#[cfg(any(
    feature = "inventory_slot",
    feature = "achievement_toast",
    feature = "character_card"
))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemRarity {
    Common,
    Rare,
    Epic,
    Legendary,
    Mythic,
}

#[cfg(feature = "speech_bubble")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BubbleKind {
    Speech,
    Thought,
    Shout,
    Whisper,
}

/// 45. 遊戲資源條（HP / MP / Shield / XP / Cooldown 分段指示條）。
#[cfg(feature = "hud_bar")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudBarSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub current: u32,
    pub max: u32,
    pub segments: u8,
    pub tone: SemanticTone,
    pub critical_threshold_pct: u8,
}

/// 46. 戰術小地圖／雷達面板。
#[cfg(feature = "minimap_radar")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MinimapRadarSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub sector_label: &'a str,
    pub heading_deg: u16,
    pub active_pings: u8,
    pub sweep_enabled: bool,
}

/// 47. 遊戲道具／裝備格位（含稀有度、堆疊數、冷卻百分比與快捷鍵）。
#[cfg(feature = "inventory_slot")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventorySlotSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub item_name: &'a str,
    pub rarity: ItemRarity,
    pub quantity: u16,
    pub cooldown_pct: u8,
    pub hotkey: Option<&'a str>,
    pub equipped: bool,
}

/// 48. 遊戲任務追蹤面板。
#[cfg(feature = "quest_tracker")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuestTrackerSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub quest_title: &'a str,
    pub objectives: &'a [(&'a str, bool)],
    pub reward_summary: &'a str,
    pub pinned: bool,
}

/// 49. 二次元／視覺小說／RPG 角色對話框（含立繪圖層與選項分支）。
#[cfg(feature = "dialogue_box")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogueBoxSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub speaker: &'a str,
    pub title_badge: Option<&'a str>,
    pub text: &'a str,
    pub choices: &'a [&'a str],
    pub portrait: Option<bricks_tokens::ImageLayerSpec>,
    pub can_advance: bool,
}

/// 50. 遊戲快捷技能列（1–9 熱鍵與冷卻讀秒）。
#[cfg(feature = "skill_hotbar")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillHotbarSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub labels: &'a [&'a str],
    pub active_slot: Option<usize>,
    pub cooldown_mask: u16,
}

/// 51. 電競／排行榜列項目。
#[cfg(feature = "leaderboard")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeaderboardSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub season_title: &'a str,
    pub entries: &'a [(&'a str, u32, i16)],
    pub highlight_rank: Option<usize>,
}

/// 52. 遊戲成就解鎖橫幅。
#[cfg(feature = "achievement_toast")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AchievementToastSpec<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub rarity: ItemRarity,
    pub points: u16,
}

/// 53. 漫畫分鏡格（含網點、旁白與狀聲詞 SFX）。
#[cfg(feature = "comic_panel")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComicPanelSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub panel_index: u8,
    pub caption: Option<&'a str>,
    pub sfx_text: Option<&'a str>,
    pub artwork: Option<bricks_tokens::ImageLayerSpec>,
    pub tilted: bool,
}

/// 54. 漫畫／二次元對話氣泡。
#[cfg(feature = "speech_bubble")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeechBubbleSpec<'a> {
    pub speaker: &'a str,
    pub body: &'a str,
    pub kind: BubbleKind,
    pub tail_end: bool,
}

/// 55. 二次元／遊戲角色情報卡（含自定義圖片立繪、屬性徽章與數值條）。
#[cfg(feature = "character_card")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterCardSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub name: &'a str,
    pub role_tag: &'a str,
    pub rarity: ItemRarity,
    pub level: u16,
    pub artwork: Option<bricks_tokens::ImageLayerSpec>,
    pub archetype: bricks_tokens::StyleArchetype,
}

/// 56. 自定義色彩選取與即時 WCAG 稽核器。
#[cfg(feature = "color_picker")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorPickerSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub value: bricks_tokens::Color,
    pub auto_adjust_wcag: bool,
    pub contrast_pass: bool,
}

/// 57. 自定義背景編輯器（純色／漸層／光暈／紋理／圖片）。
#[cfg(feature = "background_editor")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackgroundEditorSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub background: bricks_tokens::BackgroundSpec,
    pub scrim_protected: bool,
}

/// 58. 自定義圖片畫框（含焦點、縮放、保護性遮罩與圖說）。
#[cfg(feature = "image_frame")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageFrameSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub alt_text: &'a str,
    pub caption: Option<&'a str>,
    pub layer: bricks_tokens::ImageLayerSpec,
    pub aspect_w: u8,
    pub aspect_h: u8,
}

/// 59. 自定義分區容器（具獨立主題作用域與收合能力）。
#[cfg(feature = "zone_container")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneContainerSpec<'a> {
    pub zone_id: bricks_tokens::ZoneId,
    pub title: &'a str,
    pub slot: bricks_behavior::ZoneSlot,
    pub columns: u8,
    pub width_pct: u8,
    pub style_scope: Option<bricks_tokens::ScopeId>,
    pub collapsed: bool,
}

/// 60. 自定義區塊卡片（可跨區搬移、調整跨欄、掛載獨立風格與圖片）。
#[cfg(feature = "block_widget")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockWidgetSpec<'a> {
    pub block_id: bricks_tokens::BlockId,
    pub zone_id: bricks_tokens::ZoneId,
    pub title: &'a str,
    pub kind: bricks_behavior::BlockKind,
    pub col_span: u8,
    pub row_span: u8,
    pub style_scope: Option<bricks_tokens::ScopeId>,
    pub image: Option<bricks_tokens::ImageLayerSpec>,
    pub pinned: bool,
}

/* ==========================================================================
V6 新增 14 種現代互動十庫精粹與 Bento 匠藝元件規格（合計 74 種 0GC 借用規格）
========================================================================== */

/// 61. Sonner 堆疊展開與 Promise 原地轉態通知容器。
#[cfg(feature = "sonner_stack")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SonnerStackSpec {
    pub position: bricks_behavior::SonnerPosition,
    pub max_visible: u8,
    pub expanded: bool,
    pub rich_colors: bool,
    pub swipe_to_dismiss: bool,
}

/// 62. input-otp 驗證碼槽位輸入元件。
#[cfg(feature = "otp_input")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtpInputSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub helper_text: &'a str,
    pub slot_count: u8,
    pub active_slot: u8,
    pub pattern: bricks_behavior::OtpPattern,
    pub completed: bool,
    pub disabled: bool,
}

/// 63. number-flow 滾動數字動畫顯示元件（支援千分位、前後綴與趨勢方向）。
#[cfg(feature = "number_flow")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberFlowSpec<'a> {
    pub label: &'a str,
    pub formatted_value: &'a str,
    pub prefix: &'a str,
    pub suffix: &'a str,
    pub trend: bricks_behavior::NumberTrend,
    pub badge_text: Option<&'a str>,
    pub badge_tone: SemanticTone,
}

/// 64. embla-carousel 流暢吸附輪播容器。
#[cfg(feature = "carousel")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarouselSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub active_title: &'a str,
    pub active_subtitle: &'a str,
    pub slide_count: u8,
    pub selected_index: u8,
    pub align: bricks_behavior::CarouselAlign,
    pub loop_mode: bool,
    pub show_arrows: bool,
    pub show_dots: bool,
}

/// 65. react-dropzone 拖放檔案驗證上傳區。
#[cfg(feature = "dropzone")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropzoneSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub prompt: &'a str,
    pub accept_hint: &'a str,
    pub max_files: u8,
    pub active_files: u8,
    pub drag_active: bool,
    pub drag_reject: bool,
    pub disabled: bool,
}

/// 66. dnd-kit 雙感測器可排序清單（含拖曳把手與即時預覽）。
#[cfg(feature = "sortable_list")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortableListSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub heading: &'a str,
    pub count_badge: &'a str,
    pub item_count: usize,
    pub active_index: Option<usize>,
    pub strategy: bricks_behavior::CollisionStrategy,
    pub require_handle: bool,
}

/// 67. TanStack Table 無頭資料表格規格（多欄排序、顯隱控制與分頁）。
#[cfg(feature = "data_table")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataTableSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub title: &'a str,
    pub visible_columns: u8,
    pub total_columns: u8,
    pub active_sorts: u8,
    pub page_index: usize,
    pub page_count: usize,
    pub total_rows: usize,
}

/// 68. Floating UI 精準箭頭定位氣泡層規格。
#[cfg(feature = "floating_arrow")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloatingArrowSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub anchor: bricks_tokens::MountId,
    pub title: &'a str,
    pub attached_side: bricks_behavior::FloatingSide,
    pub arrow_offset_px: i32,
    pub flipped: bool,
    pub shifted: bool,
}

/// 69. 分段控制器（Segmented Control，滑動白底膠囊選項列）。
#[cfg(feature = "segmented_control")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SegmentedControlSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub labels: &'a [&'a str],
    pub selected_index: usize,
    pub full_width: bool,
}

/// 70. 互動式航空／場館選座矩陣元件。
#[cfg(feature = "seat_map")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeatMapSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub selected_label: &'a str,
    pub fee_label: &'a str,
    pub cta_label: &'a str,
    pub rows: u8,
    pub cols: u8,
    pub selected_count: u8,
}

/// 71. 天氣預報 Bento 資訊卡。
#[cfg(feature = "weather_card")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeatherCardSpec<'a> {
    pub temperature_text: &'a str,
    pub location_summary: &'a str,
    pub forecast_days: &'a [(&'a str, &'a str)],
}

/// 72. 雙向貨幣／單位即時換算卡片。
#[cfg(feature = "currency_swap")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurrencySwapSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub from_label: &'a str,
    pub from_amount: &'a str,
    pub to_label: &'a str,
    pub to_amount: &'a str,
    pub swapped: bool,
}

/// 73. 折線趨勢與亮點標記卡片（Price Trend Sparkline）。
#[cfg(feature = "price_trend_card")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceTrendCardSpec<'a> {
    pub title: &'a str,
    pub current_value: &'a str,
    pub delta_label: &'a str,
    pub points: &'a [u16],
    pub highlight_index: usize,
}

/// 74. 情境操作選單卡（含危險操作強調與分隔線）。
#[cfg(feature = "context_menu")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContextMenuSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub items: &'a [(&'a str, SemanticTone)],
    pub active_index: Option<usize>,
}

/* ==========================================================================
V7 補齊 14 種原生桌面與現代基礎元件規格（合計 88 種零堆積配置、零遺漏全集）
========================================================================== */

/// 75. 非搜尋式單選下拉選單（與可搜尋 `ComboboxSpec` 嚴格區分，支援前綴快搜與鍵盤漫遊）。
#[cfg(feature = "select")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub selected_label: Option<&'a str>,
    pub placeholder: &'a str,
    pub open: bool,
    pub disabled: bool,
}

/// 76. 雙滑塊區間滑桿（價格／時間窗／篩選上下限，對應 `RangeSliderEngine`）。
#[cfg(feature = "range_slider")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeSliderSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub start: i32,
    pub end: i32,
    pub disabled: bool,
}

/// 77. 動態標籤編輯輸入框（對應 `TagInputEngine`）。
#[cfg(feature = "tag_input")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagInputSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub tags: &'a [&'a str],
    pub max_tags: u8,
    pub placeholder: &'a str,
    pub disabled: bool,
}

/// 78. 相連按鈕群組（共享邊界與圓角裁切）。
#[cfg(feature = "button_group")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonGroupSpec<'a> {
    pub labels: &'a [&'a str],
    pub active_index: Option<usize>,
    pub orientation: bricks_behavior::Orientation,
    pub attached: bool,
}

/// 79. 一鍵複製按鈕（具備已複製暫態回饋與無障礙公告）。
#[cfg(feature = "copy_button")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopyButtonSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub label: &'a str,
    pub copied_label: &'a str,
    pub copied: bool,
    pub disabled: bool,
}

/// 80. 語義文字連結（支援外連標記與底線策略）。
#[cfg(feature = "link")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkSpec<'a> {
    pub label: &'a str,
    pub external: bool,
    pub underline_always: bool,
    pub disabled: bool,
}

/// 81. 語義狀態徽章／數字氣泡（WCAG ≥ 4.5:1 保證）。
#[cfg(feature = "badge")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadgeSpec<'a> {
    pub label: &'a str,
    pub tone: SemanticTone,
    pub count: Option<u32>,
    pub dot_only: bool,
}

/// 82. 可關閉／可著色語義標籤（Tag）。
#[cfg(feature = "tag")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagSpec<'a> {
    pub label: &'a str,
    pub tone: SemanticTone,
    pub closable: bool,
    pub disabled: bool,
}

/// 83. 水平／垂直結構分隔線（可帶置中或起始文字標籤）。
#[cfg(feature = "divider")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DividerSpec<'a> {
    pub orientation: bricks_behavior::Orientation,
    pub label: Option<&'a str>,
    pub dashed: bool,
}

/// 84. 通用卡片容器（支援全部 12 種 `bricks_tokens::SurfaceStyle` 與獨立主題作用域）。
#[cfg(feature = "card")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardSpec<'a> {
    pub title: Option<&'a str>,
    pub subtitle: Option<&'a str>,
    pub scope: Option<bricks_tokens::ScopeId>,
    pub surface_override: Option<bricks_tokens::SurfaceStyle>,
    pub interactive: bool,
}

/// 85. 捲動視口容器（明確宣告捲軸寬度預算策略與方向）。
#[cfg(feature = "scroll_area")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollAreaSpec {
    pub mount: bricks_tokens::MountId,
    pub horizontal: bool,
    pub vertical: bool,
    pub reserve_gutter: bool,
}

/// 86. 非模態懸停／聚焦預覽卡（HoverCard，不搶焦點且支援延遲開關）。
#[cfg(feature = "hover_card")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoverCardSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub anchor: bricks_tokens::MountId,
    pub title: &'a str,
    pub open: bool,
    pub open_delay_ms: u16,
    pub close_delay_ms: u16,
}

/// 87. 破壞性確認對話框（AlertDialog：停用外部點擊關閉，強制顯式確認或取消）。
#[cfg(feature = "alert_dialog")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlertDialogSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub scope: Option<bricks_tokens::ScopeId>,
    pub title: &'a str,
    pub description: &'a str,
    pub cancel_label: &'a str,
    pub confirm_label: &'a str,
    pub destructive: bool,
}

/// 88. 鍵盤快捷鍵鍵帽標示（Kbd）。
#[cfg(feature = "kbd")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KbdSpec<'a> {
    pub keys: &'a [&'a str],
}

/// 89. 無限捲動載入哨兵（對接 `InfiniteScrollEngine`：單一在途、失敗明確重試與 `CollectionRevision` 守門）。
#[cfg(feature = "infinite_scroll")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InfiniteScrollSpec<'a> {
    pub mount: bricks_tokens::MountId,
    pub loading: bool,
    pub has_more: bool,
    pub failed: bool,
    pub loading_label: &'a str,
    pub exhausted_label: &'a str,
    pub retry_label: &'a str,
}
