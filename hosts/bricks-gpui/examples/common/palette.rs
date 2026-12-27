//! 保留獨立輸入實體和訂閱，避免把命令查詢寫入工作區或紀錄篩選。
use super::*;
use bricks_workbench::PaletteKey as Nav;

impl Demo {
    /// <summary>焦點由開啟來源交給編輯器，取消後交還。提交動作仍進入宿主原本的更新路徑。</summary>
    pub(super) fn palette_event(
        &mut self,
        event: PaletteInput,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, PaletteInput::Open) {
            if self.model.overlay_open()
                || self.input.read(cx).composing()
                || self
                    .station
                    .as_ref()
                    .is_some_and(|(e, _)| e.read(cx).composing())
            {
                return;
            }
            self.origin = w.focused(cx);
        } else if self.search.read(cx).composing()
            && !matches!(event, PaletteInput::Key(_, Nav::Cancel))
        {
            return;
        }
        // 純導覽不應重置文字游標和選區。切頁時編輯器才需要同步清空查詢。
        let reset = matches!(event, PaletteInput::Open | PaletteInput::Edit(..));
        let path = self.model.palette().map(|p| p.path().items);
        let action = self.model.palette_input(event);
        if let Some(p) = self.model.palette() {
            let theme = self.model.theme();
            self.search.update(cx, |e, cx| {
                if reset || path != Some(p.path().items) {
                    e.reset(p.spec().query);
                }
                e.style = theme.query_field(StyleQuery {
                    focus_visible: true,
                    ..StyleQuery::text_field()
                });
                cx.notify();
            });
            self.search.read(cx).focus_handle().focus(w, cx);
        } else {
            self.origin
                .take()
                .unwrap_or_else(|| self.focus.clone())
                .focus(w, cx);
            if let Some(action) = action {
                self.dispatch(action, w, cx);
            }
        }
        cx.notify();
    }

    /// <summary>組字與一般編輯優先交給原生文字介面。按住確認鍵不能進入第二層指令。</summary>
    pub(super) fn palette_key(
        &mut self,
        e: &gpui::KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(p) = self.model.palette() else {
            return;
        };
        if self.search.read(cx).composing() {
            return;
        }
        let nav = match e.keystroke.key.as_str() {
            "up" => Nav::Previous,
            "down" => Nav::Next,
            "tab" if e.keystroke.modifiers.shift => Nav::Previous,
            "tab" => Nav::Next,
            "pageup" => Nav::PagePrevious,
            "pagedown" => Nav::PageNext,
            "backspace" if p.spec().query.is_empty() => Nav::Back,
            "home" if p.spec().query.is_empty() => Nav::Home,
            "end" if p.spec().query.is_empty() => Nav::End,
            "escape" => Nav::Cancel,
            "enter" => Nav::Confirm,
            _ => return,
        };
        cx.stop_propagation();
        if !e.is_held || matches!(nav, Nav::Previous | Nav::Next) {
            self.palette_event(PaletteInput::Key(p.stamp(), nav), w, cx);
        }
    }

    /// <summary>以穩定鍵掛載結果，失效的點擊不改動查詢或實體焦點。</summary>
    pub(super) fn palette_view(
        &self,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let s = self
            .adapter
            .project_universal(self.model.theme(), None, StyleQuery::text_field())
            .surface;
        let stamp = p.stamp();
        let control = |id: u64, title: String, nav: Nav, enabled: bool, selected: bool| {
            div()
                .id(("quick", id))
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(color(if selected { s.text } else { s.border }))
                .bg(color(s.surface_background))
                .when(!enabled, |v| v.opacity(0.55))
                .child(title)
                .when(enabled, |v| {
                    v.cursor_pointer()
                        .on_click(cx.listener(move |this, _, w, cx| {
                            if this
                                .model
                                .palette()
                                .is_some_and(|current| current.stamp() == stamp)
                            {
                                this.palette_event(PaletteInput::Key(stamp, nav), w, cx);
                            }
                        }))
                })
        };
        let path = p.path().items;
        let mut header = div().flex().items_center().gap_2();
        if path.len() > 1 {
            header = header
                .child(control(0, path[0].into(), Nav::Root, true, false))
                .child("›");
        }
        header = header
            .child(div().text_xl().flex_1().child(path[path.len() - 1]))
            .child(control(1, "關閉  Esc".into(), Nav::Cancel, true, false));
        let mut list = div()
            .flex()
            .flex_col()
            .gap_2()
            .flex_shrink_0()
            .child(header)
            .child("搜尋命令")
            .child(self.search.clone())
            .child(p.status());
        for r in p.rows() {
            list = list.child(control(
                r.id,
                r.caption(),
                Nav::Pick(r.id),
                !r.disabled,
                r.active,
            ));
        }
        list.child(
            div()
                .flex()
                .gap_2()
                .items_center()
                .flex_wrap()
                .child(control(
                    2,
                    "上一頁".into(),
                    Nav::PagePrevious,
                    p.range().start > 0,
                    false,
                ))
                .child(control(
                    3,
                    "下一頁".into(),
                    Nav::PageNext,
                    p.range().end < p.spec().matched_count,
                    false,
                ))
                .child("↑ ↓ 選擇   Enter 執行"),
        )
    }
}
