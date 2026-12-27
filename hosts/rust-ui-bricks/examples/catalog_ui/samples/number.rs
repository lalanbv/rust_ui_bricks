use rust_ui_bricks::prelude::*;

/// <summary>將金額變更交給動畫，業務計算只取原始整數。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut count = 1;
    let mut value = AnimatedNumber::new(1924, 0);
    move |ui| {
        ui.stepper("旅客", &mut count, 1..=8);
        ui.number_flow(&mut value, 1924 * i64::from(count), "¥", "");
    }
}
