use rust_ui_bricks::prelude::*;

/// <summary>點擊色票複製色碼，跟隨目前應用的明暗與品牌。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    move |ui| {
        ui.palette_strip();
    }
}
