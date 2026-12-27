//! 每個規格只實作自己的樣式查詢。以靜態分派取得具體樣式，毋須掃描註冊表或建立宿主物件。
use crate::style::{self, ComponentVariant, StyleQuery, Styles};

/// <summary>宿主在本輪觀察到的互動。容器停用時不能由子元件重新啟用。</summary>
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interaction {
    pub hovered: bool,
    pub pressed: bool,
    pub focus_visible: bool,
    pub selected: bool,
    pub disabled: bool,
    pub busy: bool,
    pub invalid: bool,
}

impl Interaction {
    /// <summary>按鈕與輸入欄位共用的優先順序。忙碌可保留焦點，停用清除焦點與指標狀態。</summary>
    pub const fn query(self, variant: ComponentVariant) -> StyleQuery {
        StyleQuery {
            hovered: self.hovered && !self.disabled && !self.busy,
            pressed: self.pressed && !self.disabled && !self.busy,
            focus_visible: self.focus_visible && !self.disabled,
            selected: self.selected,
            disabled: self.disabled,
            busy: self.busy && !self.disabled,
            invalid: self.invalid,
            ..StyleQuery::button(variant)
        }
    }

    /// <summary>輸入錯誤與容器停用狀態各自保留，錯誤框不會被懸停覆寫。</summary>
    pub fn field(
        self,
        styles: Styles<'_>,
        disabled: bool,
        invalid: bool,
    ) -> style::AssembledFieldStyle {
        let state = Self {
            disabled: self.disabled || disabled,
            invalid: self.invalid || invalid,
            ..self
        };
        styles.field(StyleQuery {
            widget: style::WidgetKind::TextField,
            ..state.query(ComponentVariant::Secondary)
        })
    }

    /// <summary>適用於開關、核取與滑桿等控制項。選取值由應用持有。</summary>
    pub fn control(
        self,
        styles: Styles<'_>,
        selected: bool,
        disabled: bool,
    ) -> style::AssembledControlStyle {
        let disabled = self.disabled || disabled;
        styles.control(selected, disabled, self.focus_visible && !disabled)
    }
}

/// <summary>可供外部規格實作的靜態介面。複合元件只回傳根部位樣式，子部位自行查詢。</summary>
pub trait Component {
    /// <summary>內建識別沿用圖鑑名稱。擴充元件可使用自己的命名空間。</summary>
    const ID: &'static str;
    type Style: Copy;

    /// <summary>使用已選定的作用域與環境，回傳可直接映射到宿主的固定大小樣式。</summary>
    fn style(&self, styles: Styles<'_>, interaction: Interaction) -> Self::Style;
}

// 功能名同時產生穩定識別。條件編譯在型別解析之前生效，關閉元件時連實作都不存在。
macro_rules! components {
    ($paint:ident, |$item:ident, $styles:ident, $state:ident| $resolve:expr;
        $($key:literal => $spec:ident $(<$life:lifetime>)?),+ $(,)?) => {
        $(
            #[cfg(feature = $key)]
            impl Component for crate::$spec $(<$life>)? {
                const ID: &'static str = concat!("bricks.", $key);
                type Style = style::$paint;
                /// <summary>只查詢本元件的部位，保留規格值與宿主的暫態輸入。</summary>
                #[inline]
                fn style(&self, $styles: Styles<'_>, $state: Interaction) -> Self::Style {
                    let $item = self;
                    $resolve
                }
            }
        )+
    };
}

components!(AssembledButtonStyle, |item, styles, state| {
    let state = Interaction {
        disabled: state.disabled || item.disabled || !item.valid(),
        busy: state.busy || item.busy,
        ..state
    };
    let mut paint = styles.button(state.query(item.variant));
    paint.min_height_px = match item.size {
        crate::ButtonSize::Sm => paint.min_height_px.saturating_sub(6).max(28),
        crate::ButtonSize::Md => paint.min_height_px,
        crate::ButtonSize::Lg => paint.min_height_px.saturating_add(8),
    };
    paint
}; "button" => ButtonSpec<'_>);
components!(AssembledButtonStyle, |item, styles, state| {
    let state = Interaction {disabled: state.disabled || item.disabled, ..state};
    styles.button(state.query(ComponentVariant::Quiet))
}; "link" => LinkSpec<'_>, "copy_button" => CopyButtonSpec<'_>);
components!(AssembledButtonStyle, |item, styles, state| {
    let state = Interaction {selected: item.pressed, ..state};
    styles.button(state.query(ComponentVariant::Soft))
}; "filter_chip" => FilterChipSpec<'_>);

components!(AssembledFieldStyle, |item, styles, state| state.field(styles, item.disabled, item.error.is_some());
    "text_field" => TextFieldSpec<'_>);
components!(AssembledFieldStyle, |item, styles, state| state.field(styles, false, item.unresolved);
    "combobox" => ComboboxSpec<'_>);
components!(AssembledFieldStyle, |item, styles, state| state.field(styles, !item.editable(), false);
    "textarea" => TextareaSpec<'_>, "password" => PasswordSpec<'_>);
components!(AssembledFieldStyle, |item, styles, state| state.field(styles, item.disabled, false);
    "select" => SelectSpec<'_>,
    "tag_input" => TagInputSpec<'_>, "cascader" => CascaderSpec<'_>, "otp_input" => OtpInputSpec<'_>,
    "date_picker" => DatePickerSpec<'_>, "date_range_picker" => DateRangePickerSpec<'_>,
    "time_picker" => TimePickerSpec<'_>, "upload" => UploadSpec<'_>);
components!(AssembledFieldStyle, |item, styles, state| state.field(styles, !item.operable(), false);
    "number_stepper" => NumberStepperSpec<'_>);
components!(AssembledFieldStyle, |item, styles, state| state.field(styles, item.disabled, item.drag_reject);
    "dropzone" => DropzoneSpec<'_>);

components!(AssembledControlStyle, |item, styles, state| state.control(styles, item.checked, state.busy || !item.operable());
    "switch" => SwitchSpec<'_>);
components!(AssembledControlStyle, |item, styles, state| state.control(styles, item.checked || item.indeterminate, state.busy || !item.operable());
    "checkbox" => CheckboxSpec<'_>);
components!(AssembledControlStyle, |item, styles, state| state.control(styles, state.selected, item.disabled);
    "range_slider" => RangeSliderSpec<'_>);
components!(AssembledControlStyle, |item, styles, state| state.control(styles, state.selected, state.busy || !item.operable());
    "radio_group" => RadioGroupSpec<'_>, "slider" => SliderSpec<'_>);
components!(AssembledControlStyle, |_item, styles, state| state.control(styles, state.selected, false);
    "button_group" => ButtonGroupSpec<'_>, "segmented_control" => SegmentedControlSpec<'_>,
    "rate" => RateSpec<'_>, "tabs" => TabsSpec<'_>, "pagination" => PaginationSpec,
    "stepper" => StepperSpec<'_>, "seat_map" => SeatMapSpec<'_>, "split_pane" => SplitPaneSpec);

components!(AssembledBadgeStyle, |item, styles, _state| styles.badge(item.tone);
    "badge" => BadgeSpec<'_>, "progress" => ProgressSpec<'_>, "hud_bar" => HudBarSpec<'_>,
    "callout" => CalloutSpec<'_>, "toast" => ToastSpec<'_>, "avatar" => AvatarSpec<'_>,
    "result" => ResultSpec<'_>, "stat_card" => StatCardSpec<'_>);
components!(AssembledBadgeStyle, |item, styles, state| styles.badge(if state.disabled || item.disabled {
    crate::SemanticTone::Neutral
} else {
    item.tone
}); "tag" => TagSpec<'_>);
components!(AssembledBadgeStyle, |item, styles, _state| styles.badge(item.badge_tone);
    "number_flow" => NumberFlowSpec<'_>);

components!(AssembledOverlayStyle, |_item, styles, _state| styles.overlay();
    "dialog" => DialogSpec<'_>, "alert_dialog" => AlertDialogSpec<'_>, "drawer" => DrawerSpec<'_>,
    "popover" => PopoverSpec<'_>, "tooltip" => TooltipSpec<'_>, "hover_card" => HoverCardSpec<'_>,
    "floating_arrow" => FloatingArrowSpec<'_>, "action_sheet" => ActionSheetSpec<'_>,
    "menu" => MenuSpec<'_>, "context_menu" => ContextMenuSpec<'_>, "command_palette" => CommandPaletteSpec<'_>,
    "sonner_stack" => SonnerStackSpec, "achievement_toast" => AchievementToastSpec<'_>);

components!(AssembledSurfaceStyle, |item, styles, _state| styles.surface_with(item.surface_override.unwrap_or(styles.scope.surface));
    "card" => CardSpec<'_>);
components!(AssembledSurfaceStyle, |_item, styles, _state| styles.surface();
    "kbd" => KbdSpec<'_>, "breadcrumb" => BreadcrumbSpec<'_>, "accordion" => AccordionSpec<'_>,
    "tree" => TreeSpec<'_>, "data_list" => DataListSpec<'_>, "data_table" => DataTableSpec<'_>,
    "price_trend_card" => PriceTrendCardSpec<'_>, "timeline" => TimelineSpec<'_>,
    "skeleton" => SkeletonSpec, "empty_state" => EmptyStateSpec<'_>, "weather_card" => WeatherCardSpec<'_>,
    "currency_swap" => CurrencySwapSpec<'_>, "sortable_list" => SortableListSpec<'_>,
    "carousel" => CarouselSpec<'_>, "transfer" => TransferSpec<'_>, "pull_refresh" => PullRefreshSpec<'_>,
    "swipe_cell" => SwipeCellSpec<'_>, "infinite_scroll" => InfiniteScrollSpec<'_>,
    "divider" => DividerSpec<'_>, "scroll_area" => ScrollAreaSpec, "color_picker" => ColorPickerSpec<'_>,
    "background_editor" => BackgroundEditorSpec<'_>, "image_frame" => ImageFrameSpec<'_>,
    "zone_container" => ZoneContainerSpec<'_>, "block_widget" => BlockWidgetSpec<'_>,
    "minimap_radar" => MinimapRadarSpec<'_>, "inventory_slot" => InventorySlotSpec<'_>,
    "quest_tracker" => QuestTrackerSpec<'_>, "dialogue_box" => DialogueBoxSpec<'_>,
    "skill_hotbar" => SkillHotbarSpec<'_>, "leaderboard" => LeaderboardSpec<'_>,
    "comic_panel" => ComicPanelSpec<'_>, "speech_bubble" => SpeechBubbleSpec<'_>,
    "character_card" => CharacterCardSpec<'_>);

#[cfg(feature = "button")]
impl<'a> crate::ButtonSpec<'a> {
    /// <summary>以穩定掛載與動作建立中型主按鈕。換標籤或切換外觀不會改變身分。</summary>
    pub const fn new(
        mount: crate::tokens::MountId,
        action: crate::tokens::ActionId,
        label: &'a str,
    ) -> Self {
        Self {
            mount,
            action,
            label,
            scope: None,
            shortcut_hint: None,
            variant: ComponentVariant::Primary,
            size: crate::ButtonSize::Md,
            disabled: false,
            busy: false,
        }
    }

    /// <summary>錯誤掛載、保留動作與無可讀名稱的按鈕不接受啟動。</summary>
    fn valid(&self) -> bool {
        self.mount.is_valid() && self.action.is_valid() && !self.label.trim_start().is_empty()
    }

    /// <summary>只在可操作時交付動作。延遲交付時由宿主再核對視窗及掛載世代。</summary>
    pub fn activation(&self) -> Option<crate::tokens::ActionId> {
        (self.valid() && !self.disabled && !self.busy).then_some(self.action)
    }
}

#[cfg(feature = "switch")]
impl<'a> crate::SwitchSpec<'a> {
    /// <summary>由應用提供本輪正式值。宿主接收變更意圖後再送回新值。</summary>
    pub const fn new(mount: crate::tokens::MountId, label: &'a str, checked: bool) -> Self {
        Self {
            mount,
            label,
            checked,
            disabled: false,
        }
    }
}

/// <summary>兩種宿主共用的開關外觀與單次變更。文字和圓鈕分別依所在底色取前景。</summary>
#[cfg(feature = "switch")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwitchPlan {
    pub track: crate::tokens::Color,
    pub edge: crate::tokens::Color,
    pub thumb: crate::tokens::Color,
    pub label: crate::tokens::Color,
    pub focus: Option<crate::tokens::Color>,
    pub min_height_px: u16,
    pub change: Option<crate::ChoiceChange>,
}

#[cfg(feature = "switch")]
impl crate::SwitchSpec<'_> {
    /// <summary>繪製和接收舊票時同樣檢查可讀名稱，避免空白項保留輸入資格。</summary>
    pub(crate) fn operable(&self) -> bool {
        !self.disabled && self.mount.is_valid() && !self.label.trim_start().is_empty()
    }

    /// <summary>應用確認接受本輪操作時才呼叫。重驗掛載、種類、原值和目標值，拒絕時保留原狀。</summary>
    pub fn apply(&mut self, change: crate::ChoiceChange) -> bool {
        if !crate::ChoiceSpec::from(*self).accepts(change) {
            return false;
        }
        self.checked = change.desired;
        true
    }

    /// <summary>先合併容器停用與掛載檢查，再依同一份狀態決定外觀和輸入資格。</summary>
    pub fn plan(self, styles: Styles<'_>, state: Interaction) -> SwitchPlan {
        let mut choice = crate::ChoiceSpec::from(self);
        choice.disabled |= state.disabled || state.busy;
        let disabled = choice.disabled;
        let paint = state.control(styles, self.checked, disabled);
        let pal = styles.scope.palette(styles.appearance.mode);
        let strong = styles.appearance.high_contrast || styles.appearance.forced_colors;
        SwitchPlan {
            track: paint.track_background,
            edge: if strong {
                pal.text
            } else if self.checked && !disabled {
                paint.active_fill
            } else {
                paint.thumb_border
            },
            thumb: if self.checked && !disabled {
                pal.on_accent
            } else {
                pal.sub
            },
            label: if disabled { pal.sub } else { pal.text },
            focus: paint.focus_ring,
            min_height_px: paint.min_tap_px,
            change: choice.activate(),
        }
    }
}

#[cfg(feature = "badge")]
impl<'a> crate::BadgeSpec<'a> {
    /// <summary>預設顯示文字，數量為零時仍會呈現明確的零。</summary>
    pub const fn new(label: &'a str, tone: crate::SemanticTone) -> Self {
        Self {
            label,
            tone,
            count: None,
            dot_only: false,
        }
    }
}

#[cfg(feature = "badge")]
impl core::fmt::Display for crate::BadgeSpec<'_> {
    /// <summary>直接寫入呼叫端提供的文字緩衝。僅顯示圓點時也保留完整的可讀名稱。</summary>
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.label)?;
        if let Some(count) = self.count {
            if !self.label.is_empty() {
                f.write_str(" ")?;
            }
            write!(f, "{count}")?;
        }
        Ok(())
    }
}
