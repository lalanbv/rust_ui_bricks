use rust_ui_bricks::prelude::*;

/// <summary>套用前只編輯草稿。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut saved = String::from("冬日雪山");
    let mut draft = saved.clone();
    move |ui| {
        ui.label(&saved);
        if let Some(value) = ui.drawer("edit", "側邊編輯", "行程資料", |panel| {
            panel.input("name", "行程名稱", &mut draft);
            (!draft.trim().is_empty() && panel.button("套用名稱")).then(|| draft.trim().to_owned())
        }) {
            saved = value;
        }
    }
}
