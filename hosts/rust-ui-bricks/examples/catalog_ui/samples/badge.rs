use rust_ui_bricks::prelude::*;

/// <summary>狀態文字使用目前的選取色。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut ready = false;
    move |ui| {
        ui.badge(if ready {
            "已加入行程"
        } else {
            "尚未收藏"
        });
        ui.switch("加入行程", &mut ready);
    }
}
