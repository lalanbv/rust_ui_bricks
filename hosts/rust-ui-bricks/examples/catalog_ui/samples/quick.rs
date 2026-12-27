use rust_ui_bricks::prelude::*;
/// <summary>展開命令，用上下鍵略過不可選項，按確認鍵執行。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut last = "尚未選擇";
    let items = ["收藏行程", "同步（離線）", "", "建立副本"].map(|label| MenuItemSpec {
        id: match label {
            "收藏行程" => 1,
            "建立副本" => 4,
            "" => 3,
            _ => 2,
        },
        label,
        disabled: label.contains("離線"),
        separator: label.is_empty(),
        has_submenu: false,
    });
    move |ui| {
        if let Some(id) = ui.menu("quick", "行程操作", &items)
            && let Some(item) = items.iter().find(|i| i.id == id)
        {
            last = item.label;
        }
        ui.note(last);
    }
}
