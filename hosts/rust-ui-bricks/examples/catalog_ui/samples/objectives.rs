use rust_ui_bricks::prelude::*;

/// <summary>逐項完成任務，進度同步更新。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut goals = [("取得地圖", false), ("找到北方燈塔", false)];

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
        }
    }
}
