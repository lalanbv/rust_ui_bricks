use rust_ui_bricks::prelude::*;
/// <summary>對話框與側邊抽屜共享草稿，只有按下套用才會更新名稱。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut saved = String::from("冬日雪山");
    let mut draft = saved.clone();
    move |ui| {
        ui.label(&format!("目前行程 · {saved}"));
        let mut edit = |form: &mut View<'_>| {
            form.input("title", "行程名稱", &mut draft);
            if !draft.trim().is_empty() && form.button("套用名稱") {
                Some(draft.trim().to_owned())
            } else {
                None
            }
        };
        if let Some(result) = ui.dialog("edit", "編輯名稱", "重新命名", &mut edit) {
            saved = result;
        }
        if let Some(result) = ui.drawer("side", "側邊編輯", "行程資料", edit) {
            saved = result;
        }
    }
}
