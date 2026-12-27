use rust_ui_bricks::prelude::*;
/// <summary>點擊裝備解鎖第三個技能。沒有文字焦點時可用數字鍵。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut equipped = false;
    let mut skill = 0;
    move |ui| {
        if let Some(mount) = MountId::from_raw(1) {
            if ui.inventory_slot(InventorySlotSpec {
                mount,
                item_name: "滑翔翼",
                rarity: ItemRarity::Epic,
                quantity: 1,
                cooldown_pct: 0,
                hotkey: None,
                equipped,
            }) {
                equipped = !equipped;
                if !equipped && skill == 2 {
                    skill = 0;
                }
            }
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
