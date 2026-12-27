//! 受控步進器的兩個原生按鈕共用一個邏輯焦點，端點沒有按壓訊息。
use super::{BricksStyle, color};
use bricks_components::{NumberChange, NumberStep, NumberStepperSpec};
use iced::{
    Background, Border, Element, Theme,
    widget::{button, container, row, text},
};

impl BricksStyle<'_> {
    /// <summary>值與按鈕訊息來自同一版規格。按鍵在工作台依焦點送入同一意圖。</summary>
    pub fn number_stepper<M: Clone + 'static>(
        &self,
        spec: NumberStepperSpec<'_>,
        focused: bool,
        send: impl Fn(NumberChange) -> M,
    ) -> Element<'static, M> {
        let surface = self.tokens.surface;
        let control = self.tokens.button;
        let edge = if focused {
            control.background
        } else {
            surface.border
        };
        let step = |label: &'static str, dir| {
            let next = spec.change(dir).map(&send);
            button(text(label).center())
                .width(40)
                .padding([7, 8])
                .on_press_maybe(next)
                .style(move |_: &Theme, status| {
                    let disabled = matches!(status, button::Status::Disabled);
                    let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(color(if hot {
                            control.background
                        } else {
                            surface.surface_background
                        }))),
                        text_color: color(if disabled {
                            surface.subtext
                        } else if hot {
                            control.foreground
                        } else {
                            surface.text
                        }),
                        border: Border {
                            width: 1.,
                            color: color(surface.border),
                            radius: 6.into(),
                        },
                        ..Default::default()
                    }
                })
        };
        let value = container(text(spec.value.to_string()).center())
            .width(48)
            .padding([7, 8])
            .style(move |_| container::Style {
                border: Border {
                    width: if focused { 2. } else { 1. },
                    color: color(edge),
                    radius: 6.into(),
                },
                ..Default::default()
            });
        row![
            text(spec.label.to_owned()),
            step("−", NumberStep::Decrement),
            value,
            step("＋", NumberStep::Increment)
        ]
        .align_y(iced::Alignment::Center)
        .spacing(6)
        .wrap()
        .into()
    }
}
