//! 使用圖鑑本身與原生軟體畫布重建搜尋設計圖，無需視窗、網路或使用者設定。
use crate::catalog_ui::*;
use rust_ui_bricks::{Canvas, skin, write_png};
use std::{error::Error, path::Path};

/// <summary>建立獨立目錄。五張畫面共用正式圖鑑的查詢、資料、字型和排版。</summary>
pub fn render(dir: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir(dir)?;
    let mut catalog = Catalog::new(false);
    catalog.query = "bricks.carousel".into();
    catalog.mode = 1;
    if !catalog.matches().is_empty() {
        return Err("輪播已出現在基礎件中，請更新空結果案例".into());
    }
    draw(dir, "scope", [1000, 420], Theme::Frost, &mut catalog)?;
    draw(dir, "compact", [390, 630], Theme::Midnight, &mut catalog)?;
    crate::check::preview_flights(|name, catalog| {
        let height = match name {
            "blocked" => 976,
            "recovered" => 823,
            _ => 781,
        };
        draw(dir, name, [1120, height], Theme::Frost, catalog)
    })
}

/// <summary>依序提交字型及封面紋理增量，待圖鑑定位後再繪製，避免首幀量測影響版面。</summary>
fn draw(
    dir: &Path,
    name: &str,
    [width, height]: [usize; 2],
    mut theme: Theme,
    catalog: &mut Catalog,
) -> Result<(), Box<dyn Error>> {
    let ctx = egui::Context::default();
    skin::fonts(&ctx);
    if std::env::var_os("BRICKS_LAYOUT_TRACE").is_some() {
        ctx.enable_accesskit();
    }
    ctx.set_pixels_per_point(2.);
    let mut canvas = Canvas::default();
    for frame in 0..4 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width as f32, height as f32),
            )),
            time: Some(frame as f64 / 60.),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| {
            show(ctx, &mut theme, |page| {
                catalog.draw(page);
            });
        });
        canvas.update(&output.textures_delta);
        if frame == 3 {
            crate::geometry::trace(dir, name, [width, height], &output)?;
            let size =
                [width, height].map(|n| (n as f32 * output.pixels_per_point).round() as usize);
            let pixels = canvas.paint(&ctx, output, size)?;
            write_png(dir.join(format!("{name}.png")), size[0], size[1], &pixels)?;
        }
    }
    Ok(())
}
