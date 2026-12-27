use rust_ui_bricks::prelude::*;
/// <summary>完成兩個目標，觸發一次成就通知。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut goals = [("取得地圖", false), ("找到北方燈塔", false)];
    let mut notices = Notices::default();
    let mut earned = false;
    move |ui| {
        if let Some(mount) = MountId::from_raw(1)
            && let Some(i) = ui.quest_tracker(QuestTrackerSpec {
                mount,
                quest_title: "穿過晨霧",
                objectives: &goals,
                reward_summary: "星塵 50",
                pinned: true,
            })
        {
            goals[i].1 = !goals[i].1;
            if !earned && goals.iter().all(|g| g.1) {
                earned = true;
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
        }
        ui.notices(&mut notices);
    }
}
