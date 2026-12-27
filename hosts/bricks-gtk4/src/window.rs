//! GTK4 會保留頂層視窗。建立中途失敗時必須主動銷毀，才能讓子樹和訊號一併歸還。
use bricks_tokens::BricksError;
use gtk4::{Window, prelude::*};

struct PendingWindow {
    window: Window,
    published: bool,
}

impl Drop for PendingWindow {
    /// <summary>建立者回傳錯誤或展開時解除原生頂層註冊，已交付的視窗交由宿主負責。</summary>
    fn drop(&mut self) {
        if !self.published {
            self.window.destroy();
        }
    }
}

/// <summary>配置尚未映射的頂層及子樹。建立者不得自行顯示視窗或把未完成的控制項交給其他擁有者。</summary>
/// 搭配執行期的 try_create_window 使用。將訂閱、樣式等需要保留的資源放進成功回傳值。
pub fn prepare_window<T>(
    build: impl FnOnce(&Window) -> Result<T, BricksError>,
) -> Result<(Window, T), BricksError> {
    let mut pending = PendingWindow {
        window: Window::new(),
        published: false,
    };
    let resources = build(&pending.window)?;
    if pending.window.is_visible() || pending.window.is_mapped() {
        return Err(BricksError::invalid("gtk4.premature_display"));
    }
    pending.published = true;
    Ok((pending.window.clone(), resources))
}
