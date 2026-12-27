use rust_ui_bricks::prelude::*;

/// <summary>點選開關或文字切換直飛偏好。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut direct = true;
    move |ui| {
        ui.switch("只看直飛", &mut direct);
        ui.note(if direct {
            "只列出直飛班次"
        } else {
            "包含轉機班次"
        });
    }
}
