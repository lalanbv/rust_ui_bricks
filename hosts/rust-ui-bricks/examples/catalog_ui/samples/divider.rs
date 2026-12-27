use rust_ui_bricks::prelude::*;

/// <summary>分隔相鄰的內容群組。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    move |ui| {
        ui.label("出發資訊");
        ui.divider();
        ui.label("回程資訊");
    }
}
