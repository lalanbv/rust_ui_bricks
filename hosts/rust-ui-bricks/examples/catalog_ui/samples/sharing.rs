use rust_ui_bricks::prelude::*;
/// <summary>切換浮層內的偏好，再從底部選擇分享範圍。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut include = false;
    let mut audience = 0;
    let people = ["只有自己", "同行旅客", "工作區成員"];
    move |ui| {
        ui.popover("options", "分享設定", |popover| {
            popover.switch("包含旅店資訊", &mut include);
            popover.button("完成設定").then_some(())
        });
        if let Some(i) = ui.action_sheet("people", "分享對象", "誰能查看行程？", &people)
        {
            audience = i;
        }
        ui.note(&format!(
            "{} · {}",
            people[audience],
            if include {
                "含旅店資訊"
            } else {
                "僅行程"
            }
        ));
    }
}
