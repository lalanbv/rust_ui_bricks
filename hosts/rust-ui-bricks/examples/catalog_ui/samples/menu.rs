use rust_ui_bricks::prelude::*;

/// <summary>每個動作交給應用處理，危險項目有獨立顏色。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut saved = false;
    move |ui| {
        let trigger = ui.native().label("在這裡按右鍵，或直接點選下方操作");
        trigger.context_menu(|menu| {
            if menu.button("收藏行程").clicked() {
                saved = true;
                menu.close();
            }
            if menu.button("移除收藏").clicked() {
                saved = false;
                menu.close();
            }
        });
        if let Some(mount) = MountId::from_raw(1) {
            let items = [
                ("收藏行程", SemanticTone::Neutral),
                ("移除收藏", SemanticTone::Danger),
            ];
            let menu = ContextMenuSpec {
                mount,
                items: &items,
                active_index: None,
            };
            if let Some(i) = ui.context_menu_card(&menu, &[Icon::Ticket, Icon::Trash]) {
                saved = i == 0;
            }
        }
        ui.note(if saved { "已收藏" } else { "未收藏" });
    }
}
