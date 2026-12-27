use rust_ui_bricks::prelude::*;
/// <summary>左右滑動或點擊行程，展開另一筆時前一筆自動收起。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut rows = SwipeCellEngine::<2>::new(77, 34);
    for id in 1..=2 {
        let _ = rows.register_row(id);
    }
    let mut favorite = [false; 2];
    move |ui| {
        for (i, label) in ["京都 · 嵐山", "大阪 · 中之島"].iter().enumerate() {
            let title = if favorite[i] {
                format!("已收藏 · {label}")
            } else {
                label.to_string()
            };
            if let Some(side) = ui.swipe_cell(&mut rows, i as u64 + 1, &title, ["收藏", "取消"])
            {
                favorite[i] = side == SwipeSide::LeftOpen;
            }
        }
    }
}
