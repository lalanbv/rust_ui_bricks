use rust_ui_bricks::prelude::*;

/// <summary>展開才建立內容，收合後由應用保存開關狀態。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut open = true;
    let mut direct = false;
    move |ui| {
        ui.accordion("flight", "航班偏好", &mut open, |panel| {
            panel.switch("直飛優先", &mut direct);
        });
        ui.divider();
        ui.note(if direct {
            "優先直飛班次"
        } else {
            "包含轉機班次"
        });
    }
}
