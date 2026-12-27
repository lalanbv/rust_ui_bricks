//! 獨立應用可保留圖鑑狀態，按需從自己的頁面導向指定元件。
use rust_ui_bricks::{
    catalog::{self, Action, Catalog},
    prelude::*,
};

/// <summary>只有進入圖鑑時才繪製清單，返回後主頁上的範例仍保留獨立狀態。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut catalog = Catalog::new(true);
    let mut exploring = false;
    let key = "bricks.carousel";
    let mut preview = catalog::preview(key).ok_or("找不到輪播")?;
    let source = catalog::program(key).ok_or("缺少範例程式")?;
    run("我的元件庫", move |page| {
        if exploring {
            if catalog.draw(page) == Some(Action::Back) {
                exploring = false;
                page.native().ctx().request_repaint();
            }
            return;
        }
        page.intro("元件庫", "我的收藏", "操作範例、複製程式或開啟完整圖鑑。");
        page.card("favorite", |ui| {
            preview(ui);
            if ui.button("在圖鑑查看範例") && catalog.focus(key) {
                exploring = true;
                ui.native().ctx().request_repaint();
            }
            ui.source_code(key, "src/main.rs", &source, 240.);
        });
    })?;
    Ok(())
}
