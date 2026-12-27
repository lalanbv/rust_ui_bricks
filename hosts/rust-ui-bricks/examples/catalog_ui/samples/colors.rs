use rust_ui_bricks::prelude::*;

/// <summary>色票切換後只改變預覽區域，其他卡片保持原有主題。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut selected = Theme::Frost;
    move |ui| {
        let options = Theme::ALL.map(|theme| {
            let title = ["冰川", "原木", "深空", "紫韻"][theme as usize];
            OptionTile::new(theme as usize, title, selected == theme).swatch(theme.palette().blue)
        });
        if let Some(i) = ui.option_grid("palette", &options, 4) {
            selected = Theme::ALL[i];
        }
        ui.styled(selected.palette(), |panel| {
            panel.card("preview", |card| {
                card.title("海岸設計室");
                card.badge(
                    ["冰川已同步", "原木已同步", "深空已同步", "紫韻已同步"][selected as usize],
                );
            });
        });
    }
}
