use rust_ui_bricks::prelude::*;

/// <summary>依可見區自動調整提示位置。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    move |ui| {
        ui.help(
            "行李額度",
            "每人可攜帶一件 7 公斤手提行李",
            Placement::TopCenter,
        );
    }
}
