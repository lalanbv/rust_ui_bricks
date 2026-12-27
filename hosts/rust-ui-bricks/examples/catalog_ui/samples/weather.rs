use rust_ui_bricks::prelude::*;

/// <summary>依資料來源提供的圖示與預報顯示四天氣溫。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut day = 0;
    move |ui| {
        let days = [
            ("週四", "11°"),
            ("週五", "8°"),
            ("週六", "3°"),
            ("週日", "7°"),
        ];
        let report = WeatherCardSpec {
            location_summary: "東京 · 多雲",
            temperature_text: "9°",
            forecast_days: &days,
        };
        use WeatherIcon::*;
        if let Some(i) = ui.weather_card(&report, Sun, &[Sun, Rain, Snow, Cloud]) {
            day = i;
        }
        ui.note(&format!("已選 {} · {}", days[day].0, days[day].1));
    }
}
