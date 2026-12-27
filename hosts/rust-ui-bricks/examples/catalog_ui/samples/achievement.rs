use rust_ui_bricks::prelude::*;

/// <summary>達成條件後發出成就通知。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut notices = Notices::default();
    move |ui| {
        if ui.button("領取成就") {
            ui.achievement_toast(
                &mut notices,
                AchievementToastSpec {
                    title: "晨霧領航",
                    description: "找到燈塔",
                    rarity: ItemRarity::Rare,
                    points: 50,
                },
            );
        }
        ui.notices(&mut notices);
    }
}
