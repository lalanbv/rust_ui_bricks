//! 可直接放入 iced 視圖的原生控制項。樣式只捕捉本輪的固定大小結果。
use super::color;
#[cfg(any(feature = "button", feature = "badge"))]
use bricks_components::Component;
use bricks_components::{Interaction, style::Styles};
#[cfg(any(feature = "button", feature = "badge"))]
use iced::{Background, Border};
use iced::{Theme, widget};

/// <summary>停用與忙碌均不註冊按壓訊息。訊息在按下時才交由宿主建構。</summary>
#[cfg(feature = "button")]
pub fn button<'a, Message: Clone + 'a>(
    styles: Styles<'_>,
    spec: bricks_components::ButtonSpec<'a>,
    send: impl Fn(bricks_tokens::ActionId) -> Message + 'a,
) -> widget::Button<'a, Message> {
    let idle = spec.style(styles, Interaction::default());
    let hover = spec.style(
        styles,
        Interaction {
            hovered: true,
            ..Default::default()
        },
    );
    let press = spec.style(
        styles,
        Interaction {
            pressed: true,
            ..Default::default()
        },
    );
    let button = widget::button(widget::text(spec.label).center())
        .padding([0, 14])
        .height(f32::from(idle.min_height_px))
        .style(move |_: &Theme, status| {
            let paint = match status {
                widget::button::Status::Hovered => hover,
                widget::button::Status::Pressed => press,
                _ => idle,
            };
            widget::button::Style {
                background: Some(Background::Color(color(paint.background))),
                text_color: color(paint.foreground),
                border: Border {
                    color: color(paint.border.unwrap_or(bricks_tokens::Color::TRANSPARENT)),
                    width: 1.,
                    radius: f32::from(paint.radius_px).into(),
                },
                ..Default::default()
            }
        });
    if let Some(action) = spec.activation() {
        button.on_press_with(move || send(action))
    } else {
        button
    }
}

/// <summary>沿用原生開關事件，僅以變更票通知應用，重繪不會重送。</summary>
#[cfg(feature = "switch")]
pub fn switch<'a, Message: 'a>(
    styles: Styles<'_>,
    spec: bricks_components::SwitchSpec<'a>,
    send: impl Fn(bricks_components::ChoiceChange) -> Message + 'a,
) -> widget::Toggler<'a, Message> {
    let plan = spec.plan(styles, Interaction::default());
    widget::toggler(spec.checked)
        .label(spec.label)
        .size(22)
        .spacing(10)
        .on_toggle_maybe(plan.change.map(move |change| move |_| send(change)))
        .style(move |_: &Theme, _| widget::toggler::Style {
            background: color(plan.track).into(),
            background_border_width: 1.,
            background_border_color: color(plan.edge),
            foreground: color(plan.thumb).into(),
            foreground_border_width: 0.,
            foreground_border_color: color(plan.thumb),
            text_color: Some(color(plan.label)),
            border_radius: None,
            padding_ratio: 0.12,
        })
}

/// <summary>有數字才格式化文字。純圓點額外提供完整的懸停提示。</summary>
#[cfg(feature = "badge")]
pub fn badge<'a, Message: 'a>(
    styles: Styles<'_>,
    spec: bricks_components::BadgeSpec<'a>,
) -> iced::Element<'a, Message> {
    let paint = spec.style(styles, Interaction::default());
    let ink = color(paint.foreground);
    if spec.dot_only {
        return widget::tooltip(
            widget::text("●").color(ink),
            widget::text(spec.to_string()),
            widget::tooltip::Position::Top,
        )
        .into();
    }
    let label = if spec.count.is_some() {
        widget::text(spec.to_string())
    } else {
        widget::text(spec.label)
    };
    widget::container(label)
        .padding([3, 8])
        .style(move |_: &Theme| widget::container::Style {
            background: Some(Background::Color(color(paint.background))),
            text_color: Some(ink),
            border: Border {
                color: color(paint.border),
                width: 1.,
                radius: f32::from(paint.radius_px).into(),
            },
            ..Default::default()
        })
        .into()
}
