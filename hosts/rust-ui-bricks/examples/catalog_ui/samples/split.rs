use rust_ui_bricks::prelude::*;
/// <summary>拖曳中線或聚焦後按左右鍵。窄窗會自動上下排列。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut width = 195;
    let mut selected = 0;
    move |ui| {
        let entries = ["雪山", "翡翠山谷", "暖陽古道"];
        ui.split_pane("layout", &mut width, 154, |side, pane| {
            if side == 0 {
                let options = entries.map(|s| OptionTile::new(s, s, s == entries[selected]));
                if let Some(i) = pane.option_grid("trail", &options, 1) {
                    selected = i;
                }
            } else {
                pane.title(entries[selected]);
                pane.note(["雪線上的日出", "循著溪谷走進森林", "沿石階前往古村"][selected]);
                pane.metric(["6 天", "5 天", "4 天"][selected]);
            }
        });
    }
}
