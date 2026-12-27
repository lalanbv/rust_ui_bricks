//! 輸入與繪製分離的原生畫布。沒有圖形裝置的宿主也可上傳相同的 RGBA 紋理。
use crate::egui::{
    self, Color32, ColorImage, Pos2, TextureId,
    epaint::{ImageData, Primitive, Vertex},
};
use std::{collections::HashMap, sync::Arc};

/// <summary>每一份 egui 上下文對應一個畫布，紋理變更必須按幀順序交付。</summary>
#[derive(Default)]
pub struct Canvas {
    textures: HashMap<TextureId, Arc<ColorImage>>,
    free: Vec<TextureId>,
}
impl Canvas {
    /// <summary>即使這一幀不需要顯示，也要套用增量字形。釋放指令等當幀畫完才生效。</summary>
    pub fn update(&mut self, delta: &egui::TexturesDelta) {
        for id in self.free.drain(..) {
            self.textures.remove(&id);
        }
        for (key, change) in &delta.set {
            let ImageData::Color(data) = &change.image;
            if let Some([x, y]) = change.pos {
                if let Some(old) = self.textures.get_mut(key) {
                    let atlas = Arc::make_mut(old);
                    let stride = atlas.width();
                    if x.saturating_add(data.width()) > stride
                        || y.saturating_add(data.height()) > atlas.height()
                    {
                        continue;
                    }
                    for (i, line) in data.pixels.chunks_exact(data.width()).enumerate() {
                        let start = (i + y) * stride + x;
                        atlas.pixels[start..start + line.len()].copy_from_slice(line);
                    }
                }
            } else {
                self.textures.insert(*key, data.clone());
            }
        }
        self.free.extend(&delta.free);
    }
    /// <summary>把同一份元件網格轉成非預乘像素。座標、裁切和取樣都以實際像素中心為準。</summary>
    pub fn paint(
        &self,
        ctx: &egui::Context,
        output: egui::FullOutput,
        size: [usize; 2],
    ) -> Result<Vec<u8>, String> {
        let [width, height] = size;
        let scale = output.pixels_per_point;
        let count = width
            .checked_mul(height)
            .filter(|&n| n > 0 && n <= 4096 * 4096)
            .ok_or("畫布尺寸不符")?;
        let mut pixels = vec![[0u8; 4]; count];
        for clipped in ctx.tessellate(output.shapes, scale) {
            let Primitive::Mesh(mesh) = clipped.primitive else {
                return Err("外部圖形回呼需交給原宿主".into());
            };
            let atlas = self.textures.get(&mesh.texture_id).ok_or("尚未上傳紋理")?;
            let clip = clipped.clip_rect * scale;
            let bounds = egui::Rect::from_min_max(clip.min.round(), clip.max.round()).intersect(
                egui::Rect::from_min_max(Pos2::ZERO, egui::pos2(width as f32, height as f32)),
            );
            if !bounds.is_positive() {
                continue;
            }
            for tri in mesh.indices.as_chunks::<3>().0 {
                let v = |i: usize| {
                    let mut v = mesh.vertices[tri[i] as usize];
                    v.pos *= scale;
                    v
                };
                triangle(&mut pixels, width, bounds, [v(0), v(1), v(2)], atlas);
            }
        }
        for value in &mut pixels {
            if value[3] != 255 {
                *value = Color32::from_rgba_premultiplied(value[0], value[1], value[2], value[3])
                    .to_srgba_unmultiplied();
            }
        }
        Ok(pixels.into_flattened())
    }
}
/// <summary>雙線性取樣以支援分數座標的文字與抗鋸齒邊緣。</summary>
fn sample(image: &ColorImage, uv: Pos2) -> [f32; 4] {
    let w = image.width() - 1;
    let h = image.height() - 1;
    let x = (uv.x * image.width() as f32 - 0.5).clamp(0., w as f32);
    let y = (uv.y * image.height() as f32 - 0.5).clamp(0., h as f32);
    let i = x as usize;
    let j = y as usize;
    let xf = x - i as f32;
    let yf = y - j as f32;
    let at = |u: usize, v: usize| image.pixels[u.min(w) + v.min(h) * image.width()].to_array();
    let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
    std::array::from_fn(|k| {
        ((a[k] as f32 * (1. - xf) + b[k] as f32 * xf) * (1. - yf)
            + (c[k] as f32 * (1. - xf) + d[k] as f32 * xf) * yf)
            / 255.
    })
}
/// <summary>逆時針統一邊界規則。共用邊只畫一次，避免半透明材質沿對角出現深線。</summary>
fn triangle(
    pixels: &mut [[u8; 4]],
    stride: usize,
    clip: egui::Rect,
    [a, mut b, mut c]: [Vertex; 3],
    atlas: &ColorImage,
) {
    let edge = |p: Pos2, q: Pos2, r: Pos2| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    let area = edge(a.pos, b.pos, c.pos);
    if !area.is_finite() || area.abs() < 1e-6 {
        return;
    }
    if area < 0. {
        std::mem::swap(&mut b, &mut c);
    }
    let inv = area.abs().recip();
    let left = a.pos.min(b.pos).min(c.pos).max(clip.min);
    let right = a.pos.max(b.pos).max(c.pos).min(clip.max);
    let is_top_left = |p: Pos2, q: Pos2| q.y < p.y || (q.y == p.y && q.x > p.x);
    let incl = [
        is_top_left(b.pos, c.pos),
        is_top_left(c.pos, a.pos),
        is_top_left(a.pos, b.pos),
    ];
    let flat = a.uv == Pos2::ZERO && b.uv == Pos2::ZERO && c.uv == Pos2::ZERO;
    let solid = flat && a.color == b.color && a.color == c.color && a.color.a() == 255;
    for y in left.y as usize..right.y.ceil() as usize {
        for x in left.x as usize..right.x.ceil() as usize {
            let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
            let u = edge(b.pos, c.pos, p);
            let v = edge(c.pos, a.pos, p);
            let w = edge(a.pos, b.pos, p);
            if u < 0.
                || v < 0.
                || w < 0.
                || (u == 0. && !incl[0])
                || (v == 0. && !incl[1])
                || (w == 0. && !incl[2])
            {
                continue;
            }
            let old = &mut pixels[y * stride + x];
            if solid {
                *old = a.color.to_array();
                continue;
            }
            let (u, v, w) = (u * inv, v * inv, w * inv);
            let tex = if flat {
                [1.; 4]
            } else {
                sample(atlas, a.uv + (b.uv - a.uv) * v + (c.uv - a.uv) * w)
            };
            let channel = |k: usize| {
                tex[k] * (a.color[k] as f32 * u + b.color[k] as f32 * v + c.color[k] as f32 * w)
            };
            let remain = 1. - channel(3) / 255.;
            for (k, dest) in old.iter_mut().enumerate() {
                *dest = (channel(k) + *dest as f32 * remain + 0.5) as u8;
            }
        }
    }
}
