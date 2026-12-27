use rust_ui_bricks::prelude::*;

/// <summary>從底部選擇分享對象。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut audience = 0;
    let people = ["只有自己", "同行旅客", "工作區成員"];

    move |ui| {
        if let Some(i) = ui.action_sheet("people", "分享對象", "誰能查看行程？", &people)
        {
            audience = i;
        }
        ui.note(people[audience]);
    }
}
