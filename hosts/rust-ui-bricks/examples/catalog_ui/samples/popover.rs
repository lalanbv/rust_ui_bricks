use rust_ui_bricks::prelude::*;

/// <summary>打開浮層並切換偏好。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut include = false;
    move |ui| {
        ui.popover("options", "分享設定", |popover| {
            popover.switch("包含旅店資訊", &mut include);
            popover.button("完成設定").then_some(())
        });
        ui.note(if include {
            "含旅店資訊"
        } else {
            "僅行程"
        });
    }
}
