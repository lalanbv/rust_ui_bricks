use rust_ui_bricks::prelude::*;
/// <summary>點選隊伍切換關注名次，分數旁為排名變動。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut rank = 2;
    move |ui| {
        if let Some(mount) = MountId::from_raw(1)
            && let Some(i) = ui.leaderboard(LeaderboardSpec {
                mount,
                season_title: "冬季航行賽",
                entries: &[("浮光", 9240, 1), ("山嵐", 8720, -1), ("白帆", 7930, 2)],
                highlight_rank: Some(rank),
            })
        {
            rank = i + 1;
        }
        ui.note(&format!("關注第 {rank} 名"));
    }
}
