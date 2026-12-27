use rust_ui_bricks::prelude::*;

/// <summary>點擊封面查看目的地。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut selected = false;
    move |ui| {
        if ui.cover_card(&Slide::new(Cover::Sea, "海岸", "4 天 3 晚")) {
            selected = !selected;
        }
        if selected {
            ui.note("已選海岸");
        }
    }
}
