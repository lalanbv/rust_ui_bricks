use rust_ui_bricks::prelude::*;

/// <summary>點選物品切換裝備狀態。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut equipped = false;
    move |ui| {
        if let Some(mount) = MountId::from_raw(1)
            && ui.inventory_slot(InventorySlotSpec {
                mount,
                item_name: "滑翔翼",
                rarity: ItemRarity::Epic,
                quantity: 1,
                cooldown_pct: 0,
                hotkey: None,
                equipped,
            })
        {
            equipped = !equipped;
        }
    }
}
