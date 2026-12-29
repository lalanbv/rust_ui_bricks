//! 獨立應用只需將 orbit.svg 放在專案的 examples 目錄。
use rust_ui_bricks::prelude::*;
static ORBIT: svg::Asset = include_svg!("examples/orbit.svg");

/// <summary>範例保留文字與操作，關閉動效仍有完整語義。</summary>
pub(crate) fn content() -> impl FnMut(&mut View<'_>) + 'static {
    let mut choice = 1;
    move |page: &mut View<'_>| {
        page.centered_column(504., |page| {
            page.intro(
                "向量動畫",
                "軌道示意",
                "調整預覽大小，或暫停動畫查看目前位置。",
            );
            page.card("orbit", |card| {
                let side: f32 = [104., 160., 218.][choice];
                card.native().vertical_centered(|ui| {
                    ORBIT.show(
                        ui,
                        rust_ui_bricks::egui::Vec2::splat(side.min(ui.available_width())),
                        "軌道示意",
                    );
                });
                card.segments(&["小", "中", "大"], &mut choice);
                let mut playing = !svg::paused(card.native().ctx());
                if card.switch("播放動畫", &mut playing) {
                    svg::set_paused(card.native().ctx(), !playing);
                }
            });
        });
    }
}

/// <summary>視窗和外觀比對共用同一份頁面，範本可單獨執行。</summary>
fn main() -> AppResult {
    run("Rust UI Bricks（鏽磚）", content())
}
