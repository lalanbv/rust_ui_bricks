//! iced 原生樣式閉包。投影於檢視建立時完成，繪製時只讀純值。
pub use bricks_components as components;
#[cfg(any(feature = "range_slider", feature = "rate"))]
mod scale;
#[cfg(feature = "range_slider")]
pub use scale::range_slider;
#[cfg(feature = "rate")]
pub use scale::rate;
#[cfg(any(feature = "segmented_control", feature = "number_stepper"))]
mod adjust;
#[cfg(feature = "number_stepper")]
pub use adjust::number_stepper;
#[cfg(feature = "segmented_control")]
pub use adjust::segmented_control;
#[cfg(any(feature = "date_picker", feature = "date_range_picker"))]
mod calendar;
#[cfg(feature = "date_picker")]
pub use calendar::date_picker;
#[cfg(feature = "date_range_picker")]
pub use calendar::date_range_picker;
#[cfg(feature = "otp_input")]
mod otp;
#[cfg(feature = "otp_input")]
pub use otp::otp_input;
#[cfg(any(
    feature = "checkbox",
    feature = "radio_group",
    feature = "slider",
    feature = "select",
    feature = "combobox",
    feature = "text_field",
    feature = "textarea",
    feature = "password"
))]
mod form;
#[cfg(any(
    feature = "checkbox",
    feature = "radio_group",
    feature = "slider",
    feature = "select",
    feature = "combobox",
    feature = "text_field",
    feature = "textarea",
    feature = "password"
))]
pub use form::*;
pub use iced;
#[cfg(any(feature = "button", feature = "switch", feature = "badge"))]
mod portable;
use bricks_tokens::Color;
#[cfg(any(feature = "button", feature = "switch", feature = "badge"))]
pub use portable::*;
#[cfg(feature = "full")]
mod number_stepper;
#[cfg(feature = "full")]
mod tooltip;
#[cfg(feature = "full")]
use bricks_adapters::{UniversalFrameTokens, iced::IcedAdapter};
#[cfg(feature = "full")]
use bricks_components::ButtonSpec;
#[cfg(feature = "full")]
use bricks_resolve::{PublishedTheme, StyleQuery};
#[cfg(feature = "full")]
use bricks_tokens::ScopeId;
#[cfg(feature = "full")]
use iced::{
    Background, Border, Theme,
    widget::{button as native_button, container, text_input},
};
#[cfg(feature = "full")]
pub use tooltip::{TooltipHandle, tooltip};

/// <summary>將 sRGB 通道交給宿主，保留未預乘透明度。</summary>
pub fn color(c: Color) -> iced::Color {
    iced::Color::from_rgba8(c.r, c.g, c.b, f32::from(c.a) / 255.)
}

/// <summary>目前視窗的樣式來源。</summary>
#[cfg(feature = "full")]
pub struct BricksStyle<'a> {
    theme: &'a PublishedTheme,
    scope: Option<ScopeId>,
    pub tokens: UniversalFrameTokens,
}

#[cfg(feature = "full")]
impl<'a> BricksStyle<'a> {
    /// <summary>借用視窗發布，支援局部作用域。</summary>
    pub fn new(adapter: &IcedAdapter, theme: &'a PublishedTheme, scope: Option<ScopeId>) -> Self {
        let tokens = adapter.project_universal(theme, scope, StyleQuery::text_field());
        Self {
            theme,
            scope,
            tokens,
        }
    }

    /// <summary>保留按壓、停用、懸停與鍵盤焦點外框，各狀態採相同發布。</summary>
    pub fn button(
        &self,
        spec: ButtonSpec<'_>,
        focused: bool,
    ) -> impl Fn(&Theme, native_button::Status) -> native_button::Style + use<> {
        let query = StyleQuery {
            scope: spec.scope.or(self.scope),
            disabled: spec.disabled,
            busy: spec.busy,
            focus_visible: focused,
            ..StyleQuery::button(spec.variant)
        };
        let active = self.theme.query_button(query);
        let hover = self.theme.query_button(StyleQuery {
            hovered: true,
            ..query
        });
        let press = self.theme.query_button(StyleQuery {
            pressed: true,
            ..query
        });
        let off = self.theme.query_button(StyleQuery {
            disabled: !spec.busy || spec.disabled,
            ..query
        });
        move |_, status| {
            let style = match status {
                native_button::Status::Active => active,
                native_button::Status::Hovered => hover,
                native_button::Status::Pressed => press,
                native_button::Status::Disabled => off,
            };
            native_button::Style {
                background: Some(Background::Color(color(style.background))),
                text_color: color(style.foreground),
                border: Border {
                    color: color(
                        style
                            .focus_ring
                            .or(style.border)
                            .unwrap_or(Color::TRANSPARENT),
                    ),
                    width: if style.focus_ring.is_some() { 2. } else { 1. },
                    radius: (style.radius_px as f32).into(),
                },
                ..Default::default()
            }
        }
    }

    /// <summary>輸入焦點和驗證狀態對應獨立的原生樣式。</summary>
    pub fn field(
        &self,
        invalid: bool,
    ) -> impl Fn(&Theme, text_input::Status) -> text_input::Style + use<> {
        let query = StyleQuery {
            scope: self.scope,
            invalid,
            ..StyleQuery::text_field()
        };
        let idle = self.theme.query_field(query);
        let focus = self.theme.query_field(StyleQuery {
            focus_visible: true,
            ..query
        });
        let off = self.theme.query_field(StyleQuery {
            disabled: true,
            ..query
        });
        let hover = self.theme.query_field(StyleQuery {
            hovered: true,
            ..query
        });
        let t = self.tokens;
        move |_, status| {
            let f = match status {
                text_input::Status::Active => idle,
                text_input::Status::Focused { .. } => focus,
                text_input::Status::Hovered => hover,
                text_input::Status::Disabled => off,
            };
            text_input::Style {
                background: Background::Color(color(f.background)),
                border: Border {
                    color: color(f.error_inner_border.or(f.focus_ring).unwrap_or(f.border)),
                    width: if f.focus_ring.is_some() { 2. } else { 1. },
                    radius: (f.radius_px as f32).into(),
                },
                value: color(f.foreground),
                icon: color(t.surface.subtext),
                placeholder: color(t.surface.subtext),
                selection: color(t.control.selected_tint),
            }
        }
    }

    /// <summary>投影卡片表面和內文。</summary>
    pub fn card(&self) -> container::Style {
        let s = self.tokens.surface;
        container::Style {
            background: Some(Background::Color(color(s.surface_background))),
            text_color: Some(color(s.text)),
            border: Border {
                color: color(s.border),
                width: f32::from(s.border_width_px),
                radius: (s.radius_px as f32).into(),
            },
            ..Default::default()
        }
    }
}

/// <summary>使用原生開關、核取方塊和單選按鈕。混合態附明確文字，勾選時仍以全選為目標。</summary>
#[cfg(feature = "full")]
pub fn choice<Message: Clone + 'static>(
    spec: bricks_components::ChoiceSpec<'_>,
    focused: bool,
    change: Message,
) -> iced::Element<'static, Message> {
    use bricks_components::{Checked, ChoiceKind};
    use iced::widget::{checkbox, radio, toggler};
    let mut label = spec.label.to_owned();
    if spec.state == Checked::Mixed {
        label.push_str("（部分選取）");
    }
    if focused {
        label.insert_str(0, "→ ");
    }
    let active = spec.activate().is_some();
    match spec.kind {
        ChoiceKind::Switch => toggler(spec.checked())
            .label(label)
            .on_toggle_maybe(active.then_some(move |_| change.clone()))
            .into(),
        ChoiceKind::Checkbox => checkbox(spec.checked())
            .label(label)
            .on_toggle_maybe(active.then_some(move |_| change.clone()))
            .into(),
        ChoiceKind::Radio { index, .. } => {
            if spec.disabled {
                let marker = if spec.checked() { "◉" } else { "○" };
                return iced::widget::text(format!("{marker} {label}（停用）")).into();
            }
            let control = radio(label, index, spec.checked().then_some(index), move |_| {
                change.clone()
            });

            control.into()
        }
    }
}

#[cfg(feature = "full")]
impl BricksStyle<'_> {
    /// <summary>繪製可匯出總數和本頁進度。停用列與搜尋空態保留文字說明。</summary>
    pub fn record_summary<Message: 'static>(
        &self,
        summary: bricks_components::RecordSummary,
    ) -> iced::Element<'static, Message> {
        use iced::widget::{column, container, progress_bar, row, text};
        let badge = self.tokens.badge(summary.badge.tone);
        let label = container(text(summary.badge_text()))
            .padding([4, 10])
            .style(move |_| container::Style {
                background: Some(Background::Color(color(badge.background))),
                text_color: Some(color(badge.foreground)),
                border: iced::border::rounded(10),
                ..Default::default()
            });
        let line = row![label, text(summary.page_text())]
            .spacing(10)
            .align_y(iced::Center)
            .wrap();
        let mut block = column![line].spacing(8);
        if let Some(p) = summary.progress {
            let bar = self.tokens.badge(p.tone);
            block = block.push(
                progress_bar(0.0..=100.0, f32::from(p.percent))
                    .length(iced::Fill)
                    .girth(7)
                    .style(move |_| progress_bar::Style {
                        background: Background::Color(color(bar.background)),
                        bar: Background::Color(color(bar.foreground)),
                        border: iced::border::rounded(4),
                    }),
            );
        }
        if let Some(empty) = summary.empty {
            block = block
                .push(text(empty.title).size(18))
                .push(text(empty.description));
        }
        block.into()
    }
}

/// <summary>用同一批寬度排列每一列，水平捲動只作用在資料表內，不壓縮鄰近控制項。</summary>
#[cfg(feature = "full")]
pub fn data_table<Message: 'static>(
    columns: &[u16],
    rows: impl IntoIterator<Item = Vec<iced::Element<'static, Message>>>,
) -> iced::Element<'static, Message> {
    use iced::widget::{Column, Row, container, scrollable};
    let mut table = Column::new().spacing(5);
    for cells in rows {
        let mut line = Row::new().spacing(8).align_y(iced::Center);
        for (column, cell) in cells.into_iter().enumerate() {
            let width = columns.get(column).copied().unwrap_or(128);
            line = line.push(container(cell).width(u32::from(width)).center_y(40));
        }
        table = table.push(line);
    }
    scrollable(table)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new(),
        ))
        .width(iced::Fill)
        .into()
}

#[cfg(feature = "full")]
impl BricksStyle<'_> {
    /// <summary>將標籤、值及基準編排成一張指標卡。借用資料於回傳前轉為宿主文字。</summary>
    pub fn stat_card<Message: 'static>(
        &self,
        spec: bricks_components::StatCardSpec<'_>,
    ) -> iced::Element<'static, Message> {
        use iced::widget::{column, container, text};
        let t = self.tokens.badge(spec.tone);
        container(
            column![
                text(spec.label.to_owned()),
                text(spec.value.to_owned()).size(22),
                text(spec.trend.to_owned()).size(14)
            ]
            .spacing(3),
        )
        .width(154)
        .padding(10)
        .style(move |_| container::Style {
            background: Some(Background::Color(color(t.background))),
            text_color: Some(color(t.foreground)),
            border: iced::border::rounded(10),
            ..Default::default()
        })
        .into()
    }

    /// <summary>卡片容許換行。匯出提醒置於可收合區域之外。</summary>
    pub fn filter_details<Message: 'static>(
        &self,
        counts: bricks_components::RecordScope,
        expanded: bool,
    ) -> iced::Element<'static, Message> {
        use iced::widget::{column, container, row, text};
        let mut block = column![].spacing(10);
        if expanded {
            let mut line = row![].spacing(8);
            for card in counts.cards() {
                line = line.push(self.stat_card(card.spec()));
            }
            block = block.push(line.wrap());
        }
        if let Some(warning) = counts.warning() {
            let t = self.tokens.badge(warning.tone);
            block = block.push(
                container(
                    column![
                        text(counts.warning_title(warning.title)),
                        text(warning.body).size(14)
                    ]
                    .spacing(4),
                )
                .padding(10)
                .style(move |_| container::Style {
                    background: Some(Background::Color(color(t.background))),
                    text_color: Some(color(t.foreground)),
                    border: iced::border::rounded(8),
                    ..Default::default()
                }),
            );
        }
        block.into()
    }
}
