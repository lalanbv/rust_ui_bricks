use rust_ui_bricks::prelude::*;

/// <summary>傳給宿主的是完整識別碼，提示只表示已送出複製要求。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut sent = false;
    move |ui| {
        ui.toolbar(|bar| {
            if bar.copy_button("複製編號", "PK-2414") {
                sent = true;
            }
            bar.label("PK-2414");
        });
        if sent {
            ui.note("已送出複製要求");
        }
    }
}
