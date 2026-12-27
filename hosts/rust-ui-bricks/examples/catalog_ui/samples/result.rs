use rust_ui_bricks::prelude::*;

/// <summary>確認後顯示結果，按下主動作返回。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut done = false;
    move |ui| {
        if done {
            if ui.result(ResultSpec {
                title: "已加入行程",
                subtitle: "可在行程中查看出發資訊。",
                primary_action: Some("返回編輯"),
                tone: SemanticTone::Success,
            }) {
                done = false;
            }
        } else {
            done = ui.button("確認行程");
        }
    }
}
