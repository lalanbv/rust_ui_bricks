use rust_ui_bricks::prelude::*;

/// <summary>顯示平台對應的複製快捷鍵。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    move |ui| {
        ui.kbd(KbdSpec {
            keys: if cfg!(target_os = "macos") {
                &["⌘", "C"]
            } else {
                &["Ctrl", "C"]
            },
        });
    }
}
