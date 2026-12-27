//! 每次只建立面板或內容其中一棵輸入樹。關閉後恢復原有按鍵群組或編輯器。
use super::*;
use bricks_workbench::{PaletteKey as Nav, PaletteStamp};

/// <summary>修飾鍵須為命令鍵或控制鍵，保留系統的其他組合。</summary>
pub(super) fn shortcut(key: &Key, m: keyboard::Modifiers) -> bool {
    matches!(key,Key::Character(c) if c.as_str().eq_ignore_ascii_case("k"))
        && (m.command() || m.control())
        && !m.shift()
        && !m.alt()
}

/// <summary>編輯器已處理的按鍵僅在面板內作導覽。退格只在清空後再次按下時返回。</summary>
pub(super) fn navigate(key: &Key, m: keyboard::Modifiers, empty: bool) -> Option<Nav> {
    Some(match key {
        Key::Named(Named::Escape) => Nav::Cancel,
        Key::Named(Named::Enter) => Nav::Confirm,
        Key::Named(Named::ArrowDown) => Nav::Next,
        Key::Named(Named::ArrowUp) => Nav::Previous,
        Key::Named(Named::Tab) => {
            if m.shift() {
                Nav::Previous
            } else {
                Nav::Next
            }
        }
        Key::Named(Named::PageDown) => Nav::PageNext,
        Key::Named(Named::PageUp) => Nav::PagePrevious,
        Key::Named(Named::Home) if empty => Nav::Home,
        Key::Named(Named::End) if empty => Nav::End,
        Key::Named(Named::Backspace) if empty => Nav::Back,
        _ => return None,
    })
}

impl View {
    /// <summary>來自面板的動作仍經過一般提交，導覽及關閉只改變焦點。</summary>
    pub(super) fn palette_event(&mut self, event: PaletteInput) -> Task<Message> {
        let editing = matches!(event, PaletteInput::Edit(..));
        let action = self.app.palette_input(event);
        if self.app.palette().is_some() {
            if editing {
                return Task::none();
            }
            return iced::widget::operation::focus("commands");
        }
        let task = action.map_or_else(Task::none, |a| self.dispatch(a));
        if self.app.overlay_open() {
            return task;
        }
        let target = if self.station_focus {
            "station-field"
        } else if self.focus.is_some() {
            "button-group"
        } else {
            "main-field"
        };
        task.chain(iced::widget::operation::focus(target))
    }
}

/// <summary>每個按鈕只帶當次查詢的版次與穩定識別。</summary>
fn press(stamp: PaletteStamp, key: Nav) -> Input {
    Input::Palette(PaletteInput::Key(stamp, key))
}

/// <summary>在窄視窗仍可捲至關閉及翻頁操作，停用項不建立點擊訊息。</summary>
pub(super) fn content(p: &Palette) -> Element<'_, Input> {
    let s = p.stamp();
    let path = p.path().items;
    let heading = if path.len() == 1 {
        text(path[0]).size(24).into()
    } else {
        Element::from(
            row![
                button(path[0]).on_press(press(s, Nav::Root)),
                text("›"),
                text(path[1]).size(22)
            ]
            .spacing(8),
        )
    };
    let mut body = iced::widget::column![
        row![
            container(heading).width(Fill),
            button("關閉  Esc").on_press(press(s, Nav::Cancel))
        ]
        .spacing(10),
        text_input("搜尋命令", p.spec().query)
            .id("commands")
            .padding(12)
            .on_input(move |value| Input::Palette(PaletteInput::Edit(s, value))),
        text(p.status()),
    ]
    .spacing(10);
    for r in p.rows() {
        let item = button(text(r.caption()))
            .width(Fill)
            .padding(10)
            .style(if r.active {
                button::primary
            } else {
                button::secondary
            })
            .on_press_maybe((!r.disabled).then(|| press(s, Nav::Pick(r.id))));
        body = body.push(item);
    }
    body = body.push(
        row![
            button("上一頁")
                .on_press_maybe((p.range().start > 0).then(|| press(s, Nav::PagePrevious))),
            button("下一頁").on_press_maybe(
                (p.range().end < p.spec().matched_count).then(|| press(s, Nav::PageNext))
            ),
            text("↑ ↓ 選擇   Enter 執行")
        ]
        .spacing(8),
    );
    container(scrollable(container(body).padding(22).max_width(560)))
        .center(Fill)
        .into()
}
