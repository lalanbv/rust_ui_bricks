use rust_ui_bricks::prelude::*;

/// <summary>把標題與正文放入同一張自適應卡片。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    move |ui| {
        ui.card("info", |card| {
            card.title("行程資訊");
            card.label("12 月 24 日出發");
        });
    }
}
