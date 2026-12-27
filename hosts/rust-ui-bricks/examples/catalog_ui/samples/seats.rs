use rust_ui_bricks::prelude::*;

/// <summary>每格用排數和欄位產生唯一座號。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut seats = SeatMapEngine::<3, 6>::new(2, None);
    move |ui| {
        ui.seats(&mut seats, |row, col| {
            format!("{}{}", row + 11, (b'A' + col as u8) as char)
        });
        ui.note(&format!(
            "已選 {} 席 · 最多選取兩個座位",
            seats.selected_count()
        ));
    }
}
