//! 執行後才決定來源。切換同一個檔案的內容時可重新讀取，無須重新編譯。
use rust_ui_bricks::prelude::*;

/// <summary>先讀取與檢查檔案，建立視窗後只上傳一次。圖片的所有權隨視窗一起結束。</summary>
pub(crate) fn content(path: std::ffi::OsString) -> impl FnMut(&mut View<'_>) + 'static {
    let mut doc = Some(svg::Document::open(&path, 256));
    let mut image: Option<svg::Image> = None;
    let mut error = None;
    let filename = std::path::Path::new(&path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    move |page: &mut View<'_>| {
        page.centered_column(504., |page| {
            page.intro(
                "本機預覽",
                "本地向量圖片",
                "修改來源檔案後，可重新載入並檢查畫面。",
            );
            page.card("file", |card| {
                card.title(&filename);
                if card.toolbar_button("重新載入", 108., false, true).clicked() {
                    doc = Some(svg::Document::open(&path, 256));
                }
                let ui = card.native();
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
                    card.label(&message.to_string());
                }
                if let Some(current) = &image {
                    card.native().vertical_centered(|ui| {
                        current.show(
                            ui,
                            rust_ui_bricks::egui::Vec2::splat(192_f32.min(ui.available_width())),
                            "本機預覽",
                        );
                    });
                    if let Some(duration) = current.longest_cycle() {
                        card.note(&format!("最長動畫週期 {:.1} 秒", duration.as_secs_f32()));
                        let mut playing = !svg::paused(card.native().ctx());
                        if card.switch("播放動畫", &mut playing) {
                            svg::set_paused(card.native().ctx(), !playing);
                        }
                    }
                }
            });
        });
    }
}

/// <summary>視窗和外觀比對共用同一份頁面，範本可單獨執行。</summary>
fn main() -> AppResult {
    let path = std::env::args_os()
        .nth(1)
        .unwrap_or_else(|| "examples/orbit.svg".into());
    run("Rust UI Bricks（鏽磚）", content(path))
}
