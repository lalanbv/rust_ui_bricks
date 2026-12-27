//! 僅擷取本範例自身的渲染緩衝區。固定資料來自隔離目錄，禁止覆寫已有檔案。
use bricks_components::apps::RecordViewMode;
use bricks_workbench::{Action, PaletteInput, Screen, Workbench};
pub use rust_ui_bricks::desktop as common;
use std::{
    error::Error,
    fs::File,
    path::PathBuf,
    sync::{Arc, OnceLock},
};

struct Capture {
    inner: common::App,
    frames: u32,
    path: PathBuf,
    status: Arc<OnceLock<Result<(), String>>>,
}

/// <summary>擷取的是視窗自身的顏色資料，不依賴視窗位置，也不會讀取桌面或其他程序。</summary>
fn save(image: &egui::ColorImage, path: &std::path::Path) -> Result<(), Box<dyn Error>> {
    if image.width() < 1 || image.height() < 1 || image.pixels.iter().all(|p| *p == image.pixels[0])
    {
        return Err("畫面沒有完成繪製".into());
    }
    let mut encoder = png::Encoder::new(
        File::create_new(path)?,
        image.width().try_into()?,
        image.height().try_into()?,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    let rgba: Vec<_> = image
        .pixels
        .iter()
        .flat_map(|p| p.to_srgba_unmultiplied())
        .collect();
    writer.write_image_data(&rgba)?;
    writer.finish()?;
    Ok(())
}

impl eframe::App for Capture {
    /// <summary>固定視窗只供觀察，不讓本機按鍵或指標資料進入擷取內容。等字型和捲動區穩定後才要求讀回。</summary>
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let image = ctx.input_mut(|i| {
            let image = i.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            });
            i.pointer = Default::default();
            i.raw.events.clear();
            i.events.clear();
            image
        });
        self.inner.draw(ctx);
        self.frames += 1;
        if let Some(image) = image {
            let result = save(&image, &self.path).map_err(|e| e.to_string());
            println!(
                "視窗寬度 {} 邏輯點，每點 {} 像素，畫面 {} × {}",
                ctx.content_rect().width(),
                ctx.pixels_per_point(),
                image.width(),
                image.height()
            );
            let _ = self.status.set(result);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.frames >= 60 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.frames == 6 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        ctx.request_repaint();
    }
}

/// <summary>以指定視窗尺寸重播一種版面。建立獨立的示例資料，結束就清除，不使用工作台的預設保存位置。</summary>
fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let case = args
        .next()
        .ok_or("請指定 settings、records、cards、palette 或 confirm")?;
    let width: u16 = args.next().ok_or("請指定視窗寬度")?.parse()?;
    let height: u16 = args.next().ok_or("請指定視窗高度")?.parse()?;
    let path = PathBuf::from(args.next().ok_or("請指定新圖檔路徑")?);
    if args.next().is_some()
        || path.extension().is_none_or(|e| e != "png")
        || path.exists()
        || !(340..=1920).contains(&width)
        || !(400..=1440).contains(&height)
    {
        return Err("視窗需要寬 340 到 1920 點、高 400 到 1440 點和未使用的 png 路徑".into());
    }
    let temp = tempfile::tempdir()?;
    let screen = if case == "settings" || case == "settings-dark" {
        Screen::Settings
    } else {
        Screen::Records
    };
    let mut model = Workbench::at(screen, temp.path().into())?;
    if screen == Screen::Records {
        model.load_record_style()?;
    }
    match case.as_str() {
        "settings" => {}
        "settings-dark" => model.dispatch(Action::Mode),
        "records" => model.dispatch(Action::SelectPage),
        "cards" => {
            model.dispatch(Action::Mode);
            model.dispatch(Action::Layout(RecordViewMode::CardGrid));
            model.dispatch(Action::SelectPage);
        }
        "palette" => {
            model.palette_input(PaletteInput::Open);
        }
        "confirm" => {
            model.dispatch(Action::SelectPage);
            model.dispatch(Action::Export);
        }
        _ => return Err("未知版面".into()),
    }
    let status = Arc::new(OnceLock::new());
    let task = Capture {
        inner: common::App::new(model, false)?,
        frames: 0,
        path,
        status: status.clone(),
    };
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([width as f32, height as f32])
            .with_active(false),
        ..Default::default()
    };
    eframe::run_native(
        "鏽磚版面檢查",
        opts,
        Box::new(move |cc| {
            common::fonts(&cc.egui_ctx);
            Ok(Box::new(task))
        }),
    )?;
    status.get().ok_or("視窗沒有提供繪製結果")?.clone()?;
    Ok(())
}
