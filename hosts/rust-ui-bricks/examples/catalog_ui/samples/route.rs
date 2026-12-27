use rust_ui_bricks::prelude::*;
/// <summary>完成一個步驟後，點上方路徑回到之前的頁面。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut engine = StepperEngine::new(3, true).ok();
    let labels = ["航班", "旅客", "確認"];
    move |ui| {
        if let Some(e) = engine.as_mut() {
            if let Some(index) = ui.breadcrumb(BreadcrumbSpec {
                items: &labels[..=usize::from(e.active_step())],
            }) {
                let _ = e.goto(index as u8);
            }
            ui.steps("trip", &labels, e);
            ui.label(["台北 → 大阪", "旅客 2 人", "所有資料已備妥"][usize::from(e.active_step())]);
            if e.active_step() < 2 && ui.button("完成並繼續") {
                let _ = e.complete_and_next();
            }
        }
    }
}
