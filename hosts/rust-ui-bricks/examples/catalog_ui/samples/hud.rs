use rust_ui_bricks::prelude::*;

/// <summary>調整能源，低於兩格時顯示警告。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut energy = 78;
    move |ui| {
        if let Some(mount) = MountId::from_raw(1) {
            ui.hud_bar(HudBarSpec {
                mount,
                label: "能源",
                current: energy as u32,
                max: 100,
                segments: 10,
                tone: SemanticTone::Info,
                critical_threshold_pct: 20,
            });
            ui.slider("調整能源", &mut energy, 0..=100, 1);
        }
    }
}
