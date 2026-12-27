//! 以山脊、日輪、漸層及圖示筆畫繪製風景。沒有外部圖片和網路請求。
use super::skin::*;
use crate::behavior::EdgeGesture;
use egui::{ColorImage, TextureHandle, TextureOptions};
/// <summary>以峰頂和兩個山腳建立山脊。降雪高度隨到峰頂的水平距離而改變。</summary>
fn mountain(x: f32, y: f32, ridge: [f32; 4], snow: f32, base: Ink, ice: Ink) -> Option<Ink> {
    let [left, peak, top, right] = ridge;
    let dx = if x < peak { peak - left } else { right - peak };
    if y < top + (338. - top) * (x - peak).abs() / dx {
        return None;
    }
    Some(if y < snow + 0.4 * (x - peak).abs() {
        ice
    } else {
        base
    })
}
/// <summary>在六百單位寬的畫布合成場景，最下層深色漸變確保白色地名可讀。</summary>
fn sample(n: usize, x: f32, y: f32) -> Ink {
    let disk = |cx: f32, cy: f32, r: f32| (x - cx).powi(2) + (y - cy).powi(2) < r * r;
    let wave = (x * 0.011).sin();
    let c = match n {
        0 => mountain(
            x,
            y,
            [340., 486., 154., 620.],
            186.,
            hex(0x465c7d),
            hex(0xdfeaff),
        )
        .or_else(|| {
            mountain(
                x,
                y,
                [150., 352., 66., 565.],
                122.,
                hex(0x5e7699),
                hex(0xf8fbff),
            )
        })
        .or_else(|| {
            mountain(
                x,
                y,
                [20., 152., 126., 286.],
                168.,
                hex(0x89a5c7),
                hex(0xeff4fc),
            )
        })
        .unwrap_or_else(|| {
            if disk(485., 58., 34.) {
                hex(0xf8fbff)
            } else {
                mix(hex(0xc9defa), hex(0xe9f2fe), y / 338.)
            }
        }),
        1 => {
            if ((210.0..230.).contains(&x) || (370.0..390.).contains(&x)) && y >= 232.
                || (180.0..420.).contains(&x) && (245.0..263.).contains(&y)
                || (x - 300.).abs() < 135. && y > 208. + (x - 300.).powi(2) * 0.0004 && y < 232.
            {
                hex(0xc93b3b)
            } else if y > 231. - wave * 14. {
                hex(0x6b4458)
            } else if disk(450., 84., 46.) {
                hex(0xffaf7a)
            } else {
                mix(hex(0xfde4cf), hex(0xf7c8c8), (x + y) / 938.)
            }
        }
        2 => {
            if y > 292. - wave * 9. {
                hex(0xf5e3c6)
            } else if y > 250. - wave * 10. {
                hex(0x0d6b80)
            } else if y > 206. {
                hex(0x1890a8)
            } else if disk(120., 76., 32.) {
                hex(0xfff7d6)
            } else {
                mix(hex(0x9bd8ff), hex(0xdff4ff), y / 206.)
            }
        }
        3 => {
            if y > 168. + (x - 450.).abs() * 0.86 {
                hex(0x18263e)
            } else if y > 190. + (x - 180.).abs() * 0.82 {
                hex(0x243653)
            } else if y > 83. - wave * 22. && y < 174. - wave * 21. {
                mix(hex(0x32567d), hex(0x1f735d), (y - 80.) / 90.)
            } else {
                hex(0x10182b)
            }
        }
        _ => {
            let palette = if n == 4 {
                [0xd8f1ec, 0x489e8e, 0x287768]
            } else {
                [0xfce8c6, 0xca8442, 0x9f5924]
            };
            mountain(
                x,
                y,
                [220., 402., 90., 590.],
                135.,
                hex(palette[2]),
                hex(0xedede7),
            )
            .or_else(|| mountain(x, y, [0., 168., 110., 350.], 0., hex(palette[1]), WHITE))
            .unwrap_or_else(|| hex(palette[0]))
        }
    };
    mix(
        c,
        hex(0x101626),
        if n < 4 {
            (y - 218.).max(0.) / 148.
        } else {
            (y - 188.).max(0.) / 194.
        },
    )
}
/// <summary>每個場景首次顯示時才建置兩倍密度紋理。以圓角距離遮罩保留不同背景的邊緣。</summary>
fn landscape(s: &Sheet<'_>, b: Box2, n: usize) {
    let (w, h) = if b.2 > 240 { (770, 432) } else { (408, 186) };
    let tex = scene_texture(s.ui.ctx(), n, w, h);
    s.ui.painter().image(
        tex.id(),
        s.rect(b),
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
        WHITE,
    );
}

/// <summary>由輪播與獨立畫框共用既有紋理，避免為每張卡片重建風景。</summary>
fn scene_texture(ctx: &egui::Context, n: usize, w: usize, h: usize) -> TextureHandle {
    let id = egui::Id::new(("rust-ui-bricks-scene", n, w, h));
    // 暫存紋理屬於視窗上下文，跨視窗時不共用圖形資源。
    ctx.data(|d| d.get_temp::<TextureHandle>(id))
        .unwrap_or_else(|| {
            let mut img = ColorImage::filled([w, h], CLEAR);
            for y in 0..h {
                for x in 0..w {
                    let dx = (26. - x.min(w - 1 - x) as f32).max(0.);
                    let dy = (26. - y.min(h - 1 - y) as f32).max(0.);
                    let opacity = (26.5 - dx.hypot(dy)).clamp(0., 1.);
                    let color = sample(n, x as f32 * 600. / w as f32, y as f32 * 338. / h as f32);
                    img[(x, y)] = color.gamma_multiply(opacity);
                }
            }
            let image = ctx.load_texture(format!("scene-{n}"), img, TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(id, image.clone()));
            image
        })
}
impl Cover {
    /// <summary>取得宿主指定的紋理，或惰性建立同視窗的原生風景。</summary>
    pub(crate) fn texture(self, ctx: &egui::Context) -> egui::TextureId {
        let n = match self {
            Self::Snow => 0,
            Self::Kyoto => 1,
            Self::Sea => 2,
            Self::Aurora => 3,
            Self::Valley => 4,
            Self::Trail => 5,
            Self::Texture(id) => return id,
        };
        scene_texture(ctx, n, 770, 432).id()
    }
}
use bricks_behavior::CarouselEngine;
use egui::Sense;
/// <summary>可以使用程式產生的內建風景，或直接引用宿主上傳的自訂紋理。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    Snow,
    Kyoto,
    Sea,
    Aurora,
    Valley,
    Trail,
    Texture(egui::TextureId),
}
/// <summary>輪播資料只借用呼叫端文字，無固定行程或業務資料。</summary>
pub struct Slide<'a> {
    pub cover: Cover,
    pub title: &'a str,
    pub caption: &'a str,
}
impl<'a> Slide<'a> {
    /// <summary>以背景、主標題與副標題定義一頁。</summary>
    pub const fn new(cover: Cover, title: &'a str, caption: &'a str) -> Self {
        Self {
            cover,
            title,
            caption,
        }
    }
}
impl Sheet<'_> {
    /// <summary>繪製輪播封面或獨立縮圖。內建封面固定兩種快取大小，視窗縮放不會增加紋理數量。</summary>
    pub fn cover(&self, b: Box2, cover: Cover) {
        let n = match cover {
            Cover::Snow => 0,
            Cover::Kyoto => 1,
            Cover::Sea => 2,
            Cover::Aurora => 3,
            Cover::Valley => 4,
            Cover::Trail => 5,
            Cover::Texture(id) => {
                self.ui.painter().image(
                    id,
                    self.rect(b),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                    WHITE,
                );
                return;
            }
        };
        landscape(self, b, n);
    }
    /// <summary>原生可拖曳輪播，邏輯寬 411 點。當資料長度變更時重建拖曳狀態，保留合法索引。</summary>
    pub fn carousel(&self, top: i32, slides: &[Slide<'_>], selected: &mut usize) -> bool {
        let s = self;
        let t = self.t;
        if slides.is_empty() {
            return false;
        }
        let before = *selected;
        let n = before.min(slides.len() - 1);
        let id = s.ui.id().with((s.key, "carousel", top));
        let Some(mut model) =
            s.ui.data(|d| d.get_temp::<(usize, CarouselEngine)>(id))
                .filter(|x| x.0 == slides.len())
                .map(|x| x.1)
                .or_else(|| CarouselEngine::new(slides.len(), true).ok())
        else {
            return false;
        };
        if model.selected_index() != n {
            model.drag_cancel();
            model.scroll_to(n);
        }
        s.card((0, top, 411, 259));
        let slide = &slides[n];
        s.cover((13, top + 13, 385, 216), slide.cover);
        let title_width =
            s.ui.painter()
                .layout_no_wrap(slide.title.into(), sized(s.ui, 20. * s.zoom, true), WHITE)
                .size()
                .x
                / s.zoom;
        let w = (title_width.ceil() as i32 + 3).min(215);
        s.leading((32, top + 182, w, 34), slide.title, 20., true, WHITE);
        s.leading(
            (42 + w, top + 185, 335 - w, 32),
            slide.caption,
            13.,
            false,
            WHITE,
        );
        let r = s.hit((57, top + 13, 297, 216), "滑動輪播", Sense::drag());
        // 放開當幀已沒有按下起點。拖動期間就把累積位移存到核心，放開只提交一次。
        let capture = id.with("swipe");
        let now = s.ui.input(|i| (i.time * 1000.) as u64);
        let primary = egui::PointerButton::Primary;
        let mut active =
            s.ui.data_mut(|d| d.remove_temp::<(egui::Pos2, f32, EdgeGesture)>(capture));
        let released = r.drag_stopped_by(primary);
        if !r.enabled() || !s.ui.input(|i| i.focused) || crate::order::drag_interrupted(s.ui, true)
        {
            model.drag_cancel();
        } else {
            if r.drag_started_by(primary)
                && let Some(start) = s.ui.input(|i| i.pointer.press_origin())
            {
                model.drag_start();
                active = Some((start, s.zoom, EdgeGesture::new(now)));
            }
            if let Some((start, zoom, mut swipe)) = active
                && zoom == s.zoom
                && model.is_dragging()
                && (released || r.dragged_by(primary))
                && let Some(pos) = r.interact_pointer_pos()
            {
                let delta = (pos - start) / zoom;
                let dx = delta.x.round() as i32;
                let horizontal = swipe.sample(dx, delta.y.round() as i32, now);
                if horizontal == Some(false) {
                    model.drag_cancel();
                } else if released {
                    model.release_gesture(swipe, 385, 125, 450);
                } else {
                    model.drag_move(dx);
                    s.ui.data_mut(|d| d.insert_temp(capture, (start, zoom, swipe)));
                }
            } else {
                model.drag_cancel();
            }
        }

        for (x, dir, name) in [(39, -1, "上一張"), (372, 1, "下一張")] {
            let b = (x - 16, top + 105, 32, 32);
            s.shadow(b, 16, 4, 10, 28);
            s.dot(x, top + 121, 16., hex(0xf9fbff));
            s.path(
                &[
                    (x - dir * 2, top + 117),
                    (x + dir * 2, top + 121),
                    (x - dir * 2, top + 125),
                ],
                2.,
                hex(0x182030),
            );
            if s.click(b, name) {
                model.handle_arrow_key(dir == 1);
            }
        }

        // 最多呈現 17 個定位點，超出範圍的頁由左右鍵及拖動繼續瀏覽。
        let len = slides.len().min(17);
        let first = n.saturating_sub(len / 2).min(slides.len() - len);
        let mut x = (411 - 13 * len as i32 - 11) / 2;
        for (i, slide) in slides.iter().enumerate().skip(first).take(len) {
            let w = if n == i { 24 } else { 7 };
            s.tile(
                (x, top + 239, w, 7),
                4,
                if n == i { t.text } else { t.border },
                CLEAR,
            );
            if s.click((x - 3, top + 234, w + 6, 17), slide.title) {
                model.scroll_to(i);
            }
            x += w + 6;
        }
        *selected = model.selected_index();
        s.ui.data_mut(|d| d.insert_temp(id, (slides.len(), model)));
        *selected != before
    }
}
