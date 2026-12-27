//! Rust UI Bricks 線性生命週期、互動仲裁、表單／組合框、彈層定位、直接操作與動效行為引擎。
//!
//! 所有熱路徑狀態轉換皆為確定性固定容量零配置（0GC），無任何外部依賴與 `unsafe`。

#![cfg_attr(not(feature = "full"), no_std)]
#![forbid(unsafe_code)]

#[cfg(feature = "full")]
pub mod button;
#[cfg(feature = "calendar")]
pub mod calendar;
#[cfg(feature = "carousel")]
pub mod carousel;
#[cfg(feature = "combobox")]
pub mod combobox;
#[cfg(feature = "command")]
pub mod command;
#[cfg(feature = "full")]
pub mod completion;
#[cfg(any(
    feature = "segmented_control",
    feature = "stepper",
    feature = "pagination",
    feature = "rate",
    feature = "time_picker",
    feature = "range_slider",
    feature = "transfer",
    feature = "tag_input"
))]
pub mod controls;
#[cfg(feature = "dropzone")]
pub mod dropzone;
#[cfg(feature = "full")]
pub mod focus;
#[cfg(feature = "full")]
pub mod form;
#[cfg(any(
    feature = "pull_refresh",
    feature = "swipe_cell",
    feature = "infinite_scroll"
))]
pub mod gesture;
#[cfg(feature = "full")]
pub mod history;
#[cfg(feature = "layout")]
pub mod layout;
#[cfg(feature = "manipulation")]
pub mod manipulation;
#[cfg(feature = "slider")]
mod slider;
#[cfg(feature = "slider")]
pub use slider::snap_slider_value;
#[cfg(feature = "full")]
pub mod motion;
#[cfg(any(
    feature = "tabs",
    feature = "accordion",
    feature = "menu",
    feature = "toast",
    feature = "orientation"
))]
pub mod navigation;
#[cfg(feature = "number_flow")]
pub mod number_flow;
#[cfg(feature = "otp")]
pub mod otp;
#[cfg(feature = "overlay")]
pub mod overlay;
#[cfg(feature = "full")]
pub mod responsive;
#[cfg(feature = "full")]
pub mod runtime;
#[cfg(feature = "seatmap")]
pub mod seatmap;
#[cfg(feature = "full")]
pub mod shortcut;
#[cfg(feature = "full")]
pub mod snapshot;
#[cfg(feature = "full")]
pub use snapshot::{FrozenValues, SnapshotLease, SnapshotPool};
#[cfg(feature = "sonner")]
pub mod sonner;
#[cfg(feature = "sortable")]
pub mod sortable;
#[cfg(feature = "full")]
pub mod text;
#[cfg(feature = "tree")]
pub mod tree;

#[cfg(feature = "full")]
pub use button::{
    ActionSlot, ActionSlotState, ActivationTicket, ButtonAppearance, ButtonBinding, ButtonPlan,
    ButtonState, resolve_button,
};
#[cfg(feature = "calendar")]
pub use calendar::{
    CalendarCell, CalendarEngine, CalendarMode, CalendarNavKey, CivilDate, days_in_month,
    is_leap_year,
};
#[cfg(feature = "carousel")]
pub use carousel::{CarouselAlign, CarouselEngine, EdgeGesture, IndexChange, IndexChangeSource};
#[cfg(feature = "combobox")]
pub use combobox::{ComboboxDecision, ComboboxEngine, ComboboxOption, ComboboxPhase};
#[cfg(feature = "command")]
pub use command::{CommandItemRef, CommandPaletteEngine, RankedCommand, fuzzy_match_score};
#[cfg(feature = "full")]
pub use completion::{CompletionPool, CompletionTicket, Terminal};
#[cfg(any(
    feature = "segmented_control",
    feature = "stepper",
    feature = "pagination",
    feature = "rate",
    feature = "time_picker",
    feature = "range_slider",
    feature = "transfer",
    feature = "tag_input"
))]
pub use controls::*;
#[cfg(feature = "dropzone")]
pub use dropzone::{
    DropLocation, DropRejectionReason, DropzoneConfig, DropzoneEngine, DropzonePhase, EXT_ALL,
    EXT_ANY_IMAGE, EXT_CSV, EXT_JPEG, EXT_JSON, EXT_PDF, EXT_PNG, EXT_SVG, EXT_WEBP, ExternalDrop,
    UploadFilePhase, UploadFileRecord,
};
#[cfg(feature = "full")]
pub use focus::{FocusManager, FocusModality, FocusNode};
#[cfg(feature = "full")]
pub use form::{
    FieldMeta, FieldOwnership, FieldValidationState, FormEngine, SubmissionKey, SubmissionReview,
    SubmissionSnapshot, ValidationTicket,
};
#[cfg(any(
    feature = "pull_refresh",
    feature = "swipe_cell",
    feature = "infinite_scroll"
))]
pub use gesture::*;
#[cfg(feature = "full")]
pub use history::UndoRedoStack;
#[cfg(feature = "layout")]
pub use layout::{BlockKind, BlockRecord, LayoutPreset, ZoneLayoutEngine, ZoneRecord, ZoneSlot};
#[cfg(feature = "manipulation")]
pub use manipulation::{
    Capture, CoordinateSpace, DragAxis, DragFrame, DragPoint, DragPolicy, DropBounds, DropPosition,
    DropProposal, DropTarget, IndicatorGeometry, ManipulationEngine, ManipulationKind,
    ManipulationPhase, ManipulationTerminal, NormalizedPointer, PaneGroup, PaneKey, PaneSpec,
    PointerKind, PointerStep, ScrollRoom, Separator, SeparatorKey, SplitConstraints, SplitMode,
    SplitPreview, scroll_velocity, solve_split_pane,
};
#[cfg(feature = "full")]
pub use motion::{MotionPhase, MotionTimeline};
#[cfg(any(
    feature = "tabs",
    feature = "accordion",
    feature = "menu",
    feature = "toast",
    feature = "orientation"
))]
pub use navigation::*;
#[cfg(feature = "number_flow")]
pub use number_flow::{DigitRollSlot, NumberFlowEngine, NumberTrend};
#[cfg(feature = "otp")]
pub use otp::{OtpEngine, OtpEvent, OtpPattern};
#[cfg(feature = "overlay")]
pub use overlay::{
    ArrowPlan, DismissPolicy, DismissReason, FloatingMiddlewareInput, FloatingPlan, FloatingSide,
    FocusScope, HideStatus, LayerClass, Modality, OpenOverlayRequest, OpenTicket, OverlayArbiter,
    OverlayKind, OverlayRecord, Placement, PositionInput, PositionPlan, Rect, ScrollPolicy,
    compute_floating_position, solve_placement,
};
#[cfg(feature = "full")]
pub use responsive::{
    Breakpoint, GridPass, LayoutInput, ResponsiveGrid, ResponsivePlan, ScrollbarModel,
    solve_responsive_layout,
};
#[cfg(feature = "full")]
pub use runtime::{
    CleanupKind, CleanupTicket, CloseProgress, ComponentIntent, EmergencyInbox, HealthState,
    IntentSink, MountLifecycle, Runtime, RuntimeBudget, RuntimeState, ShutdownMonitor,
    ShutdownReport, WindowLifecycle, WindowSession,
};
#[cfg(feature = "seatmap")]
pub use seatmap::{SeatCell, SeatMapEngine, SeatState, SeatTier};
#[cfg(feature = "full")]
pub use shortcut::{
    KeyModifiers, ShortcutBinding, ShortcutContext, ShortcutKey, ShortcutRouter, ShortcutScope,
};
#[cfg(feature = "sonner")]
pub use sonner::{
    SonnerEngine, SonnerEntry, SonnerPosition, ToastLayoutSlot, ToastPhase, ToastTone,
};
#[cfg(feature = "sortable")]
pub use sortable::{
    AxisLock, CollisionStrategy, SortProposal, SortableEngine, SortablePhase, SortableSensor,
};
#[cfg(feature = "full")]
pub use text::{TEXT_BYTES, TextField, TextNotice, TextQueue, TextStamp};
#[cfg(feature = "tree")]
pub use tree::{TreeCheckState, TreeEngine, TreeLoadState, TreeNavKey, TreeNode};
