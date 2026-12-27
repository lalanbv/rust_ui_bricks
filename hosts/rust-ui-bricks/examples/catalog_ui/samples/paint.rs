use rust_ui_bricks::prelude::*;
/// <summary>切換漸層、光暈或紋理，點選色票或開啟原生色盤。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut bg = BackgroundSpec::LinearGradient {
        angle_deg: 30,
        start: Color::hex(0x225ce3),
        end: Color::hex(0xabf0ec),
    };
    move |ui| {
        ui.background_editor("canvas", &mut bg);
    }
}
