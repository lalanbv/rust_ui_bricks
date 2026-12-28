//! 原生應用與開發包共用 assets/logo 原始動畫及系統視窗圖示，不需要網路和執行期檔案。
use egui::{IconData, ViewportBuilder};
use std::io::Cursor;
static LIGHT: crate::svg::Asset = crate::include_svg!("../../assets/logo/mark.svg");
static DARK: crate::svg::Asset = crate::include_svg!("../../assets/logo/mark-dark.svg");
const APP: &[u8] = include_bytes!("../../../assets/logo/native/mark-app.png");

/// <summary>圖鑑與外部專案共用的八份未改寫向量原稿。只在使用者選取時才做執行期解析。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrandLogo {
    Light,
    Dark,
    BilingualLight,
    BilingualDark,
    Mark,
    MarkDark,
    App,
    Mono,
}

impl BrandLogo {
    pub const ALL: [Self; 8] = [
        Self::Light,
        Self::Dark,
        Self::BilingualLight,
        Self::BilingualDark,
        Self::Mark,
        Self::MarkDark,
        Self::App,
        Self::Mono,
    ];

    /// <summary>保留原始檔的中英文排版與配色。使用套件內的固定來源，不接受外部路徑。</summary>
    pub fn source(self) -> &'static [u8] {
        match self {
            Self::Light => include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/logo/logo-light.svg"
            )),
            Self::Dark => include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/logo/logo-dark.svg"
            )),
            Self::BilingualLight => include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/logo/logo-cast-light.svg"
            )),
            Self::BilingualDark => include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/logo/logo-cast-dark.svg"
            )),
            Self::Mark => include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/logo/mark.svg"
            )),
            Self::MarkDark => include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/logo/mark-dark.svg"
            )),
            Self::App => include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/logo/mark-app.svg"
            )),
            Self::Mono => include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/logo/mark-mono.svg"
            )),
        }
    }

    /// <summary>每個原稿的用途和底色，沿用圖鑑的選項及輔助名稱。</summary>
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "淺色橫標",
            Self::Dark => "深色橫標",
            Self::BilingualLight => "淺色雙語",
            Self::BilingualDark => "深色雙語",
            Self::Mark => "淺色圖示",
            Self::MarkDark => "深色圖示",
            Self::App => "應用圖示",
            Self::Mono => "單色圖示",
        }
    }
}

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
    /// <summary>直接取樣原稿。中英文字各自佔用可見像素，確認不是只剩左側圖示；文字層在播放時固定。</summary>
    #[test]
    #[cfg(target_os = "macos")]
    fn original_wordmarks_keep_visible_type_and_release_textures() -> Result<(), String> {
        let ctx = egui::Context::default();
        let mut preview = crate::VectorPreview::default();
        let _ = ctx.run(Default::default(), |_| {});
        let mut last = Vec::new();
        for logo in BrandLogo::ALL {
            preview.select_logo(&ctx, logo)?;
            let image = preview.image.as_ref().ok_or("未載入")?;
            let [_, _, w, h] = image.view_box();
            assert_eq!(image.is_animated(), logo != BrandLogo::Mono);
            let delta = ctx.run(Default::default(), |_| {}).textures_delta;
            assert_eq!(delta.free, last);
            last = delta.set.iter().map(|p| p.0).collect();
            assert_eq!(last.len(), image.layer_count());
            if w > h {
                let dark = matches!(logo, BrandLogo::Dark | BrandLogo::BilingualDark);
                assert_eq!(image.dark_paper, Some(dark));
                let (id, texture) = delta.set.last().ok_or("缺少字標")?;
                assert_eq!(last.last(), Some(id));
                let egui::ImageData::Color(label) = &texture.image;
                assert_eq!(label.width(), 768);
                // 中文在雙語標首段或英文橫標下排，英文在右側。分區避免只讀到裝飾光暈。
                let occupied = |x0: f32, y0: f32, x1: f32, y1: f32| {
                    let x = |v: f32| (v / w * label.width() as f32) as usize;
                    let y = |v: f32| (v / h * label.height() as f32) as usize;
                    label
                        .pixels
                        .chunks_exact(label.width())
                        .take(y(y1))
                        .skip(y(y0))
                        .flat_map(|row| &row[x(x0)..x(x1)])
                        .filter(|p| p.a() > 100)
                        .count()
                };
                let han = if w == 400. {
                    occupied(108., 62., 140., 83.)
                } else {
                    occupied(102., 20., 166., 64.)
                };
                assert!(han > 120 && occupied(222., 14., w, 60.) > 800, "{logo:?}");
                let pos = image.layer_count() - 1;
                assert_eq!(
                    image.sample(pos, Duration::ZERO),
                    image.sample(pos, Duration::from_millis(2440))
                );
                assert!((0..pos).any(|i| image.sample(i, Duration::ZERO)
                    != image.sample(i, Duration::from_millis(2440))));
            }
            preview.select_logo(&ctx, logo)?;
            let same = ctx.run(Default::default(), |_| {}).textures_delta;
            assert!(same.set.is_empty() && same.free.is_empty());
        }
        drop(preview);
        assert_eq!(
            ctx.run(Default::default(), |_| {}).textures_delta.free,
            last
        );
        Ok(())
    }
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
