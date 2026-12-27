use rust_ui_bricks::prelude::*;

/// <summary>更新完成比例，觀察進度條。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut count = 2;
    move |ui| {
        ui.progress(count as f32 / 5.);
        ui.stepper("已完成項目", &mut count, 0..=5);
    }
}
