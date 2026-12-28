//! Rust UI Bricks（鏽磚）原生 SVG 圖層。建置或匯入時解析，播放時只插值和繪製紋理。
//! 動畫狀態由使用者或視窗持有，沒有全域時鐘、執行緒或離開視窗後仍運行的回呼。
use egui::epaint::{TextureManager, mutex::RwLock};
use egui::{Color32, ColorImage, Context, Id, Rect, TextureHandle, TextureOptions, Ui, pos2, vec2};
use std::{
    path::Path,
    sync::{Arc, Weak},
    time::Duration,
};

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
/// <summary>內嵌與執行時載入的關鍵幀共用借用視圖，取樣期間不複製陣列。</summary>
struct Curve<'a> {
    duration: f32,
    ease: [f32; 4],
    origin: [f32; 2],
    movement: &'a [(f32, [f32; 4])],
    alpha: &'a [(f32, f32)],
}
/// <summary>內外圖層共用同一條合成規則，從最內層的局部變換向外累計。</summary>
fn pose<'a>(
    view_box: [f32; 4],
    chain: &[usize],
    side: u32,
    sweep: [f32; 2],
    time: Duration,
    lookup: impl Fn(usize) -> Option<Curve<'a>>,
) -> Option<Pose> {
    let mut p = Pose {
        offset: [0.; 2],
        scale: 1.,
        radians: 0.,
        opacity: 1.,
        tile: 0,
    };
    for (depth, &id) in chain.iter().rev().enumerate() {
        let track = lookup(id)?;
        let cycle = f64::from(track.duration);
        let t = ((time.as_secs_f64() % cycle) / cycle) as f32;
        if let Some((a, b, k)) = span(track.alpha, t, track.ease) {
            p.opacity *= a + (b - a) * k;
        }
        if let Some((a, b, k)) = span(track.movement, t, track.ease) {
            let [x, y, s, r] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
            if depth == 0 && side > 1 {
                let [lo, hi] = sweep;
                let u = ((x - lo) / (hi - lo)).clamp(0., 1.);
                p.tile = (u * (side * side - 1) as f32).round() as u32;
            } else {
                // 內層的平移也要乘上外層縮放。視野框原點不一定是零。
                let center = vec2(track.origin[0] - view_box[0], track.origin[1] - view_box[1]);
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

/// <summary>在同一個繪製路徑套用裝置倍率、裁切、紋理座標與旋轉中心。</summary>
fn draw_layers(
    ui: &Ui,
    bounds: Rect,
    view_box: [f32; 4],
    len: usize,
    mut layer: impl FnMut(usize) -> Option<(Pose, u32, egui::TextureId)>,
) {
    if !bounds.is_positive() || !ui.is_rect_visible(bounds) {
        return;
    }
    let [_, _, w, h] = view_box;
    let zoom = (bounds.width() / w).min(bounds.height() / h);
    let size = vec2(w, h) * zoom;
    let start = bounds.center() - size * 0.5;
    let painter = ui.painter_at(bounds);
    for index in 0..len {
        let Some((p, tiles, id)) = layer(index) else {
            continue;
        };
        if tiles == 0 || p.opacity < 0.002 {
            continue;
        }
        let origin = start + vec2(p.offset[0], p.offset[1]) * zoom;
        let side = tiles as f32;
        let uv = Rect::from_min_size(
            pos2(
                (p.tile % tiles) as f32 / side,
                (p.tile / tiles) as f32 / side,
            ),
            vec2(1. / side, 1. / side),
        );
        let rect = Rect::from_min_size(origin, size * p.scale);
        let tint = Color32::WHITE.gamma_multiply(p.opacity);
        if p.radians == 0. {
            painter.image(id, rect, uv, tint);
        } else {
            let mut mesh = egui::Mesh::with_texture(id);
            mesh.add_rect_with_uv(rect, uv, tint);
            mesh.rotate(egui::emath::Rot2::from_angle(p.radians), origin);
            painter.add(egui::Shape::mesh(mesh));
        }
    }
}

impl Asset {
    /// <summary>純時間取樣，不讀時鐘或配置堆積記憶體。適用於外部宿主與確定性重播。</summary>
    pub fn sample(&self, index: usize, time: Duration) -> Option<Pose> {
        let layer = self.layers.get(index)?;
        pose(
            self.view_box,
            layer.tracks,
            layer.side,
            layer.sweep,
            time,
            |i| {
                let t = self.tracks.get(i)?;
                Some(Curve {
                    duration: t.duration,
                    ease: t.ease,
                    origin: t.origin,
                    movement: t.movement,
                    alpha: t.alpha,
                })
            },
        )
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
        draw_layers(ui, bounds, self.view_box, self.layers.len(), |i| {
            let p = self.sample(i, time)?;
            if p.opacity < 0.002 {
                return None;
            }
            Some((p, self.layers[i].side, self.texture(ui.ctx(), i)?.id()))
        });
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
            clock(ui)
        };
        self.paint(ui, rect, time);
    }
}

/// <summary>執行時解析完成的向量圖片，可在沒有視窗的情況下先驗證來源及資源上限。</summary>
pub struct Document(bricks_svg_core::Prepared);

/// <summary>沿用介面核准的本機字型，不掃描額外的系統字庫。讀取時也限制檔案成長。</summary>
fn label_fonts() -> Vec<Vec<u8>> {
    use std::io::Read;
    let mut fonts = Vec::new();
    let mut remaining = 128 * 1024 * 1024;
    let latin = Path::new("/System/Library/Fonts/HelveticaNeue.ttc");
    let chinese = crate::skin::chinese();
    for path in [Some(latin), chinese.as_deref()].into_iter().flatten() {
        // 避免誤設的字型路徑在開啟命名管線時阻塞。開檔後仍重新量測實際檔案。
        if !path.is_file() {
            continue;
        }
        let Ok(file) = std::fs::File::open(path) else {
            continue;
        };
        let Ok(meta) = file.metadata() else {
            continue;
        };
        if !meta.is_file() || meta.len() > remaining {
            continue;
        }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        if let Ok(len) = file.take(remaining + 1).read_to_end(&mut bytes)
            && len as u64 <= remaining
        {
            remaining -= len as u64;
            fonts.push(bytes);
        }
    }
    fonts
}

impl Document {
    const FONTS: bricks_svg_core::FontSource = bricks_svg_core::FontSource {
        load: label_fonts,
        wide_preview: false,
    };
    const PREVIEW: bricks_svg_core::FontSource = bricks_svg_core::FontSource {
        wide_preview: true,
        ..Self::FONTS
    };

    /// <summary>以圖鑑預覽尺寸讀取本地圖片，含文字的寬幅圖提高細節解析度，掃光圖集保留原預算。</summary>
    pub fn open_preview(path: impl AsRef<Path>) -> Result<Self, String> {
        bricks_svg_core::read_file(path.as_ref(), 256, Some(Self::PREVIEW)).map(Self)
    }

    /// <summary>使用與本地預覽相同的尺寸規則讀取記憶體中的向量圖。</summary>
    pub fn preview_from_bytes(bytes: &[u8]) -> Result<Self, String> {
        bricks_svg_core::decode_with_fonts(bytes, 256, Some(Self::PREVIEW)).map(Self)
    }

    /// <summary>讀取最多 256 KiB 的 UTF-8 向量圖片。長邊是每層的實體像素數。</summary>
    pub fn from_bytes(bytes: &[u8], long_edge: u32) -> Result<Self, String> {
        bricks_svg_core::decode_with_fonts(bytes, long_edge, Some(Self::FONTS)).map(Self)
    }

    /// <summary>只讀本地一般檔案。不會載入連結圖片或執行程式碼。</summary>
    pub fn open(path: impl AsRef<Path>, long_edge: u32) -> Result<Self, String> {
        bricks_svg_core::read_file(path.as_ref(), long_edge, Some(Self::FONTS)).map(Self)
    }

    /// <summary>檢查是否含有動畫，讓宿主在建立圖形資源前選擇播放或靜態預覽。</summary>
    pub fn is_animated(&self) -> bool {
        !self.0.tracks.is_empty()
    }

    /// <summary>將已驗證圖層一次轉交給指定圖形裝置。先檢查所有圖層，失敗時不留下部分紋理。</summary>
    pub fn upload(self, ctx: &Context) -> Result<Image, String> {
        let max = ctx.input(|i| i.max_texture_side);
        if self
            .0
            .layers
            .iter()
            .any(|l| l.pixels.width() as usize > max || l.pixels.height() as usize > max)
        {
            return Err("裝置不支援此紋理尺寸".into());
        }
        let mut layers = Vec::with_capacity(self.0.layers.len());
        let mut dark_paper = None;
        for layer in self.0.layers {
            let size = [
                layer.pixels.width() as usize,
                layer.pixels.height() as usize,
            ];
            if layer.lettering && layer.side == 1 {
                // 字標只在上傳時取樣。透明處無權重，半透明邊緣以預乘通道累計亮度。
                let mut light = 0u64;
                let mut alpha = 0u64;
                for px in layer.pixels.pixels().iter().step_by(4) {
                    light +=
                        3 * u64::from(px.red()) + 6 * u64::from(px.green()) + u64::from(px.blue());
                    alpha += u64::from(px.alpha());
                }
                if alpha != 0 {
                    dark_paper = Some(light > alpha * 6);
                }
            }
            // 原生光柵化器已經預乘透明度。再次預乘會讓半透明邊緣發黑。
            let pixels = ColorImage::from_rgba_premultiplied(size, layer.pixels.data());
            let handle = ctx.load_texture("bricks.svg.import", pixels, TextureOptions::LINEAR);
            layers.push(ImageLayer {
                handle,
                side: layer.side,
                sweep: layer.sweep,
                tracks: layer.tracks,
            });
        }
        Ok(Image {
            logo: None,
            dark_paper,
            device: Arc::downgrade(&ctx.tex_manager()),
            layers,
            tracks: self.0.tracks,
            view_box: self.0.view_box,
            sha256: self.0.sha256,
        })
    }
}

/// <summary>使用者圖片的紋理由圖片本身持有。替換圖片或關閉視窗時由最後一個持有者歸還。</summary>
struct ImageLayer {
    handle: TextureHandle,
    tracks: Vec<usize>,
    side: u32,
    sweep: [f32; 2],
}

/// <summary>執行時載入的 SVG。擁有裝置紋理，不寫入永久快取，也不持有視窗本身。</summary>
pub struct Image {
    pub(crate) logo: Option<crate::BrandLogo>,
    pub(crate) dark_paper: Option<bool>,
    device: Weak<RwLock<TextureManager>>,
    layers: Vec<ImageLayer>,
    tracks: Vec<bricks_svg_core::Track>,
    view_box: [f32; 4],
    sha256: String,
}

impl Image {
    /// <summary>先建立候選圖片，全部成功才替換。重新載入相同圖檔時也可切換取樣解析度。</summary>
    pub fn replace(&mut self, ctx: &Context, document: Document) -> Result<(), String> {
        let next = document.upload(ctx)?;
        *self = next;
        ctx.request_repaint();
        Ok(())
    }

    /// <summary>取得原始檔案摘要，與內嵌版本使用相同格式。</summary>
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// <summary>取得來源座標系的起點、寬度與高度。</summary>
    pub fn view_box(&self) -> [f32; 4] {
        self.view_box
    }

    /// <summary>回報實際建立的繪製層數。</summary>
    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    /// <summary>靜態圖不要求週期性重繪。</summary>
    pub fn is_animated(&self) -> bool {
        !self.tracks.is_empty()
    }

    /// <summary>傳回最長軌道的單次播放時間。多條週期不一定同時結束，靜態圖片沒有週期。</summary>
    pub fn longest_cycle(&self) -> Option<Duration> {
        self.tracks
            .iter()
            .map(|t| Duration::from_secs_f32(t.duration))
            .max()
    }

    /// <summary>只有相同紋理管理器才能使用這組識別碼。不同裝置必須重新上傳。</summary>
    pub fn belongs_to(&self, ctx: &Context) -> bool {
        std::ptr::eq(self.device.as_ptr(), Arc::as_ptr(&ctx.tex_manager()))
    }

    /// <summary>用應用提供的時間取樣。所有關鍵幀在匯入時建立，播放不需要配置。</summary>
    pub fn sample(&self, index: usize, time: Duration) -> Option<Pose> {
        let l = self.layers.get(index)?;
        pose(self.view_box, &l.tracks, l.side, l.sweep, time, |i| {
            let t = self.tracks.get(i)?;
            Some(Curve {
                duration: t.duration,
                ease: t.ease,
                origin: t.origin,
                movement: &t.movement,
                alpha: &t.alpha,
            })
        })
    }

    /// <summary>依外部時間繪製。跨裝置使用回傳 false，不提交錯誤紋理識別碼。</summary>
    pub fn paint(&self, ui: &Ui, rect: Rect, time: Duration) -> bool {
        if !self.belongs_to(ui.ctx()) {
            return false;
        }
        draw_layers(ui, rect, self.view_box, self.layers.len(), |i| {
            let l = &self.layers[i];
            Some((self.sample(i, time)?, l.side, l.handle.id()))
        });
        true
    }

    /// <summary>以視窗時間軸顯示圖片，遵循暫停及減少動效偏好。名稱供輔助技術使用。</summary>
    pub fn show(&self, ui: &mut Ui, size: egui::Vec2, name: &str) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
        if !name.is_empty() {
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, name));
        }
        if ui.is_rect_visible(rect) && self.belongs_to(ui.ctx()) {
            let time = if self.is_animated() {
                clock(ui)
            } else {
                Duration::ZERO
            };
            self.paint(ui, rect, time);
        }
        response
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

/// <summary>只有能讀取且明確要求減少動效時才限制手動播放。未知平台仍由播放器預設暫停。</summary>
pub(crate) fn system_reduces_motion() -> bool {
    cfg!(target_os = "macos") && reduced_motion()
}

/// <summary>依視窗識別播放狀態，避免同一圖形上下文的次視窗互相改變暫停設定。</summary>
fn key(ctx: &Context) -> Id {
    Id::new(("bricks.svg.clock", ctx.viewport_id()))
}

/// <summary>讀取應用的暫停設定，系統減少動效另有較高優先權。</summary>
pub fn paused(ctx: &Context) -> bool {
    let id = key(ctx);
    ctx.data(|d| {
        d.get_temp::<Player>(id)
            .map_or(!cfg!(target_os = "macos"), |v| v.paused)
    })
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
fn clock(ui: &Ui) -> Duration {
    let ctx = ui.ctx();
    // 局部靜止不推進、不清零共享時鐘，也不排程。明確暫停後仍按指定影格預覽。
    if ui.style().animation_time <= 0. {
        return if paused(ctx) {
            position(ctx)
        } else {
            Duration::ZERO
        };
    }
    let id = key(ctx);
    let (now, visible) = ctx.input(|i| {
        (
            i.time,
            i.viewport().focused == Some(true) && i.viewport().minimized != Some(true),
        )
    });
    // 讀不到偏好的平台在使用者指定播放前保持靜止。可取得的系統偏好始終優先。
    let preference = if visible && !paused(ctx) && cfg!(target_os = "macos") {
        Some(reduced_motion())
    } else {
        None
    };
    let (time, playing) = advance_window(ctx, id, now, visible, preference);
    if playing {
        ctx.request_repaint_after(Duration::from_millis(33));
    }
    time
}

/// <summary>無法取得系統偏好時僅禁止自動播放，仍接受明確的播放、定位與暫停要求。</summary>
fn advance_window(
    ctx: &Context,
    id: Id,
    now: f64,
    visible: bool,
    preference: Option<bool>,
) -> (Duration, bool) {
    let reduced = preference == Some(true);
    ctx.data_mut(|d| {
        let p = d.get_temp_mut_or::<Player>(
            id,
            Player {
                paused: !cfg!(target_os = "macos"),
                ..Default::default()
            },
        );
        (
            p.advance(now, visible, reduced),
            !p.paused && visible && !reduced,
        )
    })
}

/// <summary>模擬無偏好、系統減少動作及回到可播放狀態。確認中間時間不會被追補。</summary>
#[cfg(test)]
#[test]
fn explicit_playback() {
    let ctx = Context::default();
    let id = key(&ctx);
    assert_eq!(paused(&ctx), !cfg!(target_os = "macos"));
    set_paused(&ctx, true);
    assert_eq!(
        advance_window(&ctx, id, 1., true, None),
        (Duration::ZERO, false)
    );
    set_paused(&ctx, false);
    assert_eq!(
        advance_window(&ctx, id, 2., true, None),
        (Duration::ZERO, true)
    );
    assert_eq!(
        advance_window(&ctx, id, 2.125, true, None),
        (Duration::from_millis(125), true)
    );
    assert_eq!(
        advance_window(&ctx, id, 2.25, true, Some(true)),
        (Duration::ZERO, false)
    );
    assert_eq!(
        advance_window(&ctx, id, 3., true, Some(false)),
        (Duration::ZERO, true)
    );
    seek(&ctx, Duration::from_millis(625));
    assert_eq!(
        advance_window(&ctx, id, 4., true, None),
        (Duration::from_millis(625), false)
    );
}
