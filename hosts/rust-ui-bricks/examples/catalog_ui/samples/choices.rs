use rust_ui_bricks::prelude::*;

/// <summary>從個別通知的選取狀態計算三態，座位選擇由另一組選項控制。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut seat = 0;
    let mut alerts = [Checked::On, Checked::Off];
    move |ui| {
        let places = ["靠窗", "中間", "走道"];
        let options = places
            .map(|name| OptionTile::new(name, name, places[seat] == name).disabled(name == "中間"));
        if let Some(i) = ui.radio_group("seat", "座位偏好", &options) {
            seat = i;
        }
        ui.divider();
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
        ui.note(&format!(
            "座位 · {}　已開啟 {} 項通知",
            places[seat],
            alerts.iter().filter(|&&a| a == Checked::On).count()
        ));
    }
}
