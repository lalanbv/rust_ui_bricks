//! 明細內只投影兩個可執行操作。剪貼簿排程後由使用者貼上確認。
use super::*;
use bricks_workbench::{Detail, RowIntent};

impl View {
    /// <summary>產生剪貼簿任務之前先驗證世代。自動走查只接收文字，不建立寫入任務。</summary>
    pub(super) fn row_event(&mut self, event: RowEvent) -> Task<Message> {
        let probe = self.smoke && self.app.test_output();
        let mut task = Task::none();
        if let Some(mount) = self.app.row_event(event, |text| {
            if probe {
                return RecordWalk::receive(text);
            }
            task = iced::clipboard::write(text.to_owned());
            CopyResult::Submitted
        }) {
            if matches!(event, RowEvent::Key(_, RowKey::Open) | RowEvent::Close(_)) {
                self.hint = Default::default();
                self.hint_dismissed = false;
            }
            self.focus = Some(mount);
            self.station_focus = false;
            return task.chain(iced::widget::operation::focus("button-group"));
        }
        task
    }

    /// <summary>只有邏輯列焦點存在時接管全選，文字欄仍由編輯器處理。</summary>
    pub(super) fn row_key(&self, key: &Key, m: keyboard::Modifiers) -> Option<RowEvent> {
        if let Some(d) = self.app.detail() {
            return Some(match key {
                Key::Named(Named::Escape) if self.hint.dismiss(false) => return None,
                Key::Named(Named::Escape) => RowEvent::Close(d.id),
                Key::Named(Named::Tab) => RowEvent::Tab(d.id),
                Key::Named(Named::Enter | Named::Space) => d.activate(),
                _ => return None,
            });
        }
        let r = self.app.focused_row(self.focus?)?;
        let k = match key {
            Key::Character(c)
                if c.as_str().eq_ignore_ascii_case("a")
                    && (m.command() || m.control())
                    && !m.alt()
                    && !m.shift() =>
            {
                RowKey::All
            }
            _ if m.alt() || m.command() || m.control() => return None,
            Key::Named(Named::ArrowUp) => RowKey::Up(m.shift()),
            Key::Named(Named::ArrowDown) => RowKey::Down(m.shift()),
            Key::Named(Named::Space) => RowKey::Toggle(m.shift()),
            Key::Named(Named::Escape) => RowKey::Reset,
            Key::Named(Named::Enter) => RowKey::Open,
            _ => return None,
        };
        Some(RowEvent::Key(r, k))
    }
}

/// <summary>停用列仍給明細入口與焦點提示，表格首欄採上下排列以免遮住第二欄。</summary>
pub(super) fn entry(
    choice: Element<'static, Input>,
    r: RowIntent,
    focus: bool,
    table: bool,
) -> Element<'static, Input> {
    let b = button(if focus { "→ 明細" } else { "明細" })
        .on_press(Input::Row(RowEvent::Key(r, RowKey::Open)));
    if table {
        iced::widget::column![choice, b].spacing(4).into()
    } else {
        row![choice, b].spacing(8).wrap().into()
    }
}

/// <summary>使用具捲動能力的獨立閱讀頁，回覆區不依賴按鈕顏色。</summary>
pub(super) fn page(d: Detail, hint: &bricks_iced::TooltipHandle) -> Element<'static, Input> {
    let mut body =
        iced::widget::column![text("印件明細"), text(d.info.row.title).size(25)].spacing(16);
    for (k, v) in d.fields() {
        body = body.push(row![text(k).width(96), text(v)].spacing(8));
    }
    body = body
        .push(
            row![
                button(if d.copy_focus { "關閉" } else { "→ 關閉" })
                    .on_press(Input::Row(RowEvent::Close(d.id))),
                bricks_iced::tooltip(
                    button(text(format!(
                        "{}{}",
                        if d.copy_focus { "→ " } else { "" },
                        d.copy_label()
                    )))
                    .on_press(Input::Row(RowEvent::Copy(d.id))),
                    d.copy_hint(),
                    hint,
                    d.copy_focus,
                    false
                )
            ]
            .spacing(10)
            .wrap(),
        )
        .push(text(d.feedback()));
    container(scrollable(body.padding(24).max_width(440)))
        .center(Fill)
        .into()
}
