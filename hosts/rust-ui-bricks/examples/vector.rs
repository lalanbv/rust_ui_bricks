//! 獨立應用只需將 orbit.svg 放在專案的 examples 目錄。
use rust_ui_bricks::prelude::*;
static ORBIT: svg::Asset = include_svg!("examples/orbit.svg");

/// <summary>範例保留文字與操作，關閉動效仍有完整語義。</summary>
fn main() -> AppResult {
    run("Rust UI Bricks（鏽磚）", |page| {
        page.heading("向量動畫");
        ORBIT.show(
            page.native(),
            rust_ui_bricks::egui::vec2(96., 96.),
            "軌道示意",
        );
        let mut playing = !svg::paused(page.native().ctx());
        if page.switch("播放動畫", &mut playing) {
            svg::set_paused(page.native().ctx(), !playing);
        }
    })
}
