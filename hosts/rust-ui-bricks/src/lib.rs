//! 鏽磚原生 Rust 桌面元件庫。從單一套件取得視窗、自動排版元件、主題和底層控制模型。
//!
//! ~~~no_run
//! use rust_ui_bricks::prelude::*;
//!
//! /// <summary>應用持有自己的資料，框架負責視窗、事件、樣式與重繪。</summary>
//! fn main() -> AppResult {
//!     let mut enabled = true;
//!     run("工作區", move |ui| {
//!         ui.card("preferences", |card| {
//!             card.title("訊息設定");
//!             card.switch("到期提醒", &mut enabled);
//!         });
//!     })
//! }
//! ~~~
#![forbid(unsafe_code)]
// 圖鑑中的範例同時也是外部專案的完整來源，兩種編譯位置共用公開套件名稱。
extern crate self as rust_ui_bricks;
pub mod svg;
mod vector_preview;
pub use bricks_svg::include_svg;
pub use vector_preview::{VectorPreview, preview_range};
#[cfg(feature = "catalog")]
pub mod catalog;
#[cfg(feature = "settings")]
pub mod desktop;
#[cfg(feature = "settings")]
mod workspace;
#[cfg(feature = "settings")]
pub use desktop::{RecordBrowser, SettingsCenter, run_records, run_settings};
#[cfg(feature = "settings")]
pub use workspace::Workspace;
mod brand;
pub use brand::{BrandLogo, brand_mark, branded_viewport};
mod canvas;
pub use canvas::Canvas;
mod input;
pub use input::Input;
// 跨宿主診斷起點。精簡開發包保留畫布和輸入，省略其他框架及重播工具。
#[cfg(feature = "acceptance")]
pub mod acceptance;
#[cfg(feature = "gtk")]
pub mod gtk;
#[cfg(feature = "iced")]
pub mod ice;
#[cfg(feature = "gpui")]
pub mod zed;
// 跨宿主診斷終點。
mod actions;
mod board;
pub use board::Board;
#[cfg(feature = "settings")]
pub use board::BoardStore;
mod agenda;
pub use agenda::{AgendaIcon, AgendaItem};
mod design;
mod feedback;
mod gestures;
mod hierarchy;
mod panels;
pub use panels::{MenuDecoration, modal_access};
mod play;
pub use hierarchy::TreeEvent;
pub use play::DialogueEvent;
mod rows;
pub use rows::{ListEvent, ListRow};
mod cards;
mod carousel;
pub use bricks_components::{
    AmountText, ButtonGroupSpec, ContextMenuSpec, CurrencySwapSpec, ExchangeRate, KbdSpec,
    LinkSpec, PriceTrendCardSpec, SemanticTone, WeatherCardSpec,
};
pub use bricks_tokens::MountId;
pub use cards::WeatherIcon;
mod options;
pub use options::OptionTile;
mod icons;
mod layout;
mod navigation;
pub use icons::Icon;
pub use navigation::{NavAction, NavBar, NavItem};
mod commands;
pub use commands::{Command, CommandPalette};
mod disclosure;
mod fields;
mod numeric;
mod picker;
pub mod remote;
mod search;
pub use bricks_components::Checked;
pub use fields::{FieldFeedback, TagEditor};
pub use picker::Picker;
mod documents;
pub use documents::{Document, DocumentError, DocumentSource, Documents, DropEvent};
mod flow;
pub use flow::AnimatedNumber;
mod tooltip;
pub use tooltip::tooltip_plan;
mod notices;
mod order;
pub use order::OrderEvent;
mod table;
pub use notices::Notices;
pub use table::{Cell, Table};
mod glass;
pub mod skin;
mod surface;
pub use bricks_tokens::GlassStyle;
pub use carousel::{Cover, Slide};
pub use surface::CardStyle;
mod view;
mod widgets;
/// <summary>完整桌面套件直接提供五種彈層的外觀與量測同步，無需再引入第二個套件。</summary>
#[cfg(feature = "settings")]
pub use bricks_adapters::overlay as overlay_style;
/// 開啟預設設定功能時可從套件直接載入主題檔並管理發布。
#[cfg(feature = "settings")]
pub use bricks_adapters::theme;
#[cfg(feature = "settings")]
pub use bricks_adapters::{DragCursor, DragDecoration, RecipeError};
pub use bricks_behavior as behavior;
/// <summary>五類浮層共用的身分、開關、捲動與交接。一般控制項仍可直接使用 View 的自動排版方法。</summary>
pub use bricks_behavior::overlay::dialog as overlays;
pub use bricks_components as components;
pub use bricks_egui as controls;
pub use bricks_list_data as list;
pub use bricks_tokens as tokens;
pub use eframe;
pub use egui;
pub use view::{Theme, View};
pub use widgets::DateEvent;
pub mod prelude {
    pub use crate::Board;
    pub use crate::DialogueEvent;
    pub use crate::GlassStyle;
    pub use crate::MenuDecoration;
    pub use crate::TreeEvent;
    pub use crate::behavior::{
        CalendarEngine, CalendarMode, CivilDate, ComboboxOption, NumberFlowEngine, Orientation,
        OtpEngine, OtpPattern, Placement, RangeSliderEngine, RateEngine, SeatMapEngine, SeatState,
        SeatTier, SortableEngine, StepperEngine, TimePickerEngine,
    };
    pub use crate::behavior::{
        InfiniteScrollEngine, InfiniteScrollPhase, PullRefreshEngine, PullRefreshPhase,
        SwipeCellEngine, SwipeSide, TransferEngine, TransferPane,
    };
    pub use crate::behavior::{MenuItemSpec, StepStatus, TreeCheckState, TreeEngine};
    pub use crate::components::{
        AchievementToastSpec, BubbleKind, CharacterCardSpec, ComicPanelSpec, DialogueBoxSpec,
        HudBarSpec, ImageFrameSpec, InventorySlotSpec, ItemRarity, LeaderboardSpec,
        MinimapRadarSpec, QuestTrackerSpec, SkillHotbarSpec, SpeechBubbleSpec,
    };
    pub use crate::components::{
        AlertDialogSpec, AvatarSpec, BreadcrumbSpec, CalloutSpec, HoverCardSpec, ResultSpec,
        SearchAction, SearchCounts, SkeletonSpec, TimelineItemSpec, TimelineSpec,
    };
    pub use crate::components::{
        DateRangeState, DateState, NumberState, NumberStepperSpec, RangeSliderSpec, RangeState,
        RateSpec, RatingState, SegmentState, SegmentedControlSpec,
    };
    pub use crate::skin::Palette;
    pub use crate::tokens::{
        BackgroundSpec, Color, ImageAssetId, ImageFit, ImageLayerSpec, PatternKind, StyleArchetype,
    };
    pub use crate::tokens::{BrandPreset, Density, RadiusScale, SurfaceStyle, ThemeMode};
    pub use crate::tokens::{CollectionRevision, RequestId};
    pub use crate::{
        AgendaIcon, AgendaItem, AmountText, AnimatedNumber, AppResult, ButtonGroupSpec, CardStyle,
        Cell, Checked, Command, CommandPalette, ContextMenuSpec, Cover, CurrencySwapSpec,
        DateEvent, Document, DocumentError, DocumentSource, Documents, DropEvent, ExchangeRate,
        Icon, KbdSpec, LinkSpec, ListEvent, ListRow, MountId, NavAction, NavBar, NavItem, Notices,
        OptionTile, OrderEvent, Picker, PriceTrendCardSpec, SemanticTone, Slide, Table, TagEditor,
        Theme, View, WeatherCardSpec, WeatherIcon, run, show, show_styled,
    };
    #[cfg(feature = "settings")]
    pub use crate::{
        BoardStore, RecordBrowser, SettingsCenter, Workspace, run_records, run_settings,
    };
    pub use crate::{BrandLogo, VectorPreview, brand_mark, include_svg, run_styled, svg};
}
pub type AppResult = eframe::Result;
struct Window<F> {
    draw: F,
    theme: Theme,
    base: Option<skin::Palette>,
    preview: Option<Theme>,
}
impl<F: FnMut(&mut View<'_>)> eframe::App for Window<F> {
    /// <summary>視窗的一次輸入與繪製。業務資料由呼叫端閉包持有。</summary>
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(base) = self.base {
            show_styled(ctx, base, &mut self.preview, &mut self.draw);
        } else {
            show(ctx, &mut self.theme, &mut self.draw);
        }
    }
}
/// <summary>表單與完整工作區使用相同的初始視窗尺寸。</summary>
fn window_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: crate::branded_viewport()
            .with_inner_size([1120., 760.])
            .with_min_inner_size([360., 400.]),
        ..Default::default()
    }
}
/// <summary>建立無網頁依賴的原生視窗，預設為冰川清透。事件迴圈在視窗關閉後返回。</summary>
pub fn run(title: &str, draw: impl FnMut(&mut View<'_>) + 'static) -> AppResult {
    window(title, None, draw)
}
/// <summary>以應用指定的完整品牌、明暗、材質、圓角及密度啟動視窗。無須啟用工作區或讀取檔案。</summary>
pub fn run_styled(
    title: &str,
    palette: skin::Palette,
    draw: impl FnMut(&mut View<'_>) + 'static,
) -> AppResult {
    window(title, Some(palette), draw)
}
/// <summary>共用視窗與字型初始化。獨立樣式及一般主題共用原生事件迴圈。</summary>
fn window(
    title: &str,
    base: Option<skin::Palette>,
    draw: impl FnMut(&mut View<'_>) + 'static,
) -> AppResult {
    eframe::run_native(
        title,
        window_options(),
        Box::new(move |cc| {
            skin::fonts(&cc.egui_ctx);
            Ok(Box::new(Window {
                draw,
                theme: Theme::default(),
                base,
                preview: None,
            }))
        }),
    )
}
/// <summary>已有原生事件迴圈時，每幀可直接呼叫此入口。建立上下文時先執行一次 skin::fonts。</summary>
pub fn show(ctx: &egui::Context, theme: &mut Theme, draw: impl FnOnce(&mut View<'_>)) {
    let t = theme.palette();
    page(ctx, theme, t, "root", draw);
}

/// <summary>使用已保存的品牌與材質。選擇內建配色只修改暫時值，清除後即可切回工作區外觀。</summary>
pub fn show_styled(
    ctx: &egui::Context,
    base: skin::Palette,
    preview: &mut Option<Theme>,
    draw: impl FnOnce(&mut View<'_>),
) {
    let t = preview.map_or(base, Theme::palette);
    page(ctx, preview, t, "root", |ui| {
        // 暫時預覽另一組配色時，保留原工作區的減少動效要求。
        if base.reduce_in_scope() {
            ui.native().style_mut().animation_time = 0.;
        }
        draw(ui);
    });
}

/// <summary>同一視窗各頁用不同的穩定鍵保留捲動位置與輸入焦點。</summary>
pub fn show_section(
    ctx: &egui::Context,
    id: &str,
    base: skin::Palette,
    preview: &mut Option<Theme>,
    draw: impl FnOnce(&mut View<'_>),
) {
    page(ctx, preview, base, id, draw);
}
/// <summary>根頁面一次取得完整色盤，捲動區、頁首和子控制項不會出現不同輪的外觀。</summary>
fn page(
    ctx: &egui::Context,
    theme: &mut dyn view::ThemeTarget,
    t: skin::Palette,
    id: &str,
    draw: impl FnOnce(&mut View<'_>),
) {
    // 寬度和高度分別決定頁邊距。短視窗盡量保留可操作的垂直空間，寬窗限制閱讀行長。
    let area = ctx.available_rect();
    let horizontal = if area.width() < 600. { 12 } else { 20 };
    let vertical = if area.height() < 480. { 8 } else { horizontal };
    t.central_panel(ctx, egui::Margin::symmetric(horizontal, vertical), |ui| {
        // 使用浮點內容矩形置中，避免超寬螢幕受整數邊距上限影響。
        let mut bounds = ui.max_rect();
        let inset = ((bounds.width() - 1440.) / 2.).max(0.).floor();
        bounds.min.x += inset;
        bounds.max.x -= inset;
        let mut content = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(bounds));
        egui::ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink([false, false])
            .show(&mut content, |ui| {
                let mut page = View::using(ui, theme, t);
                draw(&mut page);
            });
    });
}

mod snapshot;
pub use snapshot::{prepare_capture_input, snapshot, write_png};
