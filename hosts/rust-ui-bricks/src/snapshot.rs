//! 供組件樣式回歸使用的可選操作，呼叫端須明示欲建立的路徑。
use crate::{Theme, View, show, skin};
use std::{
    error::Error,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

struct Capture<F> {
    draw: F,
    path: PathBuf,
    theme: Theme,
    frames: u32,
    done: Arc<OnceLock<Result<(), String>>>,
}
/// <summary>將視窗的原始像素寫成新檔案，已存在的路徑一律拒絕。</summary>
fn encode(path: &Path, image: &egui::ColorImage) -> Result<(), Box<dyn Error>> {
    if image.pixels.is_empty() || image.pixels.iter().all(|p| *p == image.pixels[0]) {
        return Err("視窗尚未就緒".into());
    }
    let bytes: Vec<_> = image
        .pixels
        .iter()
        .flat_map(|p| p.to_srgba_unmultiplied())
        .collect();
    write_png(path, image.width(), image.height(), &bytes)
}

/// <summary>以逐列排列的非預乘 RGBA 像素建立新 PNG。先驗證完整尺寸與資料長度，拒絕覆寫。</summary>
pub fn write_png(
    path: impl AsRef<Path>,
    width: usize,
    height: usize,
    bytes: &[u8],
) -> Result<(), Box<dyn Error>> {
    if bytes.is_empty()
        || width
            .checked_mul(height)
            .and_then(|size| size.checked_mul(4))
            != Some(bytes.len())
    {
        return Err("圖片尺寸與像素資料長度不符".into());
    }
    let width = u32::try_from(width)?;
    let height = u32::try_from(height)?;
    let mut encoder = png::Encoder::new(std::fs::File::create_new(path)?, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(bytes)?;
    writer.finish()?;
    Ok(())
}
/// <summary>限擷取模式使用。在 raw_input_hook 中呼叫，保留視窗尺寸、縮放比例及畫面回傳事件。</summary>
pub fn prepare_capture_input(input: &mut egui::RawInput) {
    // egui 在 update 之前就會用上一幀的元件範圍做命中測試，進入 update 才清理指標已經太遲。
    input
        .events
        .retain(|event| matches!(event, egui::Event::Screenshot { .. }));
    input.hovered_files.clear();
    input.dropped_files.clear();
    input.modifiers = egui::Modifiers::default();
}

impl<F: FnMut(&mut View<'_>)> eframe::App for Capture<F> {
    /// <summary>在框架計算滑鼠停留狀態之前排除真實輸入。</summary>
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        prepare_capture_input(input);
    }

    /// <summary>只擷取自身繪製結果。移除拖入的檔案和按鍵，避免引入外部資料。</summary>
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        show(ctx, &mut self.theme, &mut self.draw);
        self.frames += 1;
        if let Some(img) = image {
            let _ = self
                .done
                .set(encode(&self.path, &img).map_err(|e| e.to_string()));
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.frames == 5 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        } else if self.frames > 50 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}
/// <summary>在指定尺寸重播同一份頁面並建立單頁圖，需圖形桌面。只用於展示和視覺回歸。</summary>
pub fn snapshot(
    path: impl AsRef<Path>,
    size: [u16; 2],
    draw: impl FnMut(&mut View<'_>) + 'static,
) -> Result<(), Box<dyn Error>> {
    let path = path.as_ref().to_path_buf();
    if path.exists()
        || path.extension().is_none_or(|e| e != "png")
        || size.iter().any(|v| !(240..=2560).contains(v))
    {
        return Err("請指定未使用的 png 路徑與合理的視窗尺寸".into());
    }
    let done = Arc::new(OnceLock::new());
    let result = done.clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(size.map(f32::from)),
        ..Default::default()
    };
    eframe::run_native(
        "鏽磚 · 元件預覽",
        options,
        Box::new(move |cc| {
            skin::fonts(&cc.egui_ctx);
            Ok(Box::new(Capture {
                path,
                draw,
                theme: Theme::Frost,
                frames: 0,
                done,
            }))
        }),
    )?;
    result.get().ok_or("未收到視窗畫面")?.clone()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::prepare_capture_input;
    use egui::{Event, RawInput};

    /// <summary>日曆上方的真實指標、鍵盤和拖檔都不可改寫預覽，畫面回傳仍須抵達擷取器。</summary>
    #[test]
    fn capture_keeps_only_pixels_and_viewport_data() {
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180., 760.));
        let mut input = RawInput {
            screen_rect: Some(bounds),
            modifiers: egui::Modifiers::SHIFT,
            hovered_files: vec![Default::default()],
            dropped_files: vec![Default::default()],
            events: vec![
                Event::PointerMoved(egui::pos2(766., 375.)),
                Event::Text("7".into()),
                Event::Screenshot {
                    viewport_id: egui::ViewportId::ROOT,
                    user_data: Default::default(),
                    image: egui::ColorImage::filled([1, 1], egui::Color32::WHITE).into(),
                },
            ],
            ..Default::default()
        };
        prepare_capture_input(&mut input);
        assert_eq!(input.screen_rect, Some(bounds));
        assert_eq!(input.modifiers, egui::Modifiers::default());
        assert!(input.hovered_files.is_empty() && input.dropped_files.is_empty());
        assert!(matches!(&input.events[..], [Event::Screenshot { .. }]));
    }
}
