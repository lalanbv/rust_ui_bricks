use rust_ui_bricks::prelude::*;

/// <summary>兩端每次移動一百元，保留至少三百元間距。半星代表半分。</summary>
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
    let mut rating = ids.next_id().and_then(|mount| {
        RatingState::new(
            RateSpec {
                mount,
                label: "旅客評價",
                value_tenths: 35,
                max_stars: 5,
                allow_half: true,
                readonly: false,
            },
            true,
        )
    });
    move |ui| {
        if let (Ok(amount), Ok(stars)) = (&mut prices, &mut rating) {
            if ui.range_field(amount).is_err() {
                ui.note("請重新選擇房價");
            }
            ui.divider();
            ui.label(stars.label());
            if ui.rating_field(stars).is_err() {
                ui.note("請重新選擇評分");
            }
            let mark = f32::from(stars.value_tenths()) / 10.;
            ui.badge(&format!("{mark:.1} 分以上"));
        }
    }
}
