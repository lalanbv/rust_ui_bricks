//! 原生鏽磚展廳。以 egui 和 eframe 建立系統視窗，無瀏覽器或網頁執行環境。
mod bento;
pub mod catalog_ui;
use bento::Gallery;
use egui::{Context, ViewportCommand};
use rust_ui_bricks::{eframe, egui};
use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
};

struct Window {
    gallery: Gallery,
    capture: Option<Snapshot>,
    probe: Option<MotionProbe>,
}
/// <summary>只在驗收時記錄標誌範圍，避免其餘區塊的變化造成誤判。</summary>
struct MotionProbe {
    began: std::time::Instant,
    result: Arc<OnceLock<Result<(), String>>>,
    frames: Vec<Vec<egui::Color32>>,
    pending: bool,
    imported: bool,
    crop: Option<egui::Rect>,
    paused_at: Option<(std::time::Instant, u128)>,
}
impl MotionProbe {
    /// <summary>以原生視窗截圖確認實際開合、暫停與重繪後的像素。沒有取得焦點時不得假報通過。</summary>
    fn update(&mut self, ctx: &Context, preview: Option<egui::Rect>) -> Result<bool, String> {
        if self.began.elapsed() > std::time::Duration::from_secs(12) {
            let focus = ctx.input(|i| i.viewport().focused);
            let position = rust_ui_bricks::svg::position(ctx);
            return Err(format!(
                "標誌未在前景完成播放，焦點 {focus:?}，時間 {position:?}，已讀取 {} 幀",
                self.frames.len()
            ));
        }
        if rust_ui_bricks::svg::reduced_motion() {
            return Err("系統減少動作已開啟，未執行自動播放驗收".into());
        }
        let ms = rust_ui_bricks::svg::position(ctx).as_millis();
        if let Some(image) = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        }) {
            let scale = ctx.pixels_per_point();
            // 使用提出截圖時的圖片位置，防止預覽區在暫停後因新增時間滑桿而移動。
            let rect = self.crop.take().ok_or("截圖沒有對應的向量範圍")?;
            let x = (rect.min.x * scale).round() as usize;
            let y = (rect.min.y * scale).round() as usize;
            let width = (rect.width() * scale).round() as usize;
            let height = (rect.height() * scale).round() as usize;
            if width == 0
                || height == 0
                || x.saturating_add(width) > image.width()
                || y.saturating_add(height) > image.height()
            {
                return Err("視窗截圖尺寸異常".into());
            }
            let crop = image
                .pixels
                .chunks_exact(image.width())
                .skip(y)
                .take(height)
                .flat_map(|row| row[x..x + width].iter().copied())
                .collect();
            self.frames.push(crop);
            self.pending = false;
            if self.frames.len() == 2 {
                let changed = self.frames[0]
                    .iter()
                    .zip(&self.frames[1])
                    .filter(|(a, b)| a != b)
                    .count();
                if changed < 12 {
                    return Err("標誌未改變".into());
                }
                if self.imported {
                    println!("匯入動畫 {ms} 毫秒，預覽區域 {changed} 個像素改變");
                } else {
                    println!("原生動畫 {ms} 毫秒，標誌區域 {changed} 個像素改變");
                }
                rust_ui_bricks::svg::set_paused(ctx, true);
                self.paused_at = Some((std::time::Instant::now(), ms));
            } else if self.frames.len() == 4 {
                if self.frames[2] != self.frames[3] {
                    return Err("標誌暫停後仍改變".into());
                }
                println!("暫停後圖示逐像素一致");
                return Ok(true);
            }
        }
        // 第一幀避開視窗初始化。暫停後等待滑桿布局完成，再間隔 300 ms 比較兩張原生截圖。
        let ready = if let Some((at, frozen)) = self.paused_at {
            if frozen != ms {
                return Err("暫停後時間軸仍前進".into());
            }
            at.elapsed().as_millis() >= if self.frames.len() == 2 { 300 } else { 600 }
        } else if self.frames.is_empty() {
            ms >= 250
        } else {
            ms >= 2340
        };
        if !self.pending && ready {
            self.crop = Some(if self.imported {
                preview.ok_or("匯入圖形未顯示")?
            } else {
                egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(58.))
            });
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            self.pending = true;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        Ok(false)
    }
}

struct Snapshot {
    path: PathBuf,
    single: bool,
    frame: u32,
    rendered: usize,
    pixels: Vec<u8>,
    result: Arc<OnceLock<Result<(), String>>>,
}
impl Snapshot {
    /// <summary>逐段讀回實際視窗像素，扣除固定導覽列及最後一屏的重疊範圍。畫面只由應用繪製。</summary>
    fn append(&mut self, image: &egui::ColorImage, offset: f32, ppp: f32) -> Result<bool, String> {
        let width = image.width();
        if self.single {
            if image.pixels.is_empty() || image.pixels.iter().all(|p| *p == image.pixels[0]) {
                return Err("沒有收到有效繪圖".into());
            }
            let rgba: Vec<_> = image
                .pixels
                .iter()
                .flat_map(|p| p.to_srgba_unmultiplied())
                .collect();
            rust_ui_bricks::write_png(&self.path, width, image.height(), &rgba)
                .map_err(|e| e.to_string())?;
            return Ok(true);
        }
        let height = (1910. * ppp).round() as usize;
        if width != (1180. * ppp).round() as usize {
            return Err(format!("視窗寬度不符合擷取設定 {width} {ppp}"));
        }
        let skip = self
            .rendered
            .checked_sub((offset * ppp).round() as usize)
            .ok_or("捲動位置不連續")?;
        if skip >= image.height() {
            return Err("捲動沒有前進".into());
        }
        let rows = (height - self.rendered).min(image.height() - skip);
        for pixel in &image.pixels[skip * width..(skip + rows) * width] {
            self.pixels.extend(pixel.to_srgba_unmultiplied());
        }
        self.rendered += rows;
        if self.rendered < height {
            return Ok(false);
        }
        // 每個邏輯點取其實際覆蓋的像素平均值，讓高密度螢幕的驗收圖仍維持參考尺寸。
        let (width, height) = if width == 2360 {
            for y in 0..1910 {
                for x in 0..1180 {
                    let from = 4 * (2 * y * width + 2 * x);
                    let to = 4 * (y * 1180 + x);
                    for channel in 0..4 {
                        let at = from + channel;
                        self.pixels[to + channel] = ((u16::from(self.pixels[at])
                            + u16::from(self.pixels[at + 4])
                            + u16::from(self.pixels[at + 4 * width])
                            + u16::from(self.pixels[at + 4 * width + 4])
                            + 2)
                            / 4) as u8;
                    }
                }
            }
            self.pixels.truncate(4 * 1180 * 1910);
            (1180, 1910)
        } else {
            (width, height)
        };
        rust_ui_bricks::write_png(&self.path, width, height, &self.pixels)
            .map_err(|e| e.to_string())?;
        println!("原生展廳擷取通過 {width} × {height}");
        Ok(true)
    }
}
impl eframe::App for Window {
    /// <summary>在框架計算滑鼠停留狀態之前排除真實輸入。</summary>
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        if self.capture.is_some() || self.probe.is_some() {
            rust_ui_bricks::prepare_capture_input(input);
        }
    }

    /// <summary>一般模式接受實際輸入，擷取模式只回放預設資料，拒絕意外的外部輸入。</summary>
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let Some(s) = &mut self.capture else {
            self.gallery.draw(ctx, None);
            if let Some(probe) = self.probe.as_mut() {
                match probe.update(
                    ctx,
                    self.gallery.catalog.as_ref().and_then(|c| c.vector.rect),
                ) {
                    Ok(false) => {}
                    other => {
                        let _ = probe.result.set(other.map(|_| ()));
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            }
            return;
        };
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        let ppp = ctx.pixels_per_point();
        let offset = self
            .gallery
            .draw(ctx, Some((s.rendered as f32 / ppp - 72.).max(0.)));
        s.frame += 1;
        if let Some(image) = shot {
            match s.append(&image, offset, ppp) {
                Ok(false) => {
                    s.frame = 0;
                }
                other => {
                    let _ = s.result.set(other.map(|_| ()));
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        } else if s.frame == 5 {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        } else if s.frame > 45 {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}
/// <summary>主視窗採用 1180 點寬的參考尺寸。擷取指令只建立新檔案。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let result = Arc::new(OnceLock::new());
    let checking = (args.len() == 1 && args[0] == "--check-animation")
        || (args.len() == 2 && args[0] == "--check-svg");
    let vector = match args.as_slice() {
        [flag, path, ..]
            if flag == "--svg"
                || flag == "--check-svg"
                || flag == "--capture-svg"
                || flag == "--capture-svg-narrow" =>
        {
            Some(rust_ui_bricks::svg::Document::open_preview(path)?)
        }
        _ => None,
    };
    let imported = vector.is_some();
    let (page, target, single, width) =
        match args.as_slice() {
            [] => ("catalog", None, false, 1180.),
            [flag,_] if flag == "--svg" || flag == "--check-svg" =>("vector",None,false,1180.),
            [flag,_,path] if flag == "--capture-svg" || flag == "--capture-svg-narrow" =>
                ("vector", Some(path), true, if flag == "--capture-svg" {1180.} else {450.}),
            [_] if checking => ("home", None, false, 1180.),
            [flag, page] if flag == "--page" || flag == "--open" => (
                page.to_str().ok_or("請指定頁面或元件鍵")?,
                None,
                false,
                1180.,
            ),
            [flag, path] if flag == "--capture" => ("home", Some(path), false, 1180.),
            [flag, path] if flag == "--capture-board" => ("board", Some(path), true, 1180.),
            [flag, page, path] if flag == "--capture-page" || flag == "--capture-narrow" => (
                page.to_str().ok_or("請指定頁面")?,
                Some(path),
                true,
                if flag == "--capture-narrow" {
                    450.
                } else {
                    1180.
                },
            ),
            _ => return Err(
                "可用 --svg 檔案、--page 頁面、--open 元件鍵、--capture 新圖.png、--capture-page 頁面 新圖.png、--capture-svg 或 --capture-svg-narrow 檔案 新圖.png"
                    .into(),
            ),
        };
    if let Some(path) = target
        && (std::path::Path::new(path)
            .extension()
            .is_none_or(|e| e != "png")
            || std::path::Path::new(path).exists())
    {
        return Err("請指定尚未存在的 PNG 檔案".into());
    }
    let page = page.to_owned();
    let capture = target.map(|path| Snapshot {
        path: path.into(),
        single,
        frame: 0,
        rendered: 0,
        pixels: Vec::new(),
        result: result.clone(),
    });
    let saving = capture.is_some();
    // 擷取時以獨立目錄走完整設定與版面讀取，避免讀取或覆寫使用者的卡片排列。
    let preview = (saving || checking)
        .then(rust_ui_bricks::desktop::PreviewDirectory::new)
        .transpose()?;
    let directory = preview.as_ref().map(|p| p.path().to_path_buf());
    let options = eframe::NativeOptions {
        viewport: rust_ui_bricks::branded_viewport()
            .with_inner_size([width, if saving && !imported { 760. } else { 920. }])
            .with_min_inner_size([450., 460.]),
        ..Default::default()
    };
    let receipt = result.clone();
    eframe::run_native(
        bento::content::WINDOW_TITLE,
        options,
        Box::new(move |cc| {
            if saving {
                rust_ui_bricks::svg::set_paused(&cc.egui_ctx, true);
            }
            // 從終端啟動的驗收視窗可能未被系統啟用。只在啟動時請求一次焦點，仍以視窗實際狀態決定播放。
            if checking {
                cc.egui_ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            let mut gallery = Gallery::new(&cc.egui_ctx)?;
            if let Some(path) = directory {
                gallery.restore(rust_ui_bricks::SettingsCenter::at(path));
            } else {
                gallery.restore(bento::content::settings());
            }
            gallery.start_at(&page)?;
            if let Some(doc) = vector {
                if checking && !doc.is_animated() {
                    return Err("此檔案沒有可播放的動畫".into());
                }
                gallery
                    .catalog
                    .as_mut()
                    .ok_or("缺少圖片元件")?
                    .vector
                    .import_vector(&cc.egui_ctx, doc)?;
            }
            let probe = checking.then(|| MotionProbe {
                began: std::time::Instant::now(),
                result: receipt,
                frames: vec![],
                pending: false,
                imported,
                crop: None,
                paused_at: None,
            });
            Ok(Box::new(Window {
                gallery,
                capture,
                probe,
            }))
        }),
    )?;
    if saving || checking {
        result.get().ok_or("未能擷取展廳")?.clone()?;
    }
    Ok(())
}
