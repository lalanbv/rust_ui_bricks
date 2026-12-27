use rust_ui_bricks::prelude::*;
/// <summary>調整水平焦點與遮罩，比較填滿及完整顯示。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut focal = 50;
    let mut mode = 0;
    let mut dark = 10;
    move |ui| {
        if let (Some(mount), Some(id)) = (MountId::from_raw(1), ImageAssetId::from_raw(1)) {
            ui.segments(&["裁切", "完整", "延展", "平鋪"], &mut mode);
            ui.slider("水平焦點", &mut focal, 0..=100, 1);
            ui.slider("遮罩強度", &mut dark, 0..=100, 1);
            let mut layer = ImageLayerSpec::new(id, Color::DEEP_INK);
            layer.focal_x_pct = focal as u8;
            layer.scrim_opacity_pct = dark as u8;
            layer.fit = [
                ImageFit::Cover,
                ImageFit::Contain,
                ImageFit::Fill,
                ImageFit::Tile,
            ][mode];
            ui.image_frame(
                ImageFrameSpec {
                    mount,
                    alt_text: "藍天與覆雪山峰",
                    caption: Some("雪山 · 冬季限定"),
                    layer,
                    aspect_w: 2,
                    aspect_h: 1,
                },
                Cover::Snow,
                16. / 9.,
            );
        }
    }
}
