//! 在圖鑑與一般程式中共享的向量預覽元件。資源只在持有此物件期間保留。
use crate::{View, svg};
use egui::{Context, vec2};
use std::time::Duration;

#[derive(Default)]
pub struct VectorPreview {
    pub image: Option<svg::Image>,
    pub error: Option<String>,
    pub rect: Option<egui::Rect>,
}
impl VectorPreview {
    /// <summary>只在全部圖層建立成功後切換預覽，錯誤時保留現有圖片與時間位置。</summary>
    pub fn import_vector(
        &mut self,
        ctx: &Context,
        doc: crate::svg::Document,
    ) -> Result<(), String> {
        if let Some(image) = &mut self.image {
            image.replace(ctx, doc)?;
        } else {
            self.image = Some(doc.upload(ctx)?);
        }
        self.error = None;
        ctx.request_repaint();
        Ok(())
    }

    /// <summary>僅接受一次一份本地圖形。記憶體拖曳採用同一條有界解析路徑。</summary>
    fn import_dropped(&mut self, ctx: &Context, files: &[egui::DroppedFile]) {
        use crate::svg::Document;
        let document = match files {
            [file] => match (&file.path, &file.bytes) {
                (Some(path), _) => Document::open(path, 256),
                (_, Some(bytes)) if file.name.to_ascii_lowercase().ends_with(".svg") => {
                    Document::from_bytes(bytes, 256)
                }
                _ => Err("請拖入一份 SVG 圖片".into()),
            },
            _ => Err("每次請只拖入一份 SVG 圖片".into()),
        };
        if let Err(error) = document.and_then(|doc| self.import_vector(ctx, doc)) {
            self.error = Some(error.chars().take(96).collect());
        }
    }

    /// <summary>拖入單份檔案後可播放、暫停、調整時間或還原。失敗時保留上一張成功載入的圖片。</summary>
    pub fn show(&mut self, panel: &mut View<'_>) {
        self.rect = None;
        let t = panel.palette();
        let ctx = panel.native().ctx().clone();
        let files = ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        if !files.is_empty() {
            self.import_dropped(&ctx, &files);
        }
        let raw = panel.native();
        raw.horizontal(|ui| {
            if let Some(image) = &self.image {
                self.rect = Some(image.show(ui, vec2(96., 96.), "本地向量圖片").rect);
                ui.vertical(|ui| {
                    ui.strong(if image.is_animated() {
                        "動態向量圖"
                    } else {
                        "靜態向量圖"
                    });
                    let [_, _, w, h] = image.view_box();
                    ui.label(format!("{w} × {h}  ·  {} 個圖層", image.layer_count()));
                    if ui.button("還原鏽磚標誌").clicked() {
                        self.rect = None;
                    }
                });
                if self.rect.is_none() {
                    self.image = None;
                    self.error = None;
                    ui.ctx().request_repaint();
                }
            } else {
                crate::brand_mark(t.paper.g() < 128).show(ui, vec2(68., 68.), "");
                ui.vertical(|ui| {
                    ui.strong("Rust UI Bricks（鏽磚）");
                    ui.label(if crate::svg::reduced_motion() {
                        "依系統偏好顯示靜態標誌"
                    } else {
                        "向量標誌 · 明暗主題同步"
                    });
                });
            }
        });
        if let Some(error) = &self.error {
            raw.colored_label(t.danger, format!("未載入 · {error}"));
        }
        panel.note("拖入一份 SVG 即可預覽 · 上限 256 KiB · 切換元件即釋放");
        // 開合 4.4 秒與掃光 6 秒，兩條軌道每 66 秒重新對齊。
        let cycle = match &self.image {
            Some(image) => image.longest_cycle(),
            None => Some(Duration::from_secs(66)),
        };
        if let Some(length) = cycle {
            let mut playing = !crate::svg::paused(panel.native().ctx());
            if panel.switch(
                if self.image.is_some() {
                    "播放向量動畫"
                } else {
                    "播放標誌動畫"
                },
                &mut playing,
            ) {
                crate::svg::set_paused(panel.native().ctx(), !playing);
            }
            if !playing {
                let (base, mut ms, last) =
                    preview_range(crate::svg::position(panel.native().ctx()), length);
                if panel.slider("播放時間（毫秒）", &mut ms, 0..=last, 1) {
                    crate::svg::seek(
                        panel.native().ctx(),
                        base.saturating_add(Duration::from_millis(ms as u64)),
                    );
                }
            }
        }
    }
}
/// <summary>用最長軌道劃分滑桿範圍，保留目前所在段落的絕對時間，其他軌道不會跳回首段。</summary>
pub fn preview_range(time: Duration, length: Duration) -> (Duration, i32, i32) {
    let span = (length.as_secs_f64() * 1000.)
        .round()
        .clamp(1., i32::MAX as f64) as u128;
    let offset = (time.as_millis() % span) as i32;
    let base = time.saturating_sub(
        Duration::from_millis(offset as u64)
            + Duration::from_nanos(u64::from(time.subsec_nanos() % 1_000_000)),
    );
    (base, offset, span as i32 - 1)
}
