use rust_ui_bricks::prelude::*;

/// <summary>切換角色時一併更換插圖。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut pilot = 0;
    move |ui| {
        ui.segments(&["青禾", "星澤"], &mut pilot);
        if let (Some(mount), Some(id)) = (MountId::from_raw(1), ImageAssetId::from_raw(1)) {
            ui.character_card(
                CharacterCardSpec {
                    mount,
                    name: ["青禾", "星澤"][pilot],
                    role_tag: "領航員",
                    rarity: ItemRarity::Rare,
                    level: 16,
                    archetype: StyleArchetype::GameScifi,
                    artwork: Some(ImageLayerSpec::new(id, Color::DEEP_INK)),
                },
                Some(([Cover::Aurora, Cover::Sea][pilot], 16. / 9.)),
            );
        }
    }
}
