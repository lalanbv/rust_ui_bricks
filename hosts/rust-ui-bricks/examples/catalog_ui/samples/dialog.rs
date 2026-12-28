use rust_ui_bricks::prelude::*;

/// <summary>套用前只編輯草稿。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut saved = String::from("冬日雪山");
    let mut draft = saved.clone();
    move |ui| {
        ui.label(&saved);
        if let Some(value) = ui.dialog("edit", "編輯名稱", "重新命名", |panel| {
            panel.input("name", "行程名稱", &mut draft);
            // 內層只回傳建議。退出時保留原草稿，外層仍由使用者決定是否套用。
            if let Some(name) = panel.dialog("pick", "挑選建議名稱", "建議名稱", |picker| {
                let mut selected = None;
                for name in ["雪山日出", "湖畔散步", "山谷夜景"] {
                    if picker.button(name) {
                        selected = Some(name);
                    }
                }
                selected
            }) {
                draft.clear();
                draft.push_str(name);
            }
            (!draft.trim().is_empty() && panel.button("套用名稱")).then(|| draft.trim().to_owned())
        }) {
            saved = value;
        }
    }
}
