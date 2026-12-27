use rust_ui_bricks::prelude::*;
/// <summary>調整航向，觀察固定座標如何旋轉，並切換掃描。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut heading = 28;
    let mut sweep = true;
    move |ui| {
        ui.slider("航向", &mut heading, 0..=359, 1);
        ui.switch("掃描", &mut sweep);
        if let Some(mount) = MountId::from_raw(1) {
            let points = [[-0.4, 0.2], [0.35, -0.65], [0.63, 0.16], [-0.42, -0.48]];
            ui.minimap_radar(
                MinimapRadarSpec {
                    mount,
                    sector_label: "港區北側",
                    heading_deg: heading as u16,
                    active_pings: 4,
                    sweep_enabled: sweep,
                },
                &points,
            );
        }
    }
}
