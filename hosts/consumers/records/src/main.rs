//! 第二個外部應用只接一個圖形宿主，無需工作台或其他圖形框架。
#![forbid(unsafe_code)]
use bricks_components::apps::RecordsModel;
use bricks_tokens::{Color, IdAllocator};

/// <summary>以對外公開的顏色轉換與資料列表確認圖形套件可獨立使用。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let accent = bricks_egui::color(Color::hex(0x245B88));
    assert_eq!(accent.to_array(), [0x24, 0x5b, 0x88, 255]);
    let mut model = RecordsModel::new(IdAllocator::new().next_id()?)?;
    model.select_current_page(true);
    model.page = 1;
    assert!(model.store.toggle_row(2412, false));
    let export = model.prepare_export();
    assert_eq!((export.ready_count, export.off_page_count), (6, 5));
    // 在沒有桌面工作台的情況下透過公開介面繪製一幀，核對輔助技術讀到的實際內容。
    let theme = bricks_resolve::ThemePublisher::new(&bricks_resolve::ThemeSpec::default())?;
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let frame = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let view = bricks_egui::BricksUi::new(theme.current(), egui::Id::new("summary"), None);
            view.show(ui, |ui| {
                view.record_summary(ui, model.summary());
            });
        });
    });
    let tree = frame
        .platform_output
        .accesskit_update
        .ok_or("沒有無障礙節點")?;
    assert!(!frame.shapes.is_empty());
    assert!(
        tree.nodes
            .iter()
            .any(|(_, node)| node.role() == egui::accesskit::Role::Label
                && node.value() == Some("可匯出 6 筆"))
    );
    assert!(tree.nodes.iter().any(|(_, node)| node.role()
        == egui::accesskit::Role::ProgressIndicator
        && node.value().is_some_and(|text| text.contains("頁外 5 筆"))));
    // 用相同宿主再呈現港區條件。原先六筆中只有兩筆符合，四筆隱藏，匯出票仍涵蓋六筆。
    use bricks_components::{RecordFacet, RecordFilters};
    model.apply_filters("", RecordFilters::default().with(RecordFacet::Harbor, true))?;
    let counts = model.scope_counts();
    assert_eq!((counts.matched, counts.on_page, counts.hidden), (5, 2, 4));
    let frame = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let view = bricks_egui::BricksUi::new(theme.current(), egui::Id::new("summary"), None);
            view.show(ui, |ui| {
                view.filter_details(ui, counts, true);
            });
        });
    });
    let tree = frame
        .platform_output
        .accesskit_update
        .ok_or("沒有統計節點")?;
    for label in [
        "符合條件",
        "5 筆",
        "結果內已選",
        "2 筆",
        "匯出包含未顯示的選取（4 筆）",
    ] {
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.value() == Some(label))
        );
    }
    assert_eq!(model.prepare_export().ready_count, 6);
    println!(
        "紀錄消費者通過，單一宿主與跨頁選取六筆，已讀回進度及頁外筆數、三張統計卡與隱藏四筆的提示"
    );
    Ok(())
}
