use rust_ui_bricks::prelude::*;

/// <summary>切換文字遮罩，請使用測試資料。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut value = String::new();
    let mut visible = false;
    move |ui| {
        ui.password("guest", "練習用通行碼", &mut value, &mut visible);
    }
}
