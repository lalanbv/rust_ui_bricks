//! Rust UI Bricks 純 Rust 元件規格目錄（整合 23 套現代開源庫、V5 風格／遊戲／自定義、V6 十庫精粹、V7/V8 全組件統一註冊表共 89 種零孤兒元件）、
//! 十大領域分類、0GC 無障礙節點投影（AccessKit/AT-SPI/WAI-ARIA）、宿主能力矩陣，以及「設定中心（MVP）」與「紀錄瀏覽器（MVU）」純 Rust 參考應用實作。

#![cfg_attr(not(feature = "full"), no_std)]
#![forbid(unsafe_code)]

// 宿主透過同一個相依即可建立識別、選擇外觀並使用已選元件的行為。
#[cfg(feature = "bricks-behavior")]
pub use bricks_behavior as behavior;
#[cfg(any(feature = "data_list", feature = "data_table"))]
pub use bricks_list_data as list;
pub use bricks_resolve::style;
pub use bricks_tokens as tokens;

#[cfg(feature = "registry")]
pub mod a11y;
#[cfg(feature = "full")]
pub mod apps;
#[cfg(any(feature = "date_picker", feature = "date_range_picker"))]
mod calendar;
#[cfg(feature = "date_range_picker")]
pub use calendar::DateRangeState;
#[cfg(feature = "date_picker")]
pub use calendar::DateState;
#[cfg(any(feature = "date_picker", feature = "date_range_picker"))]
pub use calendar::{
    CalendarAction, CalendarChange, CalendarEditor, CalendarLayout, CalendarState, CalendarText,
    CalendarTile,
};
#[cfg(any(feature = "segmented_control", feature = "number_stepper"))]
mod adjust;
#[cfg(feature = "number_stepper")]
pub use adjust::NumberState;
#[cfg(feature = "segmented_control")]
pub use adjust::SegmentState;
#[cfg(any(feature = "segmented_control", feature = "number_stepper"))]
pub use adjust::{AdjustAction, AdjustEditor, AdjustHold, AdjustTile, Adjustment};
#[cfg(any(feature = "range_slider", feature = "rate"))]
mod scale;
#[cfg(feature = "rate")]
pub use scale::RatingState;
#[cfg(feature = "range_slider")]
pub use scale::{RangeState, range_points};
#[cfg(any(feature = "range_slider", feature = "rate"))]
pub use scale::{
    ScaleChange, ScaleDrag, ScaleEditor, ScaleField, ScaleHandle, ScaleKey, ScaleValue,
};
pub mod catalog;
#[cfg(feature = "combobox")]
mod combobox;
#[cfg(feature = "combobox")]
pub use combobox::{
    ChoiceIdentity, ChoiceIssue, ChoiceProposal, ChoiceReview, ComboboxAction, ComboboxCatalog,
    ComboboxPage, ComboboxState, ControlledCombobox,
};
#[cfg(feature = "full")]
pub use combobox::{ComboboxJobs, SearchJob};
mod controlled;
#[cfg(feature = "otp_input")]
mod otp;
#[cfg(feature = "otp_input")]
pub use otp::{OtpChange, OtpEditor, OtpLayout, OtpPhase, OtpState, OtpSubmission};
mod portable;
pub use controlled::{Control, EditError, EditStamp, Proposal};
#[cfg(any(feature = "filter_chip", feature = "empty_state"))]
mod search;
#[cfg(any(feature = "filter_chip", feature = "empty_state"))]
pub use search::{SearchAction, SearchCounts};
mod inputs;
#[cfg(feature = "password")]
pub use inputs::PasswordText;
#[cfg(feature = "select")]
pub use inputs::SelectOptions;
#[cfg(feature = "switch")]
pub use portable::SwitchPlan;
pub use portable::{Component, Interaction};
#[cfg(any(
    feature = "checkbox",
    feature = "switch",
    feature = "radio_group",
    feature = "filter_chip"
))]
pub mod choice;
#[cfg(feature = "currency_swap")]
pub mod exchange;
#[cfg(feature = "currency_swap")]
pub use exchange::{AmountText, ExchangeRate};
#[cfg(feature = "registry")]
pub mod host;
#[cfg(feature = "number_stepper")]
pub mod number_stepper;
#[cfg(feature = "number_stepper")]
pub use number_stepper::{NumberChange, NumberStep};
#[cfg(feature = "full")]
pub mod presentation;
#[cfg(feature = "full")]
pub mod record_detail;
#[cfg(feature = "full")]
pub use record_detail::{PickupStatus, RecordInfo};
#[cfg(feature = "full")]
pub mod record_filters;
#[cfg(feature = "full")]
pub use record_filters::{PickupRange, RecordFacet, RecordFilters, RecordScope, StatText};
#[cfg(feature = "full")]
pub mod record_table;
#[cfg(feature = "full")]
pub use record_table::RecordColumn;
#[cfg(feature = "registry")]
pub mod registry;
#[cfg(feature = "full")]
pub mod selection;
#[cfg(feature = "full")]
pub use selection::RecordSummary;

#[cfg(feature = "registry")]
pub use a11y::{A11yNodeSnapshot, A11yRole, A11yStateFlags, LivePoliteness};
pub use catalog::*;
#[cfg(any(
    feature = "checkbox",
    feature = "switch",
    feature = "radio_group",
    feature = "filter_chip"
))]
pub use choice::{Checked, ChoiceChange, ChoiceKind, ChoiceSpec};
#[cfg(feature = "registry")]
pub use host::{CapabilityFlags, CapabilityRecord, EcosystemHost, HostKind};
#[cfg(feature = "registry")]
pub use registry::{
    COMPONENT_REGISTRY, ComponentCategory, ComponentDescriptor, ComponentKind, ComponentTier,
    FallbackStrategy, HostSupportLevel, collect_by_category, count_in_category, count_in_tier,
    descriptor_of, evaluate_host_support, find_by_id,
};
#[cfg(feature = "tooltip")]
pub mod tooltip;
#[cfg(feature = "tooltip")]
pub use tooltip::{TooltipInput, TooltipPlan, TooltipState};
