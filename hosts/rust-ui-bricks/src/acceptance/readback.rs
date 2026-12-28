//! 五種宿主的畫面驗收。應用及起始工程不編入本模組。
use super::{HEIGHT, Suite, WIDTH, fingerprint};
use std::{fs::File, path::PathBuf, time::Instant};

/// <summary>保留一次繪製的來源快照。此資料只供比較，寫入的影像一律取自宿主回覆。</summary>
pub(super) struct Request {
    key: (&'static str, &'static str, u64),
    started: Instant,
    source: Vec<u8>,
}

/// <summary>只有明確指定對應宿主時才啟用。沿用 egui 的環境變數及排除既有檔案的規則。</summary>
pub(super) fn output(host: &str) -> Result<Option<PathBuf>, String> {
    let variable = match host {
        "Egui" => "BRICKS_EGUI_READBACK",
        "Iced" => "BRICKS_ICED_READBACK",
        "Gpui" => "BRICKS_GPUI_READBACK",
        "Gtk4" => "BRICKS_GTK4_READBACK",
        "Tauri" => "BRICKS_TAURI_READBACK",
        _ => return Ok(None),
    };
    let output = std::env::var_os(variable).map(PathBuf::from);
    if output
        .as_ref()
        .is_some_and(|path| !path.is_dir() || path.is_symlink())
    {
        return Err("讀回目錄必須存在且不可為連結".into());
    }
    Ok(output)
}

impl Suite {
    /// <summary>一般配對不複製或讀回畫面，只記錄交給宿主的共用畫布。</summary>
    pub fn capturing(&self) -> bool {
        self.directory.is_some()
    }
    /// <summary>在交給宿主前保存情境與畫布。只有畫面核對及寫入都成功後才釋放待驗狀態。</summary>
    pub(super) fn retain_source(&mut self, phase: &'static str, hash: u64, bytes: &[u8]) {
        if self.capturing() {
            self.readback = Some(Request {
                key: (self.scene.id, phase, hash),
                started: Instant::now(),
                source: bytes.to_vec(),
            });
        }
    }
    /// <summary>接受宿主實際繪製的 RGBA 像素。尺寸、時點、順序或任何通道不符均中止劇本。</summary>
    pub fn confirm_frame(
        &mut self,
        size: [usize; 2],
        scale: f32,
        pixels: &[u8],
    ) -> Result<(), String> {
        let directory = self.directory.as_ref().ok_or("未啟用畫面驗收")?;
        let request = self.readback.as_ref().ok_or("沒有待驗畫面")?;
        let (id, phase, hash) = self.pending_frame().ok_or("配對提前前進")?;
        if (id, phase, hash) != request.key || request.started.elapsed().as_secs() >= 5 {
            return Err(format!("{id} {phase} 畫面回覆逾期或順序錯誤"));
        }
        let [w, h] = size;
        let error = compare(&request.source, size, pixels, scale)
            .map_err(|e| format!("{id} {phase} {w}x{h} {e}"))?;
        let file = File::create_new(directory.join(format!("{id}-{phase}.png")))
            .map_err(|e| e.to_string())?;
        let mut encoder = png::Encoder::new(file, w as u32, h as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(pixels).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        println!(
            "DISPLAY\t{id}\t{phase}\t{w}\t{h}\t{hash:016x}\t{:016x}\t{error}",
            fingerprint(pixels)
        );
        self.readback = None;
        Ok(())
    }
}

/// <summary>從像素中心反推兩側紋素及其線性權重，邊界依預設紋理取樣規則固定到最近紋素。</summary>
fn axis(index: usize, length: usize, scale: usize) -> (usize, usize, u32) {
    let pos = (index * 2 + 1).saturating_sub(scale);
    let left = pos / (2 * scale);
    (left, (left + 1).min(length - 1), (pos % (2 * scale)) as u32)
}

/// <summary>核對整個內容區及四邊。允許線性取樣、抖動與八位元量化的微小色差，不容許裁切或透明缺口。</summary>
pub fn compare(source: &[u8], size: [usize; 2], pixels: &[u8], scale: f32) -> Result<u8, String> {
    if !matches!(scale, 1.0 | 2.0) || source.len() != WIDTH * HEIGHT * 4 {
        return Err(format!("不支援的繪製倍率 {scale} 或來源尺寸錯誤"));
    }
    let scale = scale as usize;
    if size != [WIDTH * scale, HEIGHT * scale] || pixels.len() != WIDTH * HEIGHT * scale * scale * 4
    {
        return Err("視窗尺寸與畫布不一致".into());
    }
    let mut max = 0;
    let n = (2 * scale) as u32;
    for (y, row) in pixels.chunks_exact(size[0] * 4).enumerate() {
        let (top, bottom, v) = axis(y, HEIGHT, scale);
        for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
            let (left, right, u) = axis(x, WIDTH, scale);
            for (channel, actual) in pixel.iter().copied().enumerate() {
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
    use crate::acceptance::Step;

    /// <summary>用首張實際情境檢查狀態交接。少回、遲到、錯圖及二次回覆都不會推進情境或覆寫原圖。</summary>
    #[test]
    fn one_capture_before_advancing() -> Result<(), String> {
        let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
        let mut suite = Suite::new("驗收")?;
        suite.directory = Some(folder.path().to_owned());
        let Step::Draw(mut rgba) = suite.advance(None)? else {
            return Err("沒有起始畫面".into());
        };
        let size = [WIDTH, HEIGHT];
        let frame = suite.pending_frame().ok_or("未識別起始畫面")?;
        assert!(suite.advance(None).is_err());
        let ticket = suite.readback.as_mut().ok_or("遺失讀回請求")?;
        ticket.started -= std::time::Duration::from_secs(6);
        assert!(suite.confirm_frame(size, 1., &rgba).is_err());
        suite.readback.as_mut().ok_or("遺失讀回請求")?.started = Instant::now();
        rgba[0] ^= 0xff;
        assert!(suite.confirm_frame(size, 1., &rgba).is_err());
        assert!(suite.advance(None).is_err());
        assert_eq!(suite.pending_frame(), Some(frame));
        let path = folder.path().join(format!("{}-{}.png", frame.0, frame.1));
        assert!(!path.exists());
        rgba[0] ^= 0xff;
        suite.confirm_frame(size, 1., &rgba)?;
        assert!(path.is_file());
        assert!(suite.confirm_frame(size, 1., &rgba).is_err());
        assert!(matches!(suite.advance(None)?, Step::Send(_)));
        assert!(suite.pending_frame().is_none());
        Ok(())
    }

    /// <summary>普通配對不保留額外圖像，未開啟驗收時不得寫檔，核對輸出時拒絕先前已存在的檔案。</summary>
    #[test]
    fn disabled_or_existing_file_never_writes() -> Result<(), String> {
        let mut suite = Suite::new("驗收")?;
        assert!(!suite.capturing());
        let Step::Draw(rgba) = suite.advance(None)? else {
            return Err("沒有起始畫面".into());
        };
        assert!(suite.readback.is_none());
        assert!(suite.confirm_frame([WIDTH, HEIGHT], 1., &rgba).is_err());
        let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
        let mut other = Suite::new("驗收")?;
        other.directory = Some(folder.path().to_owned());
        let Step::Draw(pixels) = other.advance(None)? else {
            return Err("沒有第二份畫面".into());
        };
        let (key, phase, _) = other.pending_frame().ok_or("缺少識別")?;
        let path = folder.path().join(format!("{key}-{phase}.png"));
        std::fs::write(&path, b"prior").map_err(|e| e.to_string())?;
        assert!(other.confirm_frame([WIDTH, HEIGHT], 1., &pixels).is_err());
        assert_eq!(std::fs::read(path).map_err(|e| e.to_string())?, b"prior");
        assert!(other.advance(None).is_err());
        Ok(())
    }
}
