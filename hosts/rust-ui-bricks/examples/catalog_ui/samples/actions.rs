use rust_ui_bricks::prelude::*;

/// <summary>每一個動作都交由應用處理，鍵帽只顯示快捷鍵提示。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut active = 0;
    let mut help = false;
    move |ui| {
        let modes = ["依價格", "依時長", "依評價"];
        if let Some(i) = ui.button_group(
            "sort",
            ButtonGroupSpec {
                labels: &modes,
                active_index: Some(active),
                orientation: Orientation::Horizontal,
                attached: true,
            },
        ) {
            active = i;
        }
        ui.note(&format!("目前{}排序", modes[active]));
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
            ui.label("複製文字");
            ui.kbd(KbdSpec {
                keys: &["⌘", "C"]
            });
        }
    }
}
