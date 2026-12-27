use rust_ui_bricks::prelude::*;

/// <summary>在人數範圍內加減，邊界會停用。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut people = MountId::from_raw(2)
        .and_then(|id| NumberState::from_range(id, "同行人數", 2, 1..=8, 1).ok());

    move |ui| {
        if let Some(state) = &mut people {
            let _ = ui.number_stepper(state);
            ui.note(&format!("共 {} 人", state.value()));
        }
    }
}
