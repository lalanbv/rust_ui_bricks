//! 執行後才決定來源。切換同一個檔案的內容時可重新讀取，無須重新編譯。
use rust_ui_bricks::prelude::*;

/// <summary>先讀取與檢查檔案，建立視窗後只上傳一次。圖片的所有權隨視窗一起結束。</summary>
fn main() -> AppResult {
    let path = std::env::args_os()
        .nth(1)
        .unwrap_or_else(|| "examples/orbit.svg".into());
    let mut doc = Some(svg::Document::open(&path, 256));
    let mut image: Option<svg::Image> = None;
    let mut error = None;
    run("Rust UI Bricks（鏽磚）", move |page| {
        page.heading("本地向量圖片");
        let ui = page.native();
        if ui.button("重新載入").clicked() {
            doc = Some(svg::Document::open(&path, 256));
        }
        if let Some(candidate) = doc.take() {
            error = candidate
                .and_then(|next| {
                    if let Some(current) = &mut image {
                        current.replace(ui.ctx(), next)?;
                    } else {
                        image = Some(next.upload(ui.ctx())?);
                    }
                    Ok(())
                })
                .err();
        }
        if let Some(message) = &error {
            ui.label(message);
        }
        if let Some(current) = &image {
            current.show(ui, rust_ui_bricks::egui::Vec2::splat(128.), "本機預覽");
        }
    })
}
