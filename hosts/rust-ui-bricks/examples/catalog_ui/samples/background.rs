use rust_ui_bricks::prelude::*;

/// <summary>切換漸層、紋理和光暈。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut background = None;
    move |ui| {
        let p = ui.palette().semantic();
        let bg = background.get_or_insert(BackgroundSpec::LinearGradient {
            start: p.accent,
            end: p.chosen,
            angle_deg: 30,
        });
        ui.background_editor("background", bg);
    }
}
