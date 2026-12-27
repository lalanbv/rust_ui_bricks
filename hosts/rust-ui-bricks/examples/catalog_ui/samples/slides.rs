use rust_ui_bricks::prelude::*;

/// <summary>點擊箭頭、拖曳或按頁點切換目的地。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut index = 0;
    move |ui| {
        let slides = [
            Slide::new(Cover::Snow, "雪山", "6 天 5 晚"),
            Slide::new(Cover::Sea, "海岸", "4 天 3 晚"),
            Slide::new(Cover::Aurora, "極光", "7 天 6 晚"),
        ];
        ui.carousel(&slides, &mut index);
        ui.note(&format!("第 {} 張，共 {} 張", index + 1, slides.len()));
        // 縮圖與輪播共用資料，點擊縮圖即切換頁面。窄窗自動折行。
        ui.grid(slides.len(), 160., |i, col| {
            if col.cover_card(&slides[i]) {
                index = i;
            }
        });
    }
}
