use rust_ui_bricks::prelude::*;

/// <summary>調整人數，觀察卡片的主要數值。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut people = 1;
    move |ui| {
        ui.card("total", |card| {
            card.note("行程總價");
            card.metric(&format!("¥{}", people * 1924));
        });
        ui.stepper("同行人數", &mut people, 1..=8);
    }
}
