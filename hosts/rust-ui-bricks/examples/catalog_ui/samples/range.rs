use rust_ui_bricks::prelude::*;

/// <summary>顯示當前月份，日期與選取狀態保留到下一幀。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let date = CivilDate {
        year: 2026,
        month: 12,
        day: 24,
    };
    let mut calendar = CalendarEngine::new(CalendarMode::Range, date);
    let _ = calendar.select(date);
    let _ = calendar.select(date.add_days(4));
    let mut field = MountId::from_raw(2).and_then(|id| DateRangeState::new(id, calendar).ok());
    move |ui| {
        if let Some(field) = &mut field
            && ui.date_range_picker("往返日期", field).is_err()
        {
            ui.note("日期已更新，請重新選擇");
        }
        if let Some((a, b)) = field.as_ref().and_then(|f| f.confirmed()) {
            ui.note(&format!(
                "往返 {}/{} – {}/{}",
                a.month, a.day, b.month, b.day
            ));
        }
    }
}
