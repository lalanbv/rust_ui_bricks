use rust_ui_bricks::prelude::*;
/// <summary>點擊背景不會提交或取消，請明確選擇一個動作。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut removed = false;
    move |ui| {
        if removed {
            if ui.button("還原行程") {
                removed = false;
            }
        } else if let Some(mount) = MountId::from_raw(1) {
            ui.label("東京 · 三日行");
            let spec = AlertDialogSpec {
                mount,
                scope: None,
                title: "移除這筆行程？",
                description: "此操作只影響目前的示範資料。",
                cancel_label: "保留行程",
                confirm_label: "確認移除",
                destructive: true,
            };
            if ui.alert_dialog("移除行程", spec) == Some(true) {
                removed = true;
            }
        }
    }
}
