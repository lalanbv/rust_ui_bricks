use rust_ui_bricks::prelude::*;

/// <summary>點擊組織名稱，展開工作區資料。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut expanded = false;
    move |ui| {
        if ui.account_button("海岸設計室") {
            expanded = !expanded;
        }
        if expanded {
            ui.note("設計團隊 · 6 位成員");
        }
    }
}
