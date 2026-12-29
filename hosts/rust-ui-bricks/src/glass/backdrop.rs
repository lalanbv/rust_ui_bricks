//! 背景圖由應用或本機色帶提供。只處理該圖的像素，不擷取視窗，也不讓文字進入模糊運算。
use crate::skin::{Ink, hex, mix};
use egui::{
    ColorImage, Context, Id, Pos2, Rect, Shape, TextureHandle, TextureOptions, Vec2,
    cache::{ComputerMut, FrameCache},
    epaint::RectShape,
    vec2,
};
use std::sync::{Arc, OnceLock};

/// <summary>同一個繪圖上下文內保留仍在使用的原圖與柔焦紋理。離開頁面後由框架回收。</summary>
#[derive(Clone)]
pub(super) struct Source {
    pub image: Arc<ColorImage>,
    pub texture: TextureHandle,
    smaller: Arc<OnceLock<ColorImage>>,
}

type Slot = Arc<OnceLock<Source>>;

#[derive(Default)]
struct Slots;
impl ComputerMut<Id, Slot> for Slots {
    /// <summary>快取鎖內只配置空槽。圖形上傳需要重新進入上下文，必須留到鎖外執行。</summary>
    fn compute(&mut self, _: Id) -> Slot {
        Slot::default()
    }
}

/// <summary>同一圖片能在同一幀使用不同柔焦半徑，不相互驅逐，也不需要持久保存使用者的圖片。</summary>
fn cached(ctx: &Context, key: Id, create: impl FnOnce() -> Arc<ColorImage>) -> Source {
    let entry = ctx.memory_mut(|m| m.caches.cache::<FrameCache<Slot, Slots>>().get(key));
    entry
        .get_or_init(|| {
            let image = create();
            let texture = ctx.load_texture("glass", image.clone(), TextureOptions::LINEAR);
            Source {
                image,
                texture,
                smaller: Arc::default(),
            }
        })
        .clone()
}

/// <summary>原圖和折射使用同一裁切區，捲動和調整尺寸只更新座標，不必重新柔焦。</summary>
pub(super) struct Backdrop {
    rect: Rect,
    crop: Rect,
    pub original: Source,
}

impl Backdrop {
    /// <summary>明暗各有一張低彩度桌布。局部示範使用彩度較高的版本，方便辨認邊緣偏折。</summary>
    pub fn built_in(ctx: &Context, rect: Rect, dark: bool, vivid: bool) -> Self {
        let key = Id::new(("bricks.glass.paper", dark, vivid));
        let original = cached(ctx, key, || {
            let [w, h] = if vivid { [1024, 384] } else { [512, 384] };
            let mut image = ColorImage::filled([w, h], Ink::BLACK);
            for y in 0..h {
                for x in 0..w {
                    image[(x, y)] = ribbon(x as f32 / w as f32, y as f32 / h as f32, dark, vivid);
                }
            }
            Arc::new(image)
        });
        Self {
            rect,
            crop: Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.)),
            original,
        }
    }

    /// <summary>保留共享圖片的引用作為快取身分。按比例置中裁切，直式圖片不會被拉寬。</summary>
    pub fn custom(ctx: &Context, rect: Rect, image: Arc<ColorImage>) -> Option<Self> {
        let [w, h] = image.size;
        if w == 0
            || h == 0
            || w > 4096
            || h > 4096
            || w * h != image.pixels.len()
            || w.max(h) > ctx.input(|i| i.max_texture_side)
        {
            return None;
        }
        let key = Id::new(("bricks.glass.image", Arc::as_ptr(&image)));
        let original = cached(ctx, key, || image);
        let scale = rect.aspect_ratio() / (w as f32 / h as f32);
        let crop = Rect::from_center_size(
            egui::pos2(0.5, 0.5),
            vec2(scale.min(1.), scale.recip().min(1.)),
        );
        Some(Self {
            rect,
            crop,
            original,
        })
    }

    /// <summary>原始底圖只在面板外側顯示清晰輪廓。</summary>
    pub fn shape(&self, radius: u8) -> Shape {
        RectShape::filled(self.rect, radius, Ink::WHITE)
            .with_texture(self.original.texture.id(), self.crop)
            .into()
    }

    /// <summary>套用圖片裁切。保留視窗外頂點的原座標，插值後才由紋理取樣器限制邊界，避免長卡捲動時拉伸背景。</summary>
    pub fn uv(&self, p: Pos2) -> Pos2 {
        let local = (p - self.rect.min) / self.rect.size();
        self.crop.min + local * self.crop.size()
    }

    /// <summary>模糊強度使用短邊比例。相同半徑沿用快取，零強度完全略過濾波。</summary>
    pub fn blurred(&self, ctx: &Context, blur: u8) -> Source {
        if blur == 0 {
            return self.original.clone();
        }
        let full = &self.original.image;
        // 保留全尺寸外景與銳利折射。大圖的柔焦底稿只縮一次，拖曳時不反覆濾過數百萬像素。
        let step = full.width().max(full.height()).div_ceil(768);
        let image = if full.pixels.len() > 768 * 768 {
            self.original.smaller.get_or_init(|| reduce(full, step))
        } else {
            full
        };
        let size = image.width().min(image.height());
        let radius = (size * usize::from(blur)).div_ceil(1500);
        let key = Id::new(("bricks.glass.blur", self.original.texture.id(), radius));
        cached(ctx, key, || Arc::new(soften(image, radius)))
    }
}

/// <summary>以等面積分區平均預乘像素。非整除尺寸也會取到最右及最底一列，避免細紋取樣偏色。</summary>
fn reduce(image: &ColorImage, step: usize) -> ColorImage {
    let [w, h] = image.size;
    let [cols, rows] = [w.div_ceil(step), h.div_ceil(step)];
    let mut small = ColorImage::filled([cols, rows], Ink::TRANSPARENT);
    for y in 0..rows {
        let top = y * h / rows;
        let bottom = (y + 1) * h / rows;
        for x in 0..cols {
            let left = x * w / cols;
            let right = (x + 1) * w / cols;
            let count = ((right - left) * (bottom - top)) as u32;
            let mut sum = [0u32; 4];
            for row in top..bottom {
                for pixel in &image.pixels[row * w + left..row * w + right] {
                    for k in 0..4 {
                        sum[k] += u32::from(pixel[k]);
                    }
                }
            }
            let [r, g, b, a] = sum.map(|v| ((v + count / 2) / count) as u8);
            small[(x, y)] = Ink::from_rgba_premultiplied(r, g, b, a);
        }
    }
    small
}

/// <summary>多層曲面在亮部交會，留下可穿過鏡片邊緣的細色帶。一般頁面減弱底圖，避免干擾正文。</summary>
fn ribbon(x: f32, y: f32, dark: bool, vivid: bool) -> Ink {
    let wave = (x * 5.2 - 0.8).sin();
    let a = y - 0.46 - 0.28 * wave + 0.22 * x;
    let b = y - 0.80 + 0.54 * x - 0.16 * (x * 7.4 + 1.3).cos();
    let c = y - 0.94 + 0.44 * x + 0.13 * (x * 5.0).sin();
    let mut color = mix(hex(0x1366de), hex(0x62ede1), 0.85 * x + 0.35 * y);
    color = mix(color, hex(0xdeeaff), (1. + a * 3.4).powi(3));
    if a > 0. {
        color = mix(hex(0x7875fc), hex(0xffb2a4), x + a * 0.65);
        color = mix(color, hex(0xffefd8), (1. - 7. * a).powi(3));
    }
    if b > -0.004 {
        let below = color;
        color = mix(hex(0xef498b), hex(0xffb56a), x + b * 0.45);
        color = mix(color, hex(0xffeed2), (1. - b * 6.).powi(3));
        color = mix(below, color, 0.5 + b * 125.);
    }
    if c > -0.004 {
        let below = color;
        color = mix(hex(0x3835ad), hex(0x398ef8), x + c * 1.4);
        color = mix(color, hex(0xbbb0ff), (1. - c * 7.).powi(3));
        color = mix(below, color, 0.5 + c * 125.);
    }
    let base = if dark { hex(0x111925) } else { hex(0xf7faff) };
    let strength = match (dark, vivid) {
        (true, true) => 0.72,
        (false, true) => 0.96,
        (true, false) => 0.23,
        (false, false) => 0.34,
    };
    mix(base, color, strength)
}

/// <summary>兩輪可分離方框濾波近似柔焦。每行只累加進出視窗的像素，成本不隨半徑成倍增加。</summary>
fn soften(image: &ColorImage, radius: usize) -> ColorImage {
    let [w, h] = image.size;
    let mut output = image.clone();
    let mut temp = vec![Ink::TRANSPARENT; w * h];
    for _ in 0..2 {
        pass(&output.pixels, &mut temp, w, radius);
        pass(&temp, &mut output.pixels, h, radius);
    }
    output
}

/// <summary>寫入時轉置，下次仍可連續讀取。對預乘色和透明度一起平均，邊界重複端點避免黑邊。</summary>
fn pass(input: &[Ink], output: &mut [Ink], width: usize, radius: usize) {
    let height = input.len() / width;
    let count = (radius * 2 + 1) as u32;
    for (y, row) in input.chunks_exact(width).enumerate() {
        let mut sum = [0u32; 4];
        for i in 0..=2 * radius {
            let pixel = row[i.saturating_sub(radius).min(width - 1)];
            for k in 0..4 {
                sum[k] += u32::from(pixel[k]);
            }
        }
        for x in 0..width {
            let [r, g, b, a] = sum.map(|v| ((v + count / 2) / count) as u8);
            output[x * height + y] = Ink::from_rgba_premultiplied(r, g, b, a);
            let left = row[x.saturating_sub(radius)];
            let right = row[(x + radius + 1).min(width - 1)];
            for k in 0..4 {
                sum[k] = sum[k] - u32::from(left[k]) + u32::from(right[k]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// <summary>不規則尺寸的最後一格也要參與平均，純色濾過兩輪後保持相同透明度。</summary>
    #[test]
    fn glass_filter_boundaries() {
        let blue = Ink::from_rgba_premultiplied(0, 0, 90, 90);
        let mut image = ColorImage::filled([5, 5], Ink::TRANSPARENT);
        image[(4, 4)] = blue;
        let small = reduce(&image, 3);
        assert_eq!(small.size, [2, 2]);
        assert_eq!(small[(1, 1)], Ink::from_rgba_premultiplied(0, 0, 10, 10));
        let solid = ColorImage::filled([1, 7], blue);
        assert_eq!(soften(&solid, 4), solid);
    }

    /// <summary>大圖清晰層保留原尺寸，柔焦層有界。格式不符時不會提交有問題的紋理。</summary>
    #[test]
    fn glass_image_limits() -> Result<(), &'static str> {
        let ctx = Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(320., 140.));
        let mut image = ColorImage::filled([1025, 769], Ink::WHITE);
        image.size = [1025, 770];
        assert!(Backdrop::custom(&ctx, rect, Arc::new(image.clone())).is_none());
        image.size = [1025, 769];
        let source = Backdrop::custom(&ctx, rect, Arc::new(image)).ok_or("原圖")?;
        assert_eq!(source.blurred(&ctx, 0).image.size, [1025, 769]);
        assert!(source.original.smaller.get().is_none());
        assert_eq!(source.blurred(&ctx, 52).image.size, [513, 385]);
        Ok(())
    }
}
