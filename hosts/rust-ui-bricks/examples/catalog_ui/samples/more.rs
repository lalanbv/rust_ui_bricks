use rust_ui_bricks::prelude::*;
/// <summary>捲到最後一列。第一批模擬失敗，按下重新載入即可繼續。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut pager = InfiniteScrollEngine::new();
    let mut rows = 8;
    let mut batch = 1;
    move |ui| {
        ui.scroll_area("feed", 190., |list| {
            for n in 1..=rows {
                list.label(&format!("第 {n:02} 筆 · 行程紀錄"));
            }
            if let (Some(id), Some(revision)) =
                (RequestId::from_raw(batch), CollectionRevision::from_raw(1))
                && list.infinite_scroll(&mut pager, id, revision)
            {
                if batch == 1 {
                    pager.complete_failure(id, "offline");
                } else if pager.complete_success(id, revision, rows < 24) {
                    rows += 8;
                }
                batch += 1;
                list.native().ctx().request_repaint();
            }
        });
        ui.note(&format!("已載入 {rows} 筆"));
    }
}
