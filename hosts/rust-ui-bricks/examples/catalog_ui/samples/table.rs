use rust_ui_bricks::prelude::*;

/// <summary>票價以數字排序，顯示文字可包含符號和千分位。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut table = Table::<2>::new(2);
    move |ui| {
        let data = [("京都", 980), ("沖繩", 1240), ("東京", 1050)]
            .map(|(city, fare)| [Cell::text(city), Cell::number(fare, format!("¥{fare}"))]);
        ui.table(&["目的地", "票價"], &data, &mut table);
    }
}
