//! 明細使用原生文字和剪貼簿。自管按鍵只在工作台焦點內導覽當頁。
use super::*;

impl Demo {
    /// <summary>舊的按鈕回呼不能恢復焦點或向系統交付文字。</summary>
    pub(super) fn row_event(&mut self, event: RowEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.adapter.is_alive() || self.input.read(cx).composing() {
            return;
        }
        let probe = self.smoke && self.model.test_output();
        if let Some(id) = self.model.row_event(event, |code| {
            if probe {
                return RecordWalk::receive(code);
            }
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(code.to_owned()));
            CopyResult::Submitted
        }) {
            if matches!(event, RowEvent::Key(_, RowKey::Open) | RowEvent::Close(_)) {
                self.hint = Default::default();
                self.hint_dismissed = false;
            }
            self.active = Some(id);
            self.focus.focus(w, cx);
            cx.notify();
        }
    }

    /// <summary>編輯器保留自己的全選。方向鍵可連續移動，空白、開啟與關閉排除重複鍵。</summary>
    pub(super) fn row_key(
        &mut self,
        e: &gpui::KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = e.keystroke.key.as_str();
        let m = e.keystroke.modifiers;
        if let Some(d) = self.model.detail() {
            if !e.is_held && !self.input.read(cx).composing() {
                let op = match key {
                    "escape" if self.hint.dismiss(false) => {
                        cx.notify();
                        return true;
                    }
                    "escape" => RowEvent::Close(d.id),
                    "tab" => RowEvent::Tab(d.id),
                    "enter" | "space" => d.activate(),
                    _ => return true,
                };
                self.row_event(op, w, cx);
            }
            return true;
        }
        if self.model.screen != Screen::Records
            || self.model.overlay_open()
            || self.input.read(cx).composing()
        {
            return false;
        }
        if self.input.read(cx).focus_handle().is_focused(w) {
            if key == "escape" && !self.model.text().is_empty() {
                self.dispatch(Action::ResetSearch, w, cx);
                return true;
            }
            return false;
        }
        if key == "/" && !m.alt && !m.control && !m.platform && !m.shift {
            self.active = None;
            self.input.read(cx).focus_handle().focus(w, cx);
            return true;
        }
        if !self.focus.is_focused(w) {
            return false;
        }
        let Some(r) = self.active.and_then(|mount| self.model.focused_row(mount)) else {
            return false;
        };
        let op = match key {
            "a" if (m.control || m.platform) && !m.shift && !m.alt => RowKey::All,
            _ if m.control || m.platform || m.alt => return false,
            "up" => RowKey::Up(m.shift),
            "down" => RowKey::Down(m.shift),
            "enter" => RowKey::Open,
            "escape" => RowKey::Reset,
            "space" => RowKey::Toggle(m.shift),
            _ => return false,
        };
        if !e.is_held || matches!(op, RowKey::Down(false) | RowKey::Up(false)) {
            self.row_event(RowEvent::Key(r, op), w, cx);
        }
        true
    }
}
