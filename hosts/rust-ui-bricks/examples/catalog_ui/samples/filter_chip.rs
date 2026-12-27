use rust_ui_bricks::prelude::*;

/// <summary>兩個篩選條件可以同時啟用。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut direct = true;
    let mut daytime = false;
    move |ui| {
        ui.toolbar(|bar| {
            bar.filter_chip("只看直飛", &mut direct);
            bar.filter_chip("白天出發", &mut daytime);
        });
        ui.note(&format!(
            "符合條件 · {} 班",
            match (direct, daytime) {
                (true, true) => 2,
                (true, false) => 5,
                (false, true) => 4,
                (false, false) => 8,
            }
        ));
    }
}
