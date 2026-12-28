//! 從原生視窗讀回已繪製的像素。只供指定目錄的驗收流程使用，與共用畫布分開記錄。
use rust_ui_bricks::{
    acceptance::{HEIGHT, Suite, WIDTH, fingerprint},
    egui::{self, ColorImage, Event},
};
use std::{ffi::OsString, fs::File, path::PathBuf, time::Instant};

struct Request {
    ticket: egui::UserData,
    viewport: egui::ViewportId,
    started: Instant,
    source: Vec<u8>,
}

/// <summary>相同案例重開也會取得新票，比對的是請求本身，不能只比對內容。</summary>
fn receipt(
    events: &[Event],
    pending: Option<&Request>,
) -> Result<Option<std::sync::Arc<ColorImage>>, &'static str> {
    let mut result = None;
    for event in events {
        if let Event::Screenshot {
            viewport_id,
            user_data,
            image,
        } = event
        {
            let request = pending.ok_or("沒有擷取請求卻收到影像")?;
            if result.is_some() || request.viewport != *viewport_id || request.ticket != *user_data
            {
                return Err("視口、擷取票或回覆次數不符");
            }
            result = Some(image.clone());
        }
    }
    Ok(result)
}

pub(super) struct Display {
    directory: PathBuf,
    pending: Option<Request>,
}

impl Display {
    /// <summary>每個視窗最多持有一份尚待核對的來源。</summary>
    pub(super) fn new(directory: OsString) -> Self {
        Self {
            directory: directory.into(),
            pending: None,
        }
    }

    /// <summary>使用原生截圖回覆會原樣帶回的票，杜絕上一張畫面誤配當前案例。</summary>
    pub(super) fn request(
        &mut self,
        ctx: &egui::Context,
        suite: &Suite,
        source: Vec<u8>,
    ) -> Result<(), String> {
        if self.pending.is_some() || !self.directory.is_dir() {
            return Err("重複擷取或輸出目錄不存在".into());
        }
        let ticket = egui::UserData::new(suite.pending_frame().ok_or("缺少待繪製案例")?);
        self.pending = Some(Request {
            ticket: ticket.clone(),
            viewport: ctx.viewport_id(),
            started: Instant::now(),
            source,
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(ticket));
        Ok(())
    }

    /// <summary>只接受同視口同一張票的一次完整回覆，先比對再留存實際像素。</summary>
    pub(super) fn ready(&mut self, ctx: &egui::Context, suite: &Suite) -> Result<bool, String> {
        let shot = ctx.input(|i| receipt(&i.raw.events, self.pending.as_ref()))?;
        let Some(request) = self.pending.as_ref() else {
            return Ok(true);
        };
        let (id, phase, hash) = suite.pending_frame().ok_or("配對提前前進")?;
        if request
            .ticket
            .data
            .as_ref()
            .and_then(|ticket| ticket.downcast_ref::<(&str, &str, u64)>())
            != Some(&(id, phase, hash))
            || request.viewport != ctx.viewport_id()
        {
            return Err("截圖回覆與目前畫布不符".into());
        }
        if request.started.elapsed().as_secs() >= 5 {
            return Err(format!("{id} {phase} 視窗讀回逾時"));
        }
        let Some(image) = shot else {
            return Ok(false);
        };
        let [w, h] = image.size;
        let scale = ctx.pixels_per_point();
        let error = compare(&request.source, &image, scale)
            .map_err(|e| format!("{id} {phase} {w}x{h} {e}"))?;
        let pixels: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
        let file = File::create_new(self.directory.join(format!("{id}-{phase}.png")))
            .map_err(|e| e.to_string())?;
        let mut encoder = png::Encoder::new(file, w as u32, h as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(&pixels)
            .map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        println!(
            "DISPLAY\t{id}\t{phase}\t{w}\t{h}\t{hash:016x}\t{:016x}\t{error}",
            fingerprint(&pixels)
        );
        self.pending = None;
        Ok(true)
    }
}

/// <summary>從像素中心反推兩側紋素及其線性權重，邊界依預設紋理取樣規則固定到最近紋素。</summary>
fn axis(index: usize, length: usize, scale: usize) -> (usize, usize, u32) {
    let pos = (index * 2 + 1).saturating_sub(scale);
    let left = pos / (2 * scale);
    (left, (left + 1).min(length - 1), (pos % (2 * scale)) as u32)
}

/// <summary>核對整個內容區及四邊。允許線性取樣、抖動與八位元量化的微小色差，不容許裁切或透明缺口。</summary>
fn compare(source: &[u8], image: &ColorImage, scale: f32) -> Result<u8, String> {
    if !matches!(scale, 1.0 | 2.0) || source.len() != WIDTH * HEIGHT * 4 {
        return Err(format!("不支援的繪製倍率 {scale} 或來源尺寸錯誤"));
    }
    let scale = scale as usize;
    if image.size != [WIDTH * scale, HEIGHT * scale]
        || image.pixels.len() != WIDTH * HEIGHT * scale * scale
    {
        return Err("視窗尺寸與畫布不一致".into());
    }
    let mut max = 0;
    let n = (2 * scale) as u32;
    for (y, row) in image.pixels.chunks_exact(image.width()).enumerate() {
        let (top, bottom, v) = axis(y, HEIGHT, scale);
        for (x, pixel) in row.iter().enumerate() {
            let (left, right, u) = axis(x, WIDTH, scale);
            for (channel, actual) in pixel.to_array().into_iter().enumerate() {
                let sample = |xx, yy| u32::from(source[4 * (yy * WIDTH + xx) + channel]);
                let line = |yy| (n - u) * sample(left, yy) + u * sample(right, yy);
                let value = ((n - v) * line(top) + v * line(bottom) + n * n / 2) / (n * n);
                let diff = actual.abs_diff(value as u8);
                if diff > 2 || (channel == 3 && (actual != 255 || value != 255)) {
                    return Err(format!(
                        "({x},{y}) 通道 {channel} 預期 {value} 實得 {actual}"
                    ));
                }
                max = max.max(diff);
            }
        }
    }
    Ok(max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, UserData, ViewportId};

    /// <summary>同值舊票、不同視口、重複回覆和未請求的截圖都不得觸發下一次輸入。</summary>
    #[test]
    fn receipt_requires_one_current_ticket() {
        let viewport = ViewportId::ROOT;
        let ticket = UserData::new(42u64);
        let request = Request {
            ticket: ticket.clone(),
            viewport,
            started: Instant::now(),
            source: vec![],
        };
        let make = |viewport_id, user_data| Event::Screenshot {
            viewport_id,
            user_data,
            image: std::sync::Arc::new(ColorImage::filled([1, 1], Color32::WHITE)),
        };
        let one = make(viewport, ticket.clone());
        assert!(receipt(&[], Some(&request)).unwrap().is_none());
        assert!(
            receipt(std::slice::from_ref(&one), Some(&request))
                .unwrap()
                .is_some()
        );
        assert!(receipt(std::slice::from_ref(&one), None).is_err());
        assert!(receipt(&[one.clone(), one], Some(&request)).is_err());
        assert!(receipt(&[make(viewport, UserData::new(42u64))], Some(&request)).is_err());
        assert!(receipt(&[make(ViewportId::from_hash_of(2), ticket)], Some(&request)).is_err());
    }

    /// <summary>以兩欄明暗交界驗證像素中心、邊界夾取與兩倍線性取樣，再破壞角落單一像素。</summary>
    #[test]
    fn readback_rejects_bad_sampling_or_clipping() {
        let mut src = vec![255; WIDTH * HEIGHT * 4];
        for line in src.chunks_exact_mut(4 * WIDTH) {
            line[..3].fill(0);
        }
        let original = ColorImage::from_rgba_unmultiplied([WIDTH, HEIGHT], &src);
        assert_eq!(compare(&src, &original, 1.), Ok(0));
        assert!(compare(&src, &original, 2.).is_err());
        assert!(compare(&src, &original, 1.5).is_err());
        let mut image = ColorImage::filled([WIDTH * 2, HEIGHT * 2], Color32::WHITE);
        for row in image.pixels.chunks_exact_mut(2 * WIDTH) {
            row[0] = Color32::BLACK;
            row[1] = Color32::from_gray(64);
            row[2] = Color32::from_gray(191);
        }
        assert_eq!(compare(&src, &image, 2.), Ok(0));
        image.pixels[1] = Color32::from_gray(61);
        assert!(compare(&src, &image, 2.).is_err());
        image.pixels[1] = Color32::from_gray(64);
        *image.pixels.last_mut().unwrap() = Color32::from_white_alpha(254);
        assert!(compare(&src, &image, 2.).is_err());
    }
}
