use rust_ui_bricks::prelude::*;

/// <summary>用同一個狀態驅動按鈕、狀態徽章和提示。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut saved = false;
    move |ui| {
        ui.badge(if saved {
            "已加入行程"
        } else {
            "尚未收藏"
        });
        if ui.button(if saved {
            "取消收藏"
        } else {
            "收藏雪山行程"
        }) {
            saved = !saved;
        }
    }
}
