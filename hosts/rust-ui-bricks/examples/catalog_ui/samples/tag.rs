use rust_ui_bricks::prelude::*;

/// <summary>從清單移除標籤，或再加入。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut near = true;
    move |ui| {
        ui.toolbar(|bar| {
            if near {
                if bar.tag("近車站") {
                    near = false;
                }
            } else if bar.toolbar_button("加入近車站", 96., false, true).clicked() {
                near = true;
            }
        });
    }
}
