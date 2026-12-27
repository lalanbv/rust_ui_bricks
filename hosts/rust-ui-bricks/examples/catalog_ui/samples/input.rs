use rust_ui_bricks::prelude::*;

/// <summary>按清除按鈕時才清空輸入值。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut name = String::new();
    move |ui| {
        ui.input("guest", "輸入旅客姓名", &mut name);
        if name.trim().is_empty() {
            ui.note("請輸入姓名");
        } else {
            ui.label(&format!("歡迎，{name}"));
            if ui.button("清除姓名") {
                name.clear();
            }
        }
    }
}
