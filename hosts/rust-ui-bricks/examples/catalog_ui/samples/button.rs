use rust_ui_bricks::prelude::*;

/// <summary>點擊按鈕，切換收藏狀態。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut saved = false;
    move |ui| {
        if ui.button(if saved {
            "取消收藏"
        } else {
            "收藏雪山行程"
        }) {
            saved = !saved;
        }
    }
}
