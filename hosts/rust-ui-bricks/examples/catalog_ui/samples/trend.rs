use rust_ui_bricks::prelude::*;

/// <summary>點擊折線後保留選中的日期。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut day = 6;
    move |ui| {
        let fares = [1650, 1705, 1792, 1748, 1825, 1880, 1924];
        let amount = format!("12/{} · ¥{}", 18 + day, fares[day]);
        let mut chart = PriceTrendCardSpec {
            title: "近 7 日票價趨勢",
            points: &fares,
            highlight_index: day,
            current_value: &amount,
            delta_label: "點選日期比較票價",
        };
        if let Some(i) = ui.price_trend_card(&mut chart) {
            day = i;
        }
    }
}
