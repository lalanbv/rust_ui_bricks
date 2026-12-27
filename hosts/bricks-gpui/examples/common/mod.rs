mod detail;
mod palette;
mod settings;
use bricks_adapters::gpui::GpuiAdapter;
use bricks_gpui::{Edit, Editor, color, focused_button};
use bricks_resolve::StyleQuery;
use bricks_workbench::{Action, DesktopWindow, PromptTarget, Screen, WindowRemoval, Workbench};
use bricks_workbench::{CopyResult, RecordWalk, RowEvent, RowKey};
use bricks_workbench::{Palette, PaletteInput, PaletteWalk};
use gpui::{
    App, Bounds, Context, Entity, Subscription, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, size,
};

struct Demo {
    model: Workbench,
    adapter: GpuiAdapter,
    focus: gpui::FocusHandle,
    active: Option<bricks_tokens::MountId>,
    input: Entity<Editor>,
    _subscription: Subscription,
    station: Option<(Entity<Editor>, Subscription)>,
    smoke: bool,
    frames: usize,
    walk: PaletteWalk,
    rows: RecordWalk,
    page_walk: bricks_workbench::PageSizeWalk,
    hint: bricks_gpui::TooltipHandle,
    hint_dismissed: bool,
    search: Entity<Editor>,
    _search_subscription: Subscription,
    origin: Option<gpui::FocusHandle>,
}

impl Demo {
    /// <summary>鍵盤在兩個輸入欄與可用按鈕循環，確認時焦點限制於兩個答覆。</summary>
    fn key(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        if self.model.palette().is_some() {
            return self.palette_key(event, window, cx);
        }
        if self.row_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        if key == "k"
            && (mods.control || mods.platform)
            && !mods.shift
            && !mods.alt
            && !event.is_held
        {
            self.palette_event(PaletteInput::Open, window, cx);
            cx.stop_propagation();
            return;
        }
        let input = self.input.read(cx);
        let name = input.focus_handle();
        let station = self.station.as_ref().map(|(e, _)| e.read(cx));
        if input.composing() || station.is_some_and(Editor::composing) {
            return;
        }
        let search = station.map(Editor::focus_handle);
        let in_station = search.as_ref().is_some_and(|s| s.is_focused(window));
        if let Some(id) = self.model.prompt.as_ref().map(|p| p.id) {
            if event.is_held {
                return;
            }
            match key {
                "tab" => {
                    self.model.prompt_tab(id);
                }
                "escape" => {
                    self.dispatch(Action::Reply(id, false), window, cx);
                }
                "enter" | "space" => {
                    if let Some(answer) = self.model.prompt_positive(id) {
                        self.dispatch(Action::Reply(id, answer), window, cx);
                    }
                }
                _ => {
                    return;
                }
            }
        } else if key == "tab" {
            let mut buttons: Vec<_> = self
                .model
                .groups()
                .into_iter()
                .flat_map(|g| g.controls)
                .filter(|b| b.tab_stop(&self.model) || b.row(&self.model).is_some())
                .map(|b| b.key)
                .collect();
            let page = self.model.page_size_control().spec();
            if page.operable() {
                buttons.insert(0, page.mount);
            }
            let field_count = 1 + usize::from(search.is_some());
            let count = field_count + buttons.len();
            let current = if name.is_focused(window) {
                Some(0)
            } else if in_station {
                Some(1)
            } else {
                buttons
                    .iter()
                    .position(|id| Some(*id) == self.active)
                    .map(|i| i + field_count)
            };
            let next = if mods.shift {
                current.map_or(count - 1, |i| (i + count - 1) % count)
            } else {
                current.map_or(0, |i| (i + 1) % count)
            };
            self.active = None;
            if next == 0 {
                name.focus(window, cx);
            } else if next < field_count {
                if let Some(handle) = search {
                    handle.focus(window, cx);
                }
            } else {
                self.active = Some(buttons[next - field_count]);
                self.focus.focus(window, cx);
            }
        } else if in_station && !self.model.station_query().is_empty() {
            match key {
                "up" | "down" => {
                    self.model.move_station(key == "down");
                }
                "escape" => {
                    self.dispatch(Action::ResetStation, window, cx);
                }
                "enter" => {
                    self.model.confirm_station();
                    if let Some((editor, _)) = &self.station {
                        editor.update(cx, |editor, cx| {
                            editor.reset(self.model.station_query());
                            cx.notify();
                        });
                    }
                }
                _ => {
                    return;
                }
            }
        } else if self.focus.is_focused(window)
            && self.active == Some(self.model.page_size_control().spec().mount)
            && matches!(key, "up" | "down" | "home" | "end")
        {
            use bricks_workbench::NumberStep;
            let step = match key {
                "up" => NumberStep::Increment,
                "down" => NumberStep::Decrement,
                "home" => NumberStep::Minimum,
                _ => NumberStep::Maximum,
            };
            if let Some(action) = self.model.page_size_control().action(step) {
                self.dispatch(action, window, cx);
            }
        } else if matches!(key, "left" | "right" | "up" | "down") && self.focus.is_focused(window) {
            let Some((id, action)) = self
                .active
                .and_then(|id| self.model.radio_step(id, matches!(key, "right" | "down")))
            else {
                return;
            };
            self.active = Some(id);
            self.dispatch(action, window, cx);
        } else if key == "s" && (mods.platform || mods.control) {
            self.dispatch(Action::Save, window, cx);
        } else if matches!(key, "enter" | "space") && self.focus.is_focused(window) {
            if let Some(button) = self
                .model
                .groups()
                .into_iter()
                .flat_map(|g| g.controls)
                .find(|b| b.enabled && Some(b.key) == self.active)
                && let Some(action) = button.activation(&self.model)
            {
                self.dispatch(action, window, cx);
            }
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// <summary>按鈕訊息只在目前視窗處理，輸入法合成期間保留編輯器。</summary>
    fn dispatch(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if !self.adapter.is_alive()
            || !self.model.enabled(action)
            || ((self.input.read(cx).composing()
                || self
                    .station
                    .as_ref()
                    .is_some_and(|(s, _)| s.read(cx).composing()))
                && matches!(
                    action,
                    Action::Save
                        | Action::Discard
                        | Action::Station(_)
                        | Action::ResetStation
                        | Action::ResetSearch
                        | Action::PageSize(_)
                ))
        {
            return;
        }
        self.model.dispatch(action);
        if matches!(action, Action::PageSize(_)) {
            self.active = Some(self.model.page_size_control().spec().mount);
            self.focus.focus(window, cx);
        }
        if self.model.prompt.is_some() {
            self.active = None;
            self.focus.focus(window, cx);
        }
        if let Action::Reply(id, accepted) = action
            && let Some(target) = self
                .model
                .take_prompt_target(id, self.focus.is_focused(window))
        {
            let handle = match target {
                PromptTarget::Control(key) => {
                    self.active = Some(key);
                    self.focus.clone()
                }
                PromptTarget::Field => {
                    self.active = None;
                    self.input.read(cx).focus_handle()
                }
            };
            handle.focus(window, cx);
            if self.smoke && handle.is_focused(window) {
                target.trace_probe("gpui", accepted);
            }
        }
        if matches!(action, Action::RemoveFilter(..) | Action::ClearFilters) {
            self.active = bricks_tokens::MountId::from_raw(120);
        }
        let mut query = StyleQuery::text_field();
        query.invalid = self.model.error;
        query.focus_visible = true;
        self.input.update(cx, |editor, cx| {
            editor.style = self.model.theme().query_field(query);
            if matches!(action, Action::Reply(_, true) | Action::ResetSearch) {
                editor.reset(self.model.text());
            }
            cx.notify();
        });
        if let Some((station, _)) = &self.station {
            query.invalid = false;
            station.update(cx, |editor, cx| {
                editor.style = self.model.theme().query_field(query);
                if matches!(
                    action,
                    Action::Station(_) | Action::ResetStation | Action::Reply(_, true)
                ) {
                    editor.reset(self.model.station_query());
                }
                cx.notify();
            });
        }
        cx.notify();
    }
}

impl Render for Demo {
    /// <summary>掛載欄位實體，使用穩定業務識別重建操作。對話期間只建立確認頁。</summary>
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.smoke
            && let Some(event) = self.rows.step(&self.model, self.active, "gpui")
        {
            if matches!(event, RowEvent::Copy(_))
                && self.hint.confirmed().is_some()
                && self.model.test_output()
                && let Ok(keystroke) = gpui::Keystroke::parse("escape")
            {
                self.hint_dismissed = self.row_key(
                    &gpui::KeyDownEvent {
                        keystroke,
                        is_held: false,
                        prefer_character_input: false,
                    },
                    window,
                    cx,
                );
            }
            if matches!(event, RowEvent::Close(_))
                && self.hint_dismissed
                && self.hint.plan() == bricks_components::TooltipPlan::Hidden
                && self.focus.is_focused(window)
                && self.model.detail().is_some_and(|d| d.copy_focus)
            {
                println!("工具提示 gpui 複製按鈕提示位置核對通過，退出後明細保留");
            }
            self.row_event(event, window, cx);
            window.defer(cx, |window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
        } else if self.smoke
            && self.frames == 16
            && let Some(step) = self.page_walk.step(&self.model, "gpui")
        {
            self.active = Some(self.model.page_size_control().spec().mount);
            self.focus.focus(window, cx);
            let key = if step == bricks_workbench::NumberStep::Increment {
                "up"
            } else {
                "down"
            };
            if let Ok(keystroke) = gpui::Keystroke::parse(key) {
                self.key(
                    &gpui::KeyDownEvent {
                        keystroke,
                        is_held: false,
                        prefer_character_input: false,
                    },
                    window,
                    cx,
                );
            }
            window.defer(cx, |window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
        } else if self.smoke {
            self.frames += 1;
            if self.frames == 1 {
                eprintln!("GPUI 進入繪製");
            }
            if let Some(action) = self.model.choice_probe(self.frames as u32) {
                self.dispatch(action, window, cx);
            }
            if matches!(
                (self.frames, self.model.screen),
                (3, Screen::Records) | (5, Screen::Settings)
            ) {
                self.input.update(cx, |editor, cx| {
                    editor.reset(self.model.text());
                    cx.notify();
                });
            }
            if self.frames >= 27
                && let Some(event) = self.walk.step(&self.model)
            {
                self.palette_event(event, window, cx);
            }
            if self.frames == 35 {
                let mode = self.model.theme().appearance.mode;
                self.model.stop_input();
                window.defer(cx, move |window, _| {
                    println!("逐輪繪製完成 35 輪 {mode:?}");
                    window.remove_window();
                });
            } else if self.frames < 35 {
                // 驗證的是逐回合命令與投影，不以顯示器是否持續送出動畫時鐘決定下一步。
                window.defer(cx, |window, cx| {
                    window.refresh();
                    // 每輪繪製後交還該輪的暫存區，不要求顯示硬體呈現影格。
                    window.draw(cx).clear(cx);
                });
            }
        }
        let theme = self.model.theme();
        let tokens = self
            .adapter
            .project_universal(theme, None, StyleQuery::text_field());
        let s = tokens.surface;
        let stamp = self.model.input_stamp();
        let mut root = div()
            .id(if self.model.palette().is_some() {
                "commands"
            } else {
                "workbench"
            })
            .track_focus(&self.focus)
            .on_key_down(cx.listener(move |this, event, w, cx| {
                if stamp == this.model.input_stamp() {
                    this.key(event, w, cx);
                }
            }))
            .flex()
            .flex_col()
            .gap_3()
            .size_full()
            .when(self.station.is_none() || self.model.overlay_open(), |v| {
                v.overflow_y_scroll()
            })
            .p_5()
            .bg(color(s.canvas_background))
            .text_color(color(s.text));
        if let Some(d) = self.model.detail() {
            root = root
                .child("印件明細")
                .child(div().text_2xl().child(d.info.row.title));
            for (k, v) in d.fields() {
                root = root.child(
                    div()
                        .flex()
                        .gap_3()
                        .child(div().w(px(96.)).child(k))
                        .child(v),
                );
            }
            for (label, op, focused) in [
                ("關閉  Esc", RowEvent::Close(d.id), !d.copy_focus),
                (d.copy_label(), RowEvent::Copy(d.id), d.copy_focus),
            ] {
                root = root.child(
                    div()
                        .id(label)
                        .relative()
                        .when(matches!(op, RowEvent::Copy(_)), |b| {
                            b.child(bricks_gpui::tooltip(
                                d.copy_hint(),
                                &self.hint,
                                d.copy_focus,
                                false,
                                s.text,
                                s.canvas_background,
                            ))
                        })
                        .cursor_pointer()
                        .bg(color(s.surface_background))
                        .rounded_md()
                        .p_3()
                        .border_1()
                        .border_color(color(if focused { s.text } else { s.border }))
                        .child(label)
                        .on_click(cx.listener(move |this, _, w, cx| this.row_event(op, w, cx))),
                );
            }
            if self.hint.plan() == bricks_components::TooltipPlan::Inline {
                root = root.child(div().flex_shrink_0().child(d.copy_hint().text));
            }
            return root.child(d.feedback());
        }
        if let Some(panel) = self.model.palette() {
            return root.child(self.palette_view(panel, cx));
        }
        if let Some(prompt) = &self.model.prompt {
            root = root
                .child(div().text_xl().child(prompt.title))
                .child(prompt.message.clone());
            for (label, accept) in [("取消", false), (prompt.accept, true)] {
                let id = prompt.id;
                root = root.child(
                    div()
                        .id(label)
                        .cursor_pointer()
                        .bg(color(s.surface_background))
                        .rounded_md()
                        .p_3()
                        .border_1()
                        .border_color(color(if self.model.prompt_positive(id) == Some(accept) {
                            s.text
                        } else {
                            s.border
                        }))
                        .child(label)
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.dispatch(Action::Reply(id, accept), w, cx);
                        })),
                );
            }
            return root;
        }
        if let Some((station, _)) = &self.station {
            return root.child(self.settings_view(station.clone(), window, cx));
        }
        root = root
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .child(div().text_2xl().flex_1().child(self.model.title()))
                    .child(
                        div()
                            .id("open-commands")
                            .p_2()
                            .cursor_pointer()
                            .rounded_md()
                            .bg(color(s.surface_background))
                            .child(Palette::launcher())
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if stamp == this.model.input_stamp() {
                                    this.palette_event(PaletteInput::Open, w, cx);
                                }
                            })),
                    ),
            )
            .child(self.model.field_label())
            .child(self.input.clone());
        root = root.child(self.model.notice.clone());
        if self.model.screen == Screen::Records {
            root = root.child(bricks_gpui::record_summary(
                &tokens,
                self.model.records.summary(),
            ));
            let page = self.model.page_size_control();
            root = root.child(bricks_gpui::number_stepper(
                &tokens,
                page.spec(),
                self.active == Some(page.spec().mount) && self.focus.is_focused(window),
                cx.listener(
                    move |this, change: &bricks_components::NumberChange, w, cx| {
                        if let Some(action) = page.accept(*change) {
                            this.dispatch(action, w, cx);
                        }
                    },
                ),
            ));
        }
        for group in self.model.groups() {
            let list = self.model.records.view_mode
                == bricks_components::apps::RecordViewMode::List
                && group
                    .controls
                    .iter()
                    .any(|c| matches!(c.action, Action::Toggle(..)));
            let segmented = group.segmented();
            let panel = group.filters();
            let expanded = self.model.filter_panel().expanded;
            let count = group.header_count();
            let mut table = div().flex().flex_col().gap_1().flex_shrink_0();
            let mut heading = div().flex().gap_2().items_center();
            let widths = group
                .controls
                .iter()
                .take(count)
                .map(|h| px(f32::from(h.header_width())))
                .collect::<Vec<_>>();
            let mut row = div()
                .flex()
                .when(!segmented, |v| v.gap_2())
                .when(segmented, |v| v.gap(px(2.)))
                .when(list, |v| v.flex_col())
                .when(!list, |v| v.flex_wrap());
            for (index, c) in group.controls.into_iter().enumerate() {
                let action = c.action;
                let id = c.key;
                if let Some(spec) = c.choice(&self.model) {
                    let change = c.intent(&self.model);
                    let focused = self.focus.is_focused(window) && self.active == Some(id);
                    let click = cx.listener(move |this, _, w, cx| {
                        if let Some(action) =
                            change.and_then(|intent| this.model.resolve_choice(intent))
                        {
                            if let Action::Toggle(k, _) = action
                                && let Some(r) = this.model.row_intent(k)
                            {
                                this.row_event(
                                    RowEvent::Key(r, RowKey::Toggle(w.modifiers().shift)),
                                    w,
                                    cx,
                                );
                                return;
                            }
                            this.active = Some(id);
                            this.focus.focus(w, cx);
                            this.dispatch(action, w, cx);
                        }
                    });
                    if c.chip(&self.model).is_some() {
                        row = row.child(bricks_gpui::filter_chip(theme, c.spec(), focused, click));
                        continue;
                    }
                    if segmented {
                        row = row.child(focused_button(theme, c.spec(), focused, click));
                        continue;
                    }
                    let choice = bricks_gpui::choice(theme, spec, focused, click);
                    let mut item = div()
                        .flex()
                        .when(count > 0, |v| v.flex_col())
                        .gap_1()
                        .child(choice);
                    if let Some(r) = c.row(&self.model) {
                        let b = div()
                            .id(("record-info", r.key as usize))
                            .cursor_pointer()
                            .rounded_md()
                            .p_2()
                            .border_1()
                            .border_color(color(if focused { s.text } else { s.border }))
                            .child("明細")
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.row_event(RowEvent::Key(r, RowKey::Open), w, cx)
                            }));
                        item = item.child(b);
                    }
                    if count > 0 {
                        let mut line = div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(div().flex_shrink_0().w(widths[0]).child(item));
                        for (width, cell) in widths.iter().skip(1).zip(c.cells) {
                            line = line.child(div().flex_shrink_0().w(*width).child(cell));
                        }
                        table = table.child(line);
                    } else {
                        row = row.child(item);
                    }
                    continue;
                }
                let item = focused_button(
                    theme,
                    c.spec(),
                    self.focus.is_focused(window) && Some(id) == self.active,
                    cx.listener(move |this, _, w, cx| {
                        if stamp != this.model.input_stamp() || !this.model.enabled(action) {
                            return;
                        }
                        this.active = Some(id);
                        this.focus.focus(w, cx);
                        this.dispatch(action, w, cx);
                    }),
                );
                if count > 0 {
                    heading = heading.child(div().flex_shrink_0().w(widths[index]).child(item));
                } else {
                    row = row.child(item);
                }
            }
            let row = if count > 0 {
                div()
                    .id("record-grid-scroll")
                    .w_full()
                    .overflow_x_scroll()
                    .child(div().flex().flex_col().gap_2().child(heading).child(table))
                    .into_any_element()
            } else {
                row.into_any_element()
            };
            root = root.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .gap_2()
                    .p_3()
                    .rounded(px(s.radius_px as f32))
                    .bg(color(s.surface_background))
                    .border_1()
                    .border_color(color(s.border))
                    .child(group.title)
                    .when(panel, |block| {
                        let counts = self.model.records.scope_counts();
                        block.when(expanded || counts.hidden > 0, |b| {
                            b.child(bricks_gpui::filter_details(&tokens, counts, expanded))
                        })
                    })
                    .child(row),
            );
        }
        root
    }
}

impl Drop for Demo {
    /// <summary>視窗實體釋放後拒收舊事件，訂閱隨擁有者釋放。</summary>
    fn drop(&mut self) {
        self.adapter.release_window();
    }
}

/// <summary>由平台建立實體與持久文字控制項，共用工作台模型。</summary>
pub fn run(screen: Screen) -> Result<(), Box<dyn std::error::Error>> {
    let (mut host, model) = DesktopWindow::open(screen)?;
    let adapter = GpuiAdapter::try_new(host.id())?;
    let input_lease = host.track_subscription()?;
    let search_lease = host.track_subscription()?;
    let station_lease = if screen == Screen::Settings {
        Some(host.track_subscription()?)
    } else {
        None
    };
    let smoke = std::env::args().any(|s| s == "--smoke");
    if smoke {
        eprintln!("GPUI 建立應用");
    }
    gpui_platform::application().run(move |cx: &mut App| {
        if smoke {
            eprintln!("GPUI 開始開窗");
        }
        let mut pending = Some(host);
        cx.on_window_closed(move |cx, _| {
            if cx.windows().is_empty()
                && let Some(mut owner) = pending.take()
            {
                owner.begin_close();
                // 視窗移出清單後還要等待同一回合的實體及訂閱析構，然後才判斷清理結果。
                cx.defer(move |cx| {
                    let outcome = owner
                        .confirm_removed(WindowRemoval::RemovedFromRegistry)
                        .and_then(|()| owner.finish(smoke));
                    if let Err(error) = outcome {
                        eprintln!("GPUI 關閉失敗 {} {:?}", error.code, owner.progress());
                    }
                    cx.quit();
                });
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(760.), px(720.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                if smoke {
                    eprintln!("GPUI 視窗已建立");
                }
                let input = cx.new(|cx| {
                    Editor::new(
                        model.text(),
                        model.theme().query_field(StyleQuery {
                            focus_visible: true,
                            ..StyleQuery::text_field()
                        }),
                        cx,
                    )
                });
                cx.new(|cx: &mut Context<Demo>| {
                    let sub = cx.subscribe(&input, move |this, _, value: &Edit, cx| {
                        let _keep = &input_lease;
                        this.model.edit(&value.0);
                        cx.notify();
                    });
                    let station = if let Some(lease) = station_lease {
                        let editor = cx.new(|cx| {
                            Editor::new(
                                "",
                                model.theme().query_field(StyleQuery {
                                    focus_visible: true,
                                    ..StyleQuery::text_field()
                                }),
                                cx,
                            )
                        });
                        let sub = cx.subscribe(&editor, move |this, _, value: &Edit, cx| {
                            let _keep = &lease;
                            this.model.search_station(&value.0);
                            cx.notify();
                        });
                        Some((editor, sub))
                    } else {
                        None
                    };
                    let search = cx.new(|cx| {
                        Editor::new("", model.theme().query_field(StyleQuery::text_field()), cx)
                    });
                    let sub_search = cx.subscribe(&search, move |this, _, value: &Edit, cx| {
                        let _keep = &search_lease;
                        if let Some(p) = this.model.palette() {
                            this.model.palette_query(p.stamp(), &value.0);
                            cx.notify();
                        }
                    });
                    let focus = cx.focus_handle();
                    focus.focus(window, cx);
                    Demo {
                        focus,
                        active: None,
                        station,
                        model,
                        adapter,
                        input,
                        _subscription: sub,
                        smoke,
                        frames: 0,
                        walk: Default::default(),
                        rows: Default::default(),
                        page_walk: Default::default(),
                        hint: Default::default(),
                        hint_dismissed: false,
                        search,
                        _search_subscription: sub_search,
                        origin: None,
                    }
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    Ok(())
}
