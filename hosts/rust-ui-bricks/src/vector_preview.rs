//! 在圖鑑與一般程式中共享的向量預覽元件。資源只在持有此物件期間保留。
use crate::{BrandLogo, OptionTile, View, svg};
use egui::{Context, vec2};
use std::time::Duration;

#[derive(Default)]
pub struct VectorPreview {
    pub image: Option<svg::Image>,
    pub error: Option<String>,
    pub rect: Option<egui::Rect>,
}
impl VectorPreview {
    /// <summary>以與拖入檔案相同的路徑載入品牌原稿。選取同一份原稿不重建字庫或紋理。</summary>
    pub fn select_logo(&mut self, ctx: &Context, logo: BrandLogo) -> Result<(), String> {
        if self
            .image
            .as_ref()
            .is_some_and(|i| i.logo == Some(logo) && i.belongs_to(ctx))
        {
            self.error = None;
            return Ok(());
        }
        self.import_vector(ctx, svg::Document::preview_from_bytes(logo.source())?)?;
        if let Some(image) = &mut self.image {
            image.logo = Some(logo);
        }
        Ok(())
    }

    /// <summary>切換到自訂檔案、還原或卸載後不再保留前一個原稿的選取狀態。</summary>
    pub fn selected_logo(&self) -> Option<BrandLogo> {
        self.image.as_ref()?.logo
    }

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
                (Some(path), _) => Document::open_preview(path),
                (_, Some(bytes)) if file.name.to_ascii_lowercase().ends_with(".svg") => {
                    Document::preview_from_bytes(bytes)
                }
                _ => Err("請拖入一份 SVG 圖片".into()),
            },
            _ => Err("每次請只拖入一份 SVG 圖片".into()),
        };
        if let Err(error) = document.and_then(|doc| self.import_vector(ctx, doc)) {
            self.error = Some(error.chars().take(96).collect());
        }
    }

    /// <summary>讓圖鑑及外部應用共用開關和預覽。區域偏好由呼叫者持有，換圖時不會變動。</summary>
    pub fn show_with_motion_control(&mut self, panel: &mut View<'_>, reduce: &mut bool) {
        panel.switch("此區減少動效", reduce);
        panel.with_reduced_motion(*reduce, |preview| self.show(preview));
    }

    /// <summary>拖入單份檔案後可播放、暫停、調整時間或還原。失敗時保留上一張成功載入的圖片。</summary>
    pub fn show(&mut self, panel: &mut View<'_>) {
        self.rect = None;
        let t = panel.palette();
        let reduced = panel.reduced_motion();
        let ctx = panel.native().ctx().clone();
        let files = ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        if !files.is_empty() {
            self.import_dropped(&ctx, &files);
        }
        let raw = panel.native();
        if let Some(image) = self.image.as_mut().filter(|img| {
            let [_, _, w, h] = img.view_box();
            w >= h * 2.
        }) {
            let [_, _, w, h] = image.view_box();
            let dark = image
                .dark_paper
                .unwrap_or(t.mode == bricks_tokens::ThemeMode::Dark);
            let mode = if dark {
                bricks_tokens::ThemeMode::Dark
            } else {
                bricks_tokens::ThemeMode::Light
            };
            let paper = crate::skin::Palette::brand(t.brand, mode).paper;
            egui::Frame::new()
                .fill(paper)
                .stroke(egui::Stroke::new(1_f32, t.border))
                .corner_radius(t.cards.control_radius(10))
                .inner_margin(egui::Margin::symmetric(10, 16))
                .show(raw, |ui| {
                    let width = ui.available_width().clamp(1., 384.);
                    ui.vertical_centered(|ui| {
                        self.rect = Some(
                            image
                                .show(ui, vec2(width, width * h / w), "本地向量圖片")
                                .rect,
                        );
                    });
                });
            raw.add_space(5.);
            raw.horizontal_wrapped(|ui| {
                ui.colored_label(
                    t.dim,
                    format!("{w} × {h}  ·  {} 個圖層", image.layer_count()),
                );
                ui.spacing_mut().button_padding = vec2(10., 7.);
                if ui
                    .button(if dark {
                        "預覽淺色底"
                    } else {
                        "預覽深色底"
                    })
                    .clicked()
                {
                    image.dark_paper = Some(!dark);
                }
                if ui.button("還原鏽磚標誌").clicked() {
                    self.rect = None;
                }
            });
            if self.rect.is_none() {
                self.image = None;
                self.error = None;
                raw.ctx().request_repaint();
            }
        } else {
            raw.horizontal(|ui| {
                if let Some(image) = &self.image {
                    let mode = match image.logo {
                        Some(BrandLogo::Mark | BrandLogo::Mono) => bricks_tokens::ThemeMode::Light,
                        Some(BrandLogo::MarkDark) => bricks_tokens::ThemeMode::Dark,
                        _ => t.mode,
                    };
                    egui::Frame::new()
                        .fill(crate::skin::Palette::brand(t.brand, mode).paper)
                        .corner_radius(t.cards.control_radius(10))
                        .show(ui, |ui| {
                            self.rect = Some(image.show(ui, vec2(96., 96.), "本地向量圖片").rect);
                        });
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
                        ui.label(if reduced {
                            "減少動效 · 靜止預覽"
                        } else {
                            "向量標誌 · 明暗主題同步"
                        });
                    });
                }
            });
        }
        if let Some(error) = &self.error {
            raw.colored_label(t.danger, format!("未載入 · {error}"));
        }
        panel.note("拖入一份 SVG 即可預覽 · 上限 256 KiB · 切換元件即釋放");
        let selected = self.selected_logo();
        let items = BrandLogo::ALL.map(|logo| {
            OptionTile::new(logo, logo.label(), selected == Some(logo)).group("標誌原稿")
        });
        if let Some(index) = panel.option_grid("bricks.vector.logos", &items, 4)
            && let Err(reason) = self.select_logo(&ctx, BrandLogo::ALL[index])
        {
            self.error = Some(reason.chars().take(96).collect());
        }
        // 開合 4.4 秒與掃光 6 秒，兩條軌道每 66 秒重新對齊。
        let cycle = match &self.image {
            Some(image) => image.longest_cycle(),
            None => Some(Duration::from_secs(66)),
        };
        if let Some(length) = cycle {
            // 局部靜止時不暗示動畫正在播放。只有明確操作才改變視窗共用的暫停狀態。
            let mut paused = svg::paused(&ctx);
            if reduced {
                if self.image.is_some() {
                    panel.note("減少動效 · 靜止預覽");
                }
                if panel.switch("暫停此視窗的向量動畫以定位", &mut paused) {
                    svg::set_paused(&ctx, paused);
                }
            } else {
                let mut playing = !paused;
                let label = if self.image.is_some() {
                    "播放向量動畫"
                } else {
                    "播放標誌動畫"
                };
                if panel.switch(label, &mut playing) {
                    paused = !playing;
                    svg::set_paused(&ctx, paused);
                }
            }
            if paused {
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
