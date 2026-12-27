use rust_ui_bricks::prelude::*;

/// <summary>點擊固定標記，程式可據此調整排列。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut pinned = false;
    move |ui| {
        ui.block_widget("tile", "我的里程", &mut pinned, |card| {
            card.metric("12,540");
        });
    }
}
