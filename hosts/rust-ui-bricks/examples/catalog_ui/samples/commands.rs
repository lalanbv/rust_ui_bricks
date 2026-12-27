use rust_ui_bricks::prelude::*;

/// <summary>確認後取回原始索引，篩選與排序不會改變對應內容。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut menu = CommandPalette::default();
    let mut destination = 0;
    move |ui| {
        let places = ["雪山", "京都", "沖繩"];
        if let Some(i) = ui.commands("搜尋目的地", &mut menu, &places) {
            destination = i;
        }
        ui.metric(places[destination]);
    }
}
