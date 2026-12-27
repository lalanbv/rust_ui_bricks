//! 原生應用與開發包共用 assets/logo 原始動畫及系統視窗圖示，不需要網路和執行期檔案。
use egui::{IconData, ViewportBuilder};
use std::io::Cursor;
static LIGHT: crate::svg::Asset = crate::include_svg!("../../assets/logo/mark.svg");
static DARK: crate::svg::Asset = crate::include_svg!("../../assets/logo/mark-dark.svg");
const APP: &[u8] = include_bytes!("../../../assets/logo/native/mark-app.png");

/// <summary>解碼內嵌的 128 像素透明標誌。拒絕通道數和尺寸異常的資產。</summary>
fn decode(bytes: &[u8]) -> Option<IconData> {
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().ok()?;
    let mut rgba = vec![0; 128 * 128 * 4];
    let info = reader.next_frame(&mut rgba).ok()?;
    if (info.width, info.height) != (128, 128)
        || info.color_type != png::ColorType::Rgba
        || info.bit_depth != png::BitDepth::Eight
    {
        return None;
    }
    Some(IconData {
        rgba,
        width: info.width,
        height: info.height,
    })
}

/// <summary>建立與桌面應用相同的視窗圖示。下游應用可再覆寫圖示或視窗尺寸。</summary>
pub fn branded_viewport() -> ViewportBuilder {
    let viewport = ViewportBuilder::default();
    if let Some(icon) = decode(APP) {
        return viewport.with_icon(icon);
    }
    viewport
}

/// <summary>深色及淺色標誌擁有相同時間軸，切換主題不改變進度。</summary>
pub fn brand_mark(dark: bool) -> &'static crate::svg::Asset {
    if dark { &DARK } else { &LIGHT }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    /// <summary>檢查視窗圖示和原稿的七條軌道、反光、開合與循環邊界。</summary>
    #[test]
    fn brand_tracks() -> Result<(), &'static str> {
        let icon = decode(APP).ok_or("圖示格式")?;
        assert_eq!(icon.rgba[3], 0);
        assert_ne!(LIGHT.sha256, DARK.sha256);
        for source in [&LIGHT, &DARK] {
            assert_eq!(source.tracks.len(), 7);
            let mut raised = false;
            let mut sweep = false;
            for (i, layer) in source.layers.iter().enumerate() {
                let start = source.sample(i, Duration::ZERO).ok_or("首幀")?;
                let open = source
                    .sample(i, Duration::from_millis(2440))
                    .ok_or("展開")?;
                raised |= open.offset[1] - start.offset[1] < -5.;
                if layer.side > 1 {
                    let beam = source
                        .sample(i, Duration::from_millis(4680))
                        .ok_or("掃光")?;
                    sweep = beam.opacity > 0.4 && beam.tile == 24 && start.opacity == 0.;
                }
                let end = source.sample(i, Duration::from_secs(66)).ok_or("循環")?;
                assert!((end.offset[1] - start.offset[1]).abs() < 0.001);
            }
            assert!(raised && sweep);
        }
        Ok(())
    }
}
