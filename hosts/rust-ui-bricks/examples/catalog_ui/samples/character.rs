use rust_ui_bricks::prelude::*;

/// <summary>切換角色時一併更換插圖。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut pilot = 0;
    move |ui| {
        ui.segments(&["青禾", "星澤"], &mut pilot);
        if let (Some(mount), Some(id)) = (MountId::from_raw(1), ImageAssetId::from_raw(1)) {
            let mut layer = ImageLayerSpec::new(id, Color::DEEP_INK);
            // 極光保留山脊，海岸保留日出，低視窗的角色橫幅也沿用相同焦點。
            layer.focal_y_pct = [35, 15][pilot];
            ui.character_card(
                CharacterCardSpec {
                    mount,
                    name: ["青禾", "星澤"][pilot],
                    role_tag: "領航員",
                    rarity: ItemRarity::Rare,
                    level: 16,
                    archetype: StyleArchetype::GameScifi,
                    artwork: Some(layer),
                },
                Some(([Cover::Aurora, Cover::Sea][pilot], 16. / 9.)),
            );
        }
    }
}
