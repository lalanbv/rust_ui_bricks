use rust_ui_bricks::prelude::*;

/// <summary>無結果時讓使用者主動清除查詢。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut query = String::from("港區");
    move |ui| {
        ui.input("query", "搜尋目的地", &mut query);
        if "雪山".contains(query.trim()) {
            ui.label("雪山 · 6 天 5 晚");
        } else if ui.empty_state("找不到行程", "試試其他地名，或清除條件。", "清除搜尋")
        {
            query.clear();
        }
    }
}
