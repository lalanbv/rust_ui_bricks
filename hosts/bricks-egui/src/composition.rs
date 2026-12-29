//! 單行編輯器的組字隔離。每個同時接受鍵盤的區域使用一個狀態。
use egui::{Context, Event, Id, ImeEvent, Key, Response, TextEdit};

/// <summary>同一時刻只有一個編輯器持有未確認文字。工作台和撤銷歷史只保留正式輸入。</summary>
#[derive(Default, Clone)]
pub struct Composition {
    owner: Option<Id>,
    preedit: String,
    baseline: String,
    detached: bool,
    defer: bool,
}

impl Composition {
    /// <summary>在繪製區域前呼叫一次。返回值涵蓋結束組字的當輪，供呼叫端阻擋送出及快捷鍵。</summary>
    /// 參數只列出本區域可編輯的欄位識別及本輪正式內容。外部回填不同文字時捨棄舊的組字。
    pub fn begin(&mut self, ctx: &Context, fields: &[(Id, &str)]) -> bool {
        let active = self.owner.is_some();
        self.defer = false;
        self.check_focus(ctx);
        if let Some(owner) = self.owner
            && !fields
                .iter()
                .any(|(id, text)| *id == owner && *text == self.baseline)
        {
            self.detach(ctx);
        }
        let focus = ctx
            .memory(|m| m.focused())
            .filter(|id| fields.iter().any(|(key, _)| key == id));
        let focused = ctx.input(|i| i.focused);
        let mut guard = active;
        ctx.input_mut(|input| {
            guard |= input.events.iter().any(|e| matches!(e, Event::Ime(_)));
            if !guard || (!active && focus.is_none()) {
                return;
            }
            input.events.retain_mut(|event| {
                let Event::Ime(ime) = event else {
                    // 避免同一個確認鍵既選候選字又提交表單，刪除和方向鍵也只留給輸入法。
                    return !matches!(
                        event,
                        Event::Key {
                            key: Key::Enter
                                | Key::Escape
                                | Key::Backspace
                                | Key::Delete
                                | Key::ArrowUp
                                | Key::ArrowDown
                                | Key::ArrowLeft
                                | Key::ArrowRight,
                            pressed: true,
                            ..
                        }
                    );
                };
                match ime {
                    ImeEvent::Enabled => {
                        self.detached = false;
                    }
                    ImeEvent::Preedit(text) => {
                        self.owner = focus.filter(|_| focused && !text.is_empty());
                        self.preedit.clone_from(text);
                        if self.owner.is_some() {
                            self.detached = false;
                        }
                    }
                    ImeEvent::Commit(text) => {
                        // egui 只編輯正式緩衝區一次，讓原生的選取取代、游標及撤銷機制生效。
                        self.owner = None;
                        self.preedit.clear();
                        if !self.detached && focused && focus.is_some() && !text.is_empty() {
                            *event = Event::Text(std::mem::take(text));
                            return true;
                        }
                    }
                    ImeEvent::Disabled => {
                        self.owner = None;
                        self.preedit.clear();
                        self.detached = false;
                    }
                }
                false
            });
            // 同輪可能已有正式文字或貼上，先讓正式編輯器消費，下一輪再顯示新的候選。
            self.defer = self.owner.is_some()
                && input.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Text(_)
                            | Event::Paste(_)
                            | Event::Cut
                            | Event::Key { pressed: true, .. }
                            | Event::PointerButton { .. }
                    )
                });
        });
        if self.defer {
            ctx.request_repaint();
        }
        if self.owner.is_none() {
            self.baseline.clear();
        }
        guard
    }

    /// <summary>預編輯只繪製在副本。選取範圍沿用正式游標，撤銷記錄須獨立，避免取消後復活候選字。</summary>
    pub fn edit(
        &mut self,
        ctx: &Context,
        id: Id,
        text: &mut String,
        draw: impl FnOnce(&mut String) -> Response,
    ) -> Response {
        if self.owner != Some(id) {
            return draw(text);
        }
        if self.defer {
            let response = draw(text);
            self.baseline.clone_from(text);
            return response;
        }
        self.baseline.clone_from(text);
        let saved = TextEdit::load_state(ctx, id).unwrap_or_default();
        let mut temporary = egui::text_edit::TextEditState::default();
        temporary.cursor = saved.cursor;
        temporary.store(ctx, id);
        ctx.input_mut(|input| {
            input.events.push(Event::Ime(ImeEvent::Enabled));
            input
                .events
                .push(Event::Ime(ImeEvent::Preedit(self.preedit.clone())));
        });
        let mut response = draw(&mut text.clone());
        ctx.input_mut(|input| input.events.retain(|e| !matches!(e, Event::Ime(_))));
        saved.store(ctx, id);
        // 複本收到候選字時原生編輯器也會回報變更。只保留焦點與點擊等狀態，避免外層依錯誤的變更訊號重選第一項。
        response.flags.remove(egui::response::Flags::CHANGED);
        response
    }

    /// <summary>繪製後再次核對視窗和控制項焦點。未結案的組字不能移交給下一個欄位。</summary>
    pub fn check_focus(&mut self, ctx: &Context) -> Option<Id> {
        if let Some(id) = self.owner
            && (!ctx.input(|i| i.focused) || !ctx.memory(|m| m.has_focus(id)))
        {
            self.detach(ctx);
        }
        self.owner
    }

    /// <summary>撤銷原擁有者並要求重繪。晚到的確認不能套用到剛取得焦點或回填的新內容。</summary>
    fn detach(&mut self, ctx: &Context) {
        self.cancel();
        ctx.request_repaint();
    }

    /// <summary>清空或卸載編輯區時丟棄候選字。新一輪組字開始前，忽略原擁有者晚到的確認。</summary>
    pub fn cancel(&mut self) {
        self.detached |= self.owner.take().is_some();
        self.defer = false;
        self.baseline.clear();
        self.preedit.clear();
    }
}
