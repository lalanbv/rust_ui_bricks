use rust_ui_bricks::prelude::*;

/// <summary>點欄位標題排序，按住 Shift（多選鍵）依多欄排序。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut table = Table::<2>::new(3);
    move |ui| {
        let data = [("京都", 980), ("沖繩", 1240), ("東京", 1050)]
            .map(|(city, fare)| [Cell::text(city), Cell::number(fare, format!("¥{fare}"))]);
        ui.table_rows(&["目的地", "票價"], &data, &mut table);
    }
}
