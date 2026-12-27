//! Rust UI Bricks（鏽磚）原生 SVG 圖層。建置時解析，播放時只插值和繪製紋理。
//! 動畫狀態由使用者或視窗持有，沒有全域時鐘、執行緒或離開視窗後仍運行的回呼。
use egui::{Color32, ColorImage, Context, Id, Rect, TextureHandle, TextureOptions, Ui, pos2, vec2};
use std::time::Duration;

/// <summary>以秒為單位的循環軌道，各屬性的關鍵幀獨立插值。</summary>
#[doc(hidden)]
pub struct Track {
    pub duration: f32,
    pub ease: [f32; 4],
    pub origin: [f32; 2],
    pub movement: &'static [(f32, [f32; 4])],
    pub alpha: &'static [(f32, f32)],
}
/// <summary>建置產物的圖層及其由外至內的動畫軌道索引。</summary>
#[doc(hidden)]
pub struct Layer {
    pub png: &'static [u8],
    pub tracks: &'static [usize],
    pub side: u32,
    pub sweep: [f32; 2],
}
/// <summary>由 include_svg! 在建置時建立，可由多個視窗共用。紋理只在各視窗可見時上傳。</summary>
pub struct Asset {
    pub source: &'static str,
    pub sha256: &'static str,
    pub view_box: [f32; 4],
    #[doc(hidden)]
    pub layers: &'static [Layer],
    #[doc(hidden)]
    pub tracks: &'static [Track],
}

/// <summary>依橫向時間反解貝茲曲線參數。固定次數二分可處理端點斜率為零的曲線。</summary>
fn ease([x1, y1, x2, y2]: [f32; 4], x: f32) -> f32 {
    if x <= 0. || x >= 1. || (x1 == y1 && x2 == y2) {
        return x;
    }
    let bezier = |a: f32, b: f32, t: f32| {
        let u = 1. - t;
        3. * u * t * (u * a + t * b) + t * t * t
    };
    let (mut l, mut r) = (0., 1.);
    for _ in 0..16 {
        let m = (l + r) * 0.5;
        if bezier(x1, x2, m) < x {
            l = m;
        } else {
            r = m;
        }
    }
    bezier(y1, y2, (l + r) * 0.5)
}

/// <summary>尋找目前所在的時間段。編譯器保證首尾完整和時間嚴格遞增。</summary>
fn span<T: Copy>(frames: &[(f32, T)], t: f32, curve: [f32; 4]) -> Option<(T, T, f32)> {
    if frames.len() < 2 {
        return None;
    }
    let i = frames
        .partition_point(|v| v.0 <= t)
        .clamp(1, frames.len() - 1);
    let (start, a) = frames[i - 1];
    let (end, b) = frames[i];
    Some((a, b, ease(curve, (t - start) / (end - start))))
}

/// <summary>圖層相對於原始視野框的位移、縮放、透明度和紋理位置。</summary>
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub offset: [f32; 2],
    pub scale: f32,
    pub radians: f32,
    pub opacity: f32,
    pub tile: u32,
}
impl Asset {
    /// <summary>純時間取樣，不讀時鐘或配置堆積記憶體。適用於外部宿主與確定性重播。</summary>
    pub fn sample(&self, index: usize, time: Duration) -> Option<Pose> {
        let layer = self.layers.get(index)?;
        let mut p = Pose {
            offset: [0.; 2],
            scale: 1.,
            radians: 0.,
            opacity: 1.,
            tile: 0,
        };
        for (depth, &id) in layer.tracks.iter().rev().enumerate() {
            let track = self.tracks.get(id)?;
            let cycle = f64::from(track.duration);
            let t = ((time.as_secs_f64() % cycle) / cycle) as f32;
            if let Some((a, b, k)) = span(track.alpha, t, track.ease) {
                p.opacity *= a + (b - a) * k;
            }
            if let Some((a, b, k)) = span(track.movement, t, track.ease) {
                let [x, y, s, r] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
                if depth == 0 && layer.side > 1 {
                    let [lo, hi] = layer.sweep;
                    let u = ((x - lo) / (hi - lo)).clamp(0., 1.);
                    p.tile = (u * (layer.side * layer.side - 1) as f32).round() as u32;
                } else {
                    // 內層的平移也要乘上外層縮放。視野框原點不一定是零。
                    let center = vec2(
                        track.origin[0] - self.view_box[0],
                        track.origin[1] - self.view_box[1],
                    );
                    let mut relative = (vec2(p.offset[0], p.offset[1]) - center) * s;
                    if r != 0. {
                        relative = egui::emath::Rot2::from_angle(r) * relative;
                        p.radians += r;
                    }
                    let origin = relative + center + vec2(x, y);
                    p.offset = [origin.x, origin.y];
                    p.scale *= s;
                }
            }
        }
        Some(p)
    }

    /// <summary>各視窗以來源摘要和層號識別紋理。離開資料鎖後才讀取圖形裝置。</summary>
    fn texture(&self, ctx: &Context, index: usize) -> Option<TextureHandle> {
        let id = Id::new(("bricks.svg", self.sha256, index));
        if let Some(handle) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
            return Some(handle);
        }
        let mut reader = png::Decoder::new(std::io::Cursor::new(self.layers[index].png))
            .read_info()
            .ok()?;
        let len = reader.output_buffer_size()?.min(4 * 2048 * 2048);
        let mut bytes = vec![0; len];
        let info = reader.next_frame(&mut bytes).ok()?;
        if info.color_type != png::ColorType::Rgba
            || info.bit_depth != png::BitDepth::Eight
            || info.buffer_size() != len
        {
            return None;
        }
        let image =
            ColorImage::from_rgba_unmultiplied([info.width as usize, info.height as usize], &bytes);
        let handle = ctx.load_texture(self.source, image, TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
        Some(handle)
    }

    /// <summary>等比置中並裁剪到目標框。只繪圖，不接管焦點，供具名按鈕或自訂時鐘使用。</summary>
    pub fn paint(&self, ui: &Ui, bounds: Rect, time: Duration) {
        if !bounds.is_positive() || !ui.is_rect_visible(bounds) {
            return;
        }
        let [_, _, w, h] = self.view_box;
        let zoom = (bounds.width() / w).min(bounds.height() / h);
        let size = vec2(w, h) * zoom;
        let start = bounds.center() - size * 0.5;
        let painter = ui.painter_at(bounds);
        for (index, layer) in self.layers.iter().enumerate() {
            let Some(p) = self.sample(index, time) else {
                continue;
            };
            if p.opacity < 0.002 || layer.side == 0 {
                continue;
            }
            if let Some(tex) = self.texture(ui.ctx(), index) {
                let origin = start + vec2(p.offset[0], p.offset[1]) * zoom;
                let side = layer.side as f32;
                let uv = Rect::from_min_size(
                    pos2(
                        (p.tile % layer.side) as f32 / side,
                        (p.tile / layer.side) as f32 / side,
                    ),
                    vec2(1. / side, 1. / side),
                );
                let rect = Rect::from_min_size(origin, size * p.scale);
                let tint = Color32::WHITE.gamma_multiply(p.opacity);
                if p.radians == 0. {
                    painter.image(tex.id(), rect, uv, tint);
                } else {
                    let mut mesh = egui::Mesh::with_texture(tex.id());
                    mesh.add_rect_with_uv(rect, uv, tint);
                    mesh.rotate(egui::emath::Rot2::from_angle(p.radians), origin);
                    painter.add(egui::Shape::mesh(mesh));
                }
            }
        }
    }

    /// <summary>使用視窗共用的播放進度。獨立圖示提供可讀名稱，裝飾圖示傳入空字串。</summary>
    pub fn show(&self, ui: &mut Ui, size: egui::Vec2, name: &str) -> egui::Response {
        let (rect, r) = ui.allocate_exact_size(size, egui::Sense::hover());
        if !name.is_empty() {
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, name));
        }
        self.animate(ui, rect);
        r
    }

    /// <summary>圖層不可見時不安裝計時器、不解碼紋理。每個視窗只推進一次。</summary>
    pub fn animate(&self, ui: &Ui, rect: Rect) {
        if !ui.is_rect_visible(rect) {
            return;
        }
        let time = if self.tracks.is_empty() {
            Duration::ZERO
        } else {
            clock(ui.ctx())
        };
        self.paint(ui, rect, time);
    }
}

/// <summary>可移植播放時鐘，恢復及異常長幀不追補不可見時間。</summary>
#[derive(Clone, Copy, Default)]
pub struct Player {
    elapsed: Duration,
    last: Option<f64>,
    paused: bool,
}
impl Player {
    /// <summary>暫停保留位置，重新啟動後以第一個可見時間戳為起點。</summary>
    pub fn set_paused(&mut self, value: bool) {
        if value != self.paused {
            self.last = None;
            self.paused = value;
        }
    }
    /// <summary>裝置要求減少動作時回到靜止幀。時間倒退、非有限值與長時間遮蔽均不補播。</summary>
    pub fn advance(&mut self, now: f64, visible: bool, reduced: bool) -> Duration {
        if reduced {
            self.elapsed = Duration::ZERO;
        }
        if reduced || self.paused || !visible || !now.is_finite() {
            self.last = None;
        } else if let Some(last) = self.last.replace(now) {
            let delta = now - last;
            if delta > 0. && delta <= 0.25 {
                self.elapsed = self.elapsed.saturating_add(Duration::from_secs_f64(delta));
            }
        }
        self.elapsed
    }
}

/// <summary>查詢系統動效偏好，未提供讀取能力的宿主預設停用裝飾動畫。</summary>
pub fn reduced_motion() -> bool {
    #[cfg(target_os = "macos")]
    {
        objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// <summary>依視窗識別播放狀態，避免同一圖形上下文的次視窗互相改變暫停設定。</summary>
fn key(ctx: &Context) -> Id {
    Id::new(("bricks.svg.clock", ctx.viewport_id()))
}

/// <summary>讀取應用的暫停設定，系統減少動效另有較高優先權。</summary>
pub fn paused(ctx: &Context) -> bool {
    let id = key(ctx);
    ctx.data(|d| d.get_temp::<Player>(id).is_some_and(|v| v.paused))
}
/// <summary>取得此視窗的播放位置，不讀取時鐘或要求繪製。</summary>
pub fn position(ctx: &Context) -> Duration {
    let id = key(ctx);
    ctx.data(|d| {
        d.get_temp::<Player>(id)
            .map_or(Duration::ZERO, |p| p.elapsed)
    })
}
/// <summary>手動定位並暫停。恢復時由新時間點起播，不補算拖曳經過的時間。</summary>
pub fn seek(ctx: &Context, position: Duration) {
    let id = key(ctx);
    ctx.data_mut(|d| {
        let p = d.get_temp_mut_or_default::<Player>(id);
        p.set_paused(true);
        p.elapsed = position;
    });
    ctx.request_repaint();
}
/// <summary>同一視窗內所有自動播放的 SVG 一起暫停或恢復。</summary>
pub fn set_paused(ctx: &Context, value: bool) {
    let id = key(ctx);
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Player>(id).set_paused(value));
    ctx.request_repaint();
}

/// <summary>僅在前景播放，視窗失焦或縮小後由下一次宿主事件喚醒。</summary>
fn clock(ctx: &Context) -> Duration {
    let id = key(ctx);
    let (now, visible) = ctx.input(|i| {
        (
            i.time,
            i.viewport().focused == Some(true) && i.viewport().minimized != Some(true),
        )
    });
    let reduced = visible && !paused(ctx) && reduced_motion();
    let (time, playing) = ctx.data_mut(|d| {
        let p = d.get_temp_mut_or_default::<Player>(id);
        (
            p.advance(now, visible, reduced),
            !p.paused && visible && !reduced,
        )
    });
    if playing {
        ctx.request_repaint_after(Duration::from_millis(33));
    }
    time
}
