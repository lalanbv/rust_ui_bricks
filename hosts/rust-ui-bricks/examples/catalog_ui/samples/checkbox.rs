use rust_ui_bricks::prelude::*;

/// <summary>全選框可顯示兩個通知的半選狀態。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut alerts = [Checked::On, Checked::Off];
    move |ui| {
        let mut all = if alerts[0] == alerts[1] {
            alerts[0]
        } else {
            Checked::Mixed
        };
        if ui.checkbox("全部通知", &mut all) {
            alerts.fill(all);
        }
        ui.checkbox("登機提醒", &mut alerts[0]);
        ui.checkbox("票價異動", &mut alerts[1]);
    }
}
