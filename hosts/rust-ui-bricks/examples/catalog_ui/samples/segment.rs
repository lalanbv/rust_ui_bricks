use rust_ui_bricks::prelude::*;

/// <summary>選取航程，保留目前索引。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut route = MountId::from_raw(1)
        .and_then(|id| SegmentState::from_labels(id, &["往返", "單程", "多程"], 0).ok());

    move |ui| {
        if let Some(state) = &mut route {
            let _ = ui.segmented_control("航程", state);
            ui.note(["往返航班", "單程航班", "多程航班"][state.selected()]);
        }
    }
}
