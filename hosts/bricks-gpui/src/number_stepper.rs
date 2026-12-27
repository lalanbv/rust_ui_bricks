//! 可重用數字步進器。穩定識別分開兩個指標入口，由工作台持有欄位焦點。
use super::color;
use bricks_adapters::UniversalFrameTokens;
use bricks_components::{NumberChange, NumberStep, NumberStepperSpec};
use gpui::{App, Window, div, prelude::*, px};
use std::rc::Rc;

/// <summary>停用及端點不安裝處理器，避免到達上限後仍可反覆交付。</summary>
pub fn number_stepper(
    tokens: &UniversalFrameTokens,
    spec: NumberStepperSpec<'_>,
    focused: bool,
    send: impl Fn(&NumberChange, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let surface = tokens.surface;
    let ink = tokens.button;
    let send = Rc::new(send);
    let button = |name: &'static str, label: &'static str, step: NumberStep| {
        let target = spec.change(step);
        let action = send.clone();
        div()
            .id((name, spec.mount.raw()))
            .flex()
            .items_center()
            .justify_center()
            .w(px(40.))
            .h(px(36.))
            .rounded_md()
            .border_1()
            .border_color(color(surface.border))
            .bg(color(surface.surface_background))
            .text_color(color(if target.is_some() {
                surface.text
            } else {
                surface.subtext
            }))
            .when_some(target, move |item, change| {
                item.cursor_pointer()
                    .hover(move |style| {
                        style
                            .bg(color(ink.background))
                            .text_color(color(ink.foreground))
                    })
                    .on_click(move |_, w, cx| action(&change, w, cx))
            })
            .child(label)
    };
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(spec.label.to_owned())
        .child(button("bricks-minus", "−", NumberStep::Decrement))
        .child(
            div()
                .flex()
                .w(px(48.))
                .h(px(36.))
                .justify_center()
                .items_center()
                .rounded_md()
                .border_1()
                .when(focused, |v| v.border_2())
                .border_color(color(if focused {
                    ink.background
                } else {
                    surface.border
                }))
                .child(spec.value.to_string()),
        )
        .child(button("bricks-plus", "＋", NumberStep::Increment))
}
