use rust_ui_bricks::prelude::*;

/// <summary>單獨顯示品牌色的關鍵數值。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    move |ui| {
        ui.metric("12,540");
    }
}
