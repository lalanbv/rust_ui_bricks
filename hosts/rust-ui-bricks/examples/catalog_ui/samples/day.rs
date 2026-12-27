use rust_ui_bricks::prelude::*;

/// <summary>顯示當前月份，日期與選取狀態保留到下一幀。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let date = CivilDate {
        year: 2026,
        month: 12,
        day: 24,
    };
    let mut calendar = CalendarEngine::new(CalendarMode::Single, date);
    let _ = calendar.select(date);
    let mut field = MountId::from_raw(1).and_then(|id| DateState::new(id, calendar).ok());
    move |ui| {
        if let Some(field) = &mut field
            && ui.date_picker("出發日期", field).is_err()
        {
            ui.note("日期已更新，請重新選擇");
        }
        if let Some((date, _)) = field.as_ref().and_then(|f| f.confirmed()) {
            ui.note(&format!("出發日 {} 月 {} 日", date.month, date.day));
        }
    }
}
