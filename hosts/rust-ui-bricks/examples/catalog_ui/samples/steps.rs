use rust_ui_bricks::prelude::*;

/// <summary>完成目前步驟，前進至下一步。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut engine = StepperEngine::new(3, true).ok();
    let labels = ["航班", "旅客", "確認"];

    move |ui| {
        if let Some(e) = engine.as_mut() {
            ui.steps("trip", &labels, e);
            ui.label(["台北 → 大阪", "旅客 2 人", "所有資料已備妥"][usize::from(e.active_step())]);
            if e.active_step() < 2 && ui.button("完成並繼續") {
                let _ = e.complete_and_next();
            }
        }
    }
}
