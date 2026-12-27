use rust_ui_bricks::prelude::*;

/// <summary>關閉提醒後可再次顯示。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut dismissed = false;
    move |ui| {
        if !dismissed {
            dismissed = ui.callout(CalloutSpec {
                tone: SemanticTone::Warning,
                title: "出發時間異動",
                body: "航班提早 20 分鐘起飛，請再次核對。",
                dismissible: true,
            });
        } else if ui.button("再次顯示") {
            dismissed = false;
        }
    }
}
