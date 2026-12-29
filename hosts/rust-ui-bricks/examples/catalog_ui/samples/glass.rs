use rust_ui_bricks::prelude::*;

/// <summary>玻璃參數和提醒開關各自保留。首次顯示時沿用應用的玻璃設定。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut style = None;
    let mut reminder = true;
    move |ui| {
        let glass = style.get_or_insert(ui.palette().glass);
        ui.glass_panel("trip", *glass, None, |panel| {
            panel.section(Icon::Calendar, "松山 → 羽田");
            panel.switch("出發前提醒", &mut reminder);
        });
        ui.glass_editor(glass);
        let code = ui.palette().with_glass(*glass).preset_code();
        ui.copy_button("複製玻璃設定", &format!("let palette = {code};"));
    }
}
