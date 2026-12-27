use rust_ui_bricks::prelude::*;

/// <summary>以半星為單位調整評分。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut ids = rust_ui_bricks::tokens::IdAllocator::new();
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
        if let Ok(stars) = &mut rating {
            ui.label(stars.label());
            if ui.rating_field(stars).is_err() {
                ui.note("請重新選擇評分");
            }
            let mark = f32::from(stars.value_tenths()) / 10.;
            ui.badge(&format!("{mark:.1} 分以上"));
        }
    }
}
