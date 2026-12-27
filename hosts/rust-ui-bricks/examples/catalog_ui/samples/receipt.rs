use rust_ui_bricks::prelude::*;
/// <summary>關閉提醒，按下確認後查看結果，亦可返回。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut done = false;
    let mut dismissed = false;
    move |ui| {
        if done {
            if ui.result(ResultSpec {
                title: "已加入行程",
                subtitle: "可在行程中查看出發資訊。",
                primary_action: Some("返回編輯"),
                tone: SemanticTone::Success,
            }) {
                done = false;
                dismissed = false;
            }
        } else {
            if !dismissed {
                dismissed = ui.callout(CalloutSpec {
                    tone: SemanticTone::Warning,
                    title: "出發時間異動",
                    body: "航班提早 20 分鐘起飛，請再次核對。",
                    dismissible: true,
                });
            }
            ui.label("台北 → 大阪  08:40");
            done = ui.button("確認行程");
        }
    }
}
