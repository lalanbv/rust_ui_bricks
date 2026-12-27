use rust_ui_bricks::prelude::*;

/// <summary>依當前時間格式呈現時分秒。切換時制後仍是同一時刻。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut time = TimePickerEngine::new(16, 30, 0, true);
    move |ui| {
        if let Ok(clock) = &mut time {
            clock.minute_step = 5;
            ui.time_picker("meeting", clock);
            ui.divider();
            ui.switch("24 小時制", &mut clock.use_24h);
            ui.switch("顯示秒鐘", &mut clock.show_seconds);
        }
    }
}
