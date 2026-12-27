use rust_ui_bricks::prelude::*;

/// <summary>調整預算後只更新目前比例，金額仍以整數保存。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut amount = 3500;
    move |ui| {
        ui.slider("預算上限", &mut amount, 0..=10000, 100);
        ui.progress(amount as f32 / 10000.);
        ui.note(&format!("剩餘額度 ¥{}", 10000 - amount));
    }
}
