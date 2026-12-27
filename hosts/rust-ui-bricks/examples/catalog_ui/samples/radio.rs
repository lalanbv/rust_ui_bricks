use rust_ui_bricks::prelude::*;

/// <summary>可選項互斥，中間座位停用。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut seat = 0;
    move |ui| {
        let places = ["靠窗", "中間", "走道"];
        let options = places
            .map(|name| OptionTile::new(name, name, places[seat] == name).disabled(name == "中間"));
        if let Some(i) = ui.radio_group("seat", "座位偏好", &options) {
            seat = i;
        }
        ui.note(places[seat]);
    }
}
