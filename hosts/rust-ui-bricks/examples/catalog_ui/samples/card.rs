use rust_ui_bricks::prelude::*;

/// <summary>組合兩層文字、數值與按鈕，窄窗自動折行。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut count = 1;
    move |ui| {
        ui.card("summary", |card| {
            card.section(Icon::Ticket, "往返總價");
            card.metric(&format!("¥{}", 1924 * count));
            card.stepper("同行人數", &mut count, 1..=8);
        });
    }
}
