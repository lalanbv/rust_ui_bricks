use rust_ui_bricks::prelude::*;

/// <summary>同一張卡片內的航程、人數與價格均由應用持有。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut route = MountId::from_raw(1)
        .and_then(|id| SegmentState::from_labels(id, &["往返", "單程", "多程"], 0).ok());
    let mut direct = true;
    let mut people = MountId::from_raw(2)
        .and_then(|id| NumberState::from_range(id, "同行人數", 2, 1..=8, 1).ok());
    move |ui| {
        let (Some(route), Some(people)) = (&mut route, &mut people) else {
            ui.note("請檢查航程與人數範圍");
            return;
        };
        if ui.segmented_control("航程", route).is_err() {
            ui.note("請重新選擇航程");
        }
        ui.switch("只看直飛", &mut direct);
        if ui.number_stepper(people).is_err() {
            ui.note("請重新選擇人數");
        }
        let price = [1924, 1050, 2600][route.selected()] + if direct { 200 } else { 0 };
        ui.metric(&format!("¥{}", price * people.value()));
    }
}
