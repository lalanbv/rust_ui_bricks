use rust_ui_bricks::prelude::*;

/// <summary>固定一個區塊，讓它自動移到同組最前面。移到另一欄後卡片會沿用該欄的外觀。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut board = Board::new(
        ["規劃中", "已確認"],
        [(0, "今日票價", 0), (1, "我的里程", 0), (2, "目的地", 1)],
    )
    .map(|board| board.min_width(208));
    let mut people = 1;
    move |ui| {
        let Ok(board) = board.as_mut() else {
            ui.note("無效的工作台設定");
            return;
        };
        let _ = board.set_palette(1, Some(Theme::Midnight.palette()));
        if ui.board("trip", board, |key, card| match key {
            0 => {
                card.metric(&format!("¥{}", 1924 * people));
                card.stepper("乘客", &mut people, 1..=9);
            }
            1 => {
                card.metric("12,540");
                card.progress(0.72);
            }
            _ => {
                card.cover_card(&Slide::new(Cover::Snow, "雪山", "6 天 5 晚"));
            }
        }) {
            // 需要保存時可將 board.layout() 交給應用，重新載入時使用 board.restore(...)。
            ui.native().ctx().request_repaint();
        }
        if board.can_undo() && ui.button("復原版面") {
            board.undo();
        }
        if board.can_redo() && ui.button("重做版面") {
            board.redo();
        }
    }
}
