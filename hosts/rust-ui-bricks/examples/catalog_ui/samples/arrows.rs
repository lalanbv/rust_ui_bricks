use rust_ui_bricks::prelude::*;
/// <summary>選擇方向，再移到按鈕上查看自動翻轉及箭頭位置。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut side = 0;
    move |ui| {
        ui.segments(&["上方", "下方", "左側", "右側"], &mut side);
        let preferred = [
            Placement::TopCenter,
            Placement::BottomCenter,
            Placement::LeftCenter,
            Placement::RightCenter,
        ][side];
        if let Some(plan) = ui.floating_arrow("查看票價", "每人 ¥1,924", preferred) {
            ui.note(&format!("箭頭偏移 {} 點", plan.arrow.offset_px));
        }
    }
}
