use rust_ui_bricks::prelude::*;
/// <summary>勾選景點加入行程，或批次移回候選清單。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut model = TransferEngine::<5>::new();
    for id in 1..=5 {
        let pane = if id < 4 {
            TransferPane::Source
        } else {
            TransferPane::Target
        };
        let _ = model.add_item(id, pane, id == 3);
    }
    move |ui| {
        ui.transfer("tour", &mut model, ["候選", "已加入"], |id| {
            ["古街", "步道", "花園（休園）", "美術館", "市場"][id as usize - 1]
        });
    }
}
