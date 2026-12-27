use rust_ui_bricks::prelude::*;

/// <summary>多行輸入最多一百二十字。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut note = String::new();
    move |ui| {
        ui.textarea("note", "旅程備註", &mut note, 3, 120);
        ui.note(&format!("{} / 120 字", note.chars().count()));
    }
}
