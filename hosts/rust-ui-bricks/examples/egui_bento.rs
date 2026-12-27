//! 原生澄序展廳。以 egui 和 eframe 建立系統視窗，無瀏覽器或網頁執行環境。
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
}
struct Snapshot {
    path: PathBuf,
    frame: u32,
    rendered: usize,
    pixels: Vec<u8>,
    result: Arc<OnceLock<Result<(), String>>>,
}
impl Snapshot {
    /// <summary>逐段讀回實際視窗像素，扣除固定導覽列及最後一屏的重疊範圍。畫面只由應用繪製。</summary>
    fn append(&mut self, image: &egui::ColorImage, offset: f32, ppp: f32) -> Result<bool, String> {
        let width = image.width();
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
        if self.capture.is_some() {
            rust_ui_bricks::prepare_capture_input(input);
        }
    }

    /// <summary>一般模式接受實際輸入，擷取模式只回放預設資料，拒絕意外的外部輸入。</summary>
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let Some(s) = &mut self.capture else {
            self.gallery.draw(ctx, None);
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
    if let [arg, path] = args.as_slice()
        && arg == "--capture-board"
    {
        let mut app = Gallery::new(&Context::default())?;
        // 擷取時以獨立目錄走完整設定與版面讀取，避免讀取或覆寫使用者的卡片排列。
        let preview = rust_ui_bricks::desktop::PreviewDirectory::new()?;
        app.restore(rust_ui_bricks::SettingsCenter::at(preview.path()));
        return rust_ui_bricks::snapshot(path, [1120, 880], move |ui| app.workbench(ui));
    }
    let result = Arc::new(OnceLock::new());
    let capture = match args.as_slice() {
        [] => None,
        [arg, path]
            if arg == "--capture"
                && std::path::Path::new(path)
                    .extension()
                    .is_some_and(|e| e == "png") =>
        {
            Some(Snapshot {
                path: path.into(),
                frame: 0,
                rendered: 0,
                pixels: Vec::new(),
                result: result.clone(),
            })
        }
        _ => return Err("可用 --capture 或 --capture-board 加新檔名.png 擷取介面".into()),
    };
    let saving = capture.is_some();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180., if saving { 760. } else { 920. }])
            .with_min_inner_size([450., 460.]),
        ..Default::default()
    };
    eframe::run_native(
        bento::content::WINDOW_TITLE,
        options,
        Box::new(move |cc| {
            let mut gallery = Gallery::new(&cc.egui_ctx)?;
            if !saving {
                gallery.restore(bento::content::settings());
            }
            Ok(Box::new(Window { gallery, capture }))
        }),
    )?;
    if saving {
        result.get().ok_or("未能擷取展廳")?.clone()?;
    }
    Ok(())
}
