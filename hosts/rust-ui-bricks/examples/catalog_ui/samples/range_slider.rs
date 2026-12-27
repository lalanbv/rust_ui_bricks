use rust_ui_bricks::prelude::*;

/// <summary>移動上下限，保留至少三百元間距。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut ids = rust_ui_bricks::tokens::IdAllocator::new();
    let mut prices = ids.next_id().and_then(|mount| {
        RangeState::new(
            RangeSliderSpec {
                mount,
                label: "每晚房價",
                min: 0,
                max: 5000,
                step: 100,
                start: 1000,
                end: 3600,
                disabled: false,
            },
            300,
        )
    });

    move |ui| {
        if let Ok(state) = &mut prices {
            let _ = ui.range_field(state);
        }
    }
}
