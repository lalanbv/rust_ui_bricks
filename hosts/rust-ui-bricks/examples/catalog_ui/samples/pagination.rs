use rust_ui_bricks::prelude::*;

/// <summary>清單直接使用頁碼，不必先建立資料表。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut page = 0;
    move |ui| {
        let rows = ["雪山", "海岸", "極光", "京都", "東京"];
        ui.pagination(rows.len(), 2, &mut page);
        for name in rows.iter().skip(page * 2).take(2) {
            ui.label(name);
        }
    }
}
