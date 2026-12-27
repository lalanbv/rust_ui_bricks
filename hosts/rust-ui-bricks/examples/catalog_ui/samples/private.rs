use rust_ui_bricks::prelude::*;

/// <summary>內容只留在範例記憶體。按鈕控制可見性，未使用真實憑證。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut pin = String::new();
    let mut show = false;
    let mut note = String::new();
    move |ui| {
        ui.password("guest", "練習用通行碼", &mut pin, &mut show);
        ui.textarea("note", "旅程備註", &mut note, 3, 120);
        ui.note(&format!("{} / 120 字", note.chars().count()));
    }
}
