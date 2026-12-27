use rust_ui_bricks::prelude::*;

/// <summary>長清單限制顯示高度，捲動位置依清單的穩定鍵保存。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    move |ui| {
        ui.scroll_area("days", 180., |panel| {
            for day in 1..=30 {
                panel.label(&format!("第 {day} 天 · 旅程安排"));
                panel.divider();
            }
        });
    }
}
