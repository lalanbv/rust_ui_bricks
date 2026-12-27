use rust_ui_bricks::prelude::*;

/// <summary>按數字鍵或點擊切換技能。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut skill = 0;
    let mut equipped = false;
    move |ui| {
        ui.switch("解鎖滑翔", &mut equipped);
        if let Some(mount) = MountId::from_raw(1) {
            let labels = ["偵查", "攀登", "滑翔"];
            if let Some(i) = ui.skill_hotbar(SkillHotbarSpec {
                mount,
                labels: &labels,
                active_slot: Some(skill),
                cooldown_mask: if equipped { 0 } else { 4 },
            }) {
                skill = i;
            }
            ui.note(&format!("目前技能 · {}", labels[skill]));
        }
    }
}
