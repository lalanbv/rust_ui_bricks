use rust_ui_bricks::prelude::*;

/// <summary>資料列的穩定識別跟隨印件。已取消的項目仍能查看明細。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut page = 0;
    let mut rows = [
        [(18, "冬季刊", true, true), (14, "咖啡包裝", false, false)],
        [(12, "設計手冊", true, false), (11, "名片", true, false)],
    ];
    let mut detail = "點選明細";
    move |ui| {
        ui.segments(&["第 1 頁", "第 2 頁"], &mut page);
        for (id, title, enabled, checked) in &mut rows[page] {
            let item = ListRow::new(title, *checked)
                .caption("海岸設計室")
                .status(if *enabled { "待取件" } else { "已取消" })
                .selectable(*enabled);
            match ui.list_row(*id, item) {
                Some(ListEvent::Toggle(value)) => {
                    *checked = value;
                }
                Some(ListEvent::Open) => {
                    detail = *title;
                }
                None => {}
            }
        }
        ui.note(detail);
    }
}
