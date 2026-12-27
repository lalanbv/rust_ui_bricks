use rust_ui_bricks::prelude::*;

/// <summary>拖動滑桿，以一百為單位調整。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut budget = 3500;
    move |ui| {
        ui.slider("預算上限", &mut budget, 0..=10000, 100);
    }
}
