use rust_ui_bricks::prelude::*;

/// <summary>展開才掛載內容，收合時保留輸入狀態。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut open = true;
    let mut direct = false;

    move |ui| {
        ui.accordion("flight", "航班偏好", &mut open, |panel| {
            panel.switch("直飛優先", &mut direct);
        });
    }
}
