use rust_ui_bricks::prelude::*;

/// <summary>選擇色票或自訂顏色，查看文字對比。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut value = None;
    move |ui| {
        let start = ui.palette().semantic().accent;
        let color = value.get_or_insert(start);
        ui.color_picker("color", "底色", color);
    }
}
