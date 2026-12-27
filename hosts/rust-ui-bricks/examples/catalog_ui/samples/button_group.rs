use rust_ui_bricks::prelude::*;

/// <summary>切換排序依據，選取狀態隨之更新。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut active = 0;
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
    }
}
