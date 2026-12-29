//! 所有材質共用相同的卡片與開關，在不讀取設定檔的情況下比較材質與密度。
use rust_ui_bricks::{components::apps::WORKSPACE_SURFACES, prelude::*};

/// <summary>每種材質的辨識特徵。按列舉值配對，調整圖鑑次序仍可維持對應。</summary>
fn note(style: SurfaceStyle) -> &'static str {
    match style {
        SurfaceStyle::Clean => "細線外框，留白分隔內容",
        SurfaceStyle::Bento => "大圓角與兩層柔和陰影",
        SurfaceStyle::Outlined => "加深邊線，標示內容範圍",
        SurfaceStyle::Pixel => "方形輪廓與像素硬陰影",
        SurfaceStyle::Elevated => "柔和陰影拉開卡片層次",
        SurfaceStyle::Flat => "純色底面，省去陰影",
        SurfaceStyle::Glass => "在設定中心調節模糊、折射與高光",
        SurfaceStyle::Neon => "沿品牌色描邊，向外發光",
        SurfaceStyle::Cel => "色塊陰影與頂部高光",
        SurfaceStyle::Comic => "粗墨線與偏移陰影",
        SurfaceStyle::Hud => "斜切對角與短指示線",
        SurfaceStyle::Gilded => "雙層金色細框與暖色陰影",
    }
}

/// <summary>頁面持有密度及各開關的值。材質只套用到單張卡片，離開閉包自動還原。</summary>
pub(crate) fn catalog() -> impl FnMut(&mut View<'_>) {
    let mut enabled = [true; WORKSPACE_SURFACES.len()];
    let mut override_spacing = None;
    let density = [Density::Compact, Density::Normal, Density::Comfortable];
    move |page| {
        page.intro(
            "RUST UI BRICKS    /    12 SURFACES",
            "卡片材質圖鑑",
            "沿用目前配色，對照十二種材質。這裡的間距只影響下方範例。",
        );
        let mut spacing = override_spacing.unwrap_or_else(|| {
            density
                .iter()
                .position(|d| *d == page.palette().cards.density)
                .unwrap_or(1)
        });
        if page.segments(&["緊湊間距", "標準間距", "寬鬆間距"], &mut spacing) {
            override_spacing = Some(spacing);
        }
        let mut t = page.palette();
        t.cards.density = density[spacing];
        page.styled(t, |panel| {
            panel.grid(WORKSPACE_SURFACES.len(), 235., |i, slot| {
                let (key, material, name) = WORKSPACE_SURFACES[i];
                let style = t.with_surface(material, t.cards.radius, density[spacing]);
                slot.styled(style, |ui| {
                    let contents = |card: &mut View<'_>| {
                        card.section(Icon::Layers, name);
                        card.note(note(material));
                        card.switch("到期提醒", &mut enabled[i]);
                    };
                    if material == SurfaceStyle::Glass {
                        ui.glass_panel(key, style.glass, None, contents);
                    } else {
                        ui.card(key, contents);
                    }
                });
            });
        });
    }
}
/// <summary>視窗和擷取共用整份圖鑑。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    if let Some(flag) = args.next() {
        if flag != "--capture" || args.len() != 1 {
            return Err("請使用 --capture 和新的 PNG 檔名".into());
        }
        return rust_ui_bricks::snapshot(args.next().ok_or("缺少路徑")?, [1120, 760], catalog());
    }
    run("鏽磚 · 卡片材質圖鑑", catalog())?;
    Ok(())
}
