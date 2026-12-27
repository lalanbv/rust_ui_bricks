use rust_ui_bricks::prelude::*;

/// <summary>點擊連結展開或收起說明。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut help = false;
    move |ui| {
        if ui.link(LinkSpec {
            label: if help {
                "收起快捷鍵"
            } else {
                "查看快捷鍵"
            },
            external: false,
            underline_always: true,
            disabled: false,
        }) {
            help = !help;
        }
        if help {
            ui.note("按下複製按鈕可複製程式碼。");
        }
    }
}
