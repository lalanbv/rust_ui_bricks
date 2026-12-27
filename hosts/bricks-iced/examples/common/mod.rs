mod detail;
mod palette;
mod settings;
use bricks_adapters::iced::IcedAdapter;
use bricks_iced::{BricksStyle, color};
use bricks_tokens::MountId;
use bricks_workbench::{
    Action, DesktopWindow, InputStamp, PromptTarget, Screen, WindowLease, WindowRemoval, Workbench,
};
use bricks_workbench::{CopyResult, RecordWalk, RowEvent, RowKey};
use bricks_workbench::{Palette, PaletteInput, PaletteWalk};
use iced::{
    Element, Fill, Subscription, Task, Theme,
    keyboard::{self, Key, key::Named},
    widget::{Column, button, column, container, row, scrollable, text, text_input},
};
use std::sync::Arc;

#[derive(Debug, Clone)]
enum Input {
    Row(RowEvent),
    Palette(PaletteInput),
    Edit(String),
    Station(String),
    ConfirmStation,
    Press(Action),
    Page(Option<Action>),
    Choose(Option<bricks_workbench::ChoiceIntent>),
    Key(Key, keyboard::Modifiers),
}

#[derive(Debug, Clone)]
enum Message {
    Input(InputStamp, Input),
    Frame,
    Shift(bool),
    FieldFocused(bool, bool),
    Close,
    Detached,
}

type State = Result<View, bricks_tokens::BricksError>;

/// <summary>隨訂閱和狀態持有同一憑據，框架若仍保留串流則不會提前結案。</summary>
#[derive(Clone, Debug)]
struct KeyStream(Arc<WindowLease>);

impl std::hash::Hash for KeyStream {
    /// <summary>同一個輸入串流重建時維持相同識別，不同視窗的憑據各自獨立。</summary>
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::ptr::hash(Arc::as_ptr(&self.0), state);
    }
}

struct View {
    keys: KeyStream,
    app: Workbench,
    adapter: IcedAdapter,
    focus: Option<MountId>,
    station_focus: bool,
    smoke: bool,
    frames: u32,
    walk: PaletteWalk,
    rows: RecordWalk,
    page_walk: bricks_workbench::PageSizeWalk,
    hint: bricks_iced::TooltipHandle,
    hint_dismissed: bool,
    hint_wait: u8,
    shift: bool,
}

impl View {
    /// <summary>所有輸入和驗證劇本走同一入口，先核對業務票，再移動邏輯或原生焦點。</summary>
    fn dispatch(&mut self, action: Action) -> Task<Message> {
        if !self.app.enabled(action) {
            return Task::none();
        }
        self.app.dispatch(action);
        if matches!(action, Action::PageSize(_)) {
            self.station_focus = false;
            self.focus = Some(self.app.page_size_control().spec().mount);
            return iced::widget::operation::focus("button-group");
        }
        if matches!(action, Action::RemoveFilter(..) | Action::ClearFilters) {
            self.focus = MountId::from_raw(120);
        }
        if let Action::Reply(id, accepted) = action
            && let Some(target) = self.app.take_prompt_target(id, true)
        {
            self.station_focus = false;
            self.focus = match target {
                PromptTarget::Control(key) => Some(key),
                PromptTarget::Field => None,
            };
            if self.smoke {
                if self.focus.is_some() {
                    target.trace_probe("iced", accepted);
                } else {
                    return iced::widget::operation::focus("main-field").chain(
                        iced::widget::operation::is_focused("main-field")
                            .map(move |focused| Message::FieldFocused(accepted, focused)),
                    );
                }
            }
            return iced::widget::operation::focus(if self.focus.is_some() {
                "button-group"
            } else {
                "main-field"
            });
        }
        Task::none()
    }

    /// <summary>只在數值欄持有焦點時接管上下鍵與兩個端點鍵。</summary>
    fn page_key(&self, key: &Key) -> Option<Action> {
        use bricks_workbench::NumberStep;
        let page = self.app.page_size_control();
        if self.focus != Some(page.spec().mount) {
            return None;
        }
        page.action(match key {
            Key::Named(Named::ArrowUp) => NumberStep::Increment,
            Key::Named(Named::ArrowDown) => NumberStep::Decrement,
            Key::Named(Named::Home) => NumberStep::Minimum,
            Key::Named(Named::End) => NumberStep::Maximum,
            _ => return None,
        })
    }

    /// <summary>自動檢查與標題列關窗走相同的停收與退出路徑。</summary>
    fn close(&mut self) -> Task<Message> {
        self.app.stop_input();
        self.adapter.close_window();
        // 先卸載文字編輯器，讓系統把待確認文字交給仍存活的視窗，再由下一幀完成退出。
        iced::widget::operation::focus("button-group")
    }
}

/// <summary>鍵盤焦點使用穩定掛載。模態確認期間不投影可操作的背景。</summary>
fn update(state: &mut State, message: Message) -> Task<Message> {
    let Ok(state) = state else {
        // 停用了框架自動退出，初始化失敗的錯誤畫面也需接受關窗請求。
        if matches!(message, Message::Close) {
            return iced::exit();
        }
        return Task::none();
    };
    if !state.app.accepts_input() {
        return match message {
            Message::Detached | Message::Close => iced::exit(),
            _ => Task::none(),
        };
    }
    let input = match message {
        Message::Close => return state.close(),
        Message::Detached => return Task::none(),
        Message::FieldFocused(accepted, focused) => {
            if focused && state.focus.is_none() && state.app.prompt.is_none() && state.smoke {
                PromptTarget::Field.trace_probe("iced", accepted);
            }
            return Task::none();
        }
        Message::Shift(held) => {
            state.shift = held;
            return Task::none();
        }
        Message::Frame => {
            // 繪製時鐘可能先於實際覆蓋層。必須完成文字繪製並經過一次退出後的重排，才繼續原有劇本。
            if state
                .app
                .detail()
                .is_some_and(|d| d.copy_focus && d.result.is_none())
            {
                if !state.hint_dismissed {
                    if state.hint.confirmed().is_some()
                        && state
                            .row_key(&Key::Named(Named::Escape), keyboard::Modifiers::default())
                            .is_none()
                    {
                        state.hint_dismissed = true;
                    } else {
                        // 只在驗證劇本中等待繪製。若宿主一直無法呈現提示，立即以缺失的證據結案。
                        state.hint_wait += 1;
                        if state.hint_wait >= 12 {
                            eprintln!("iced 複製按鈕的工具提示未能完成繪製與退出");
                            return state.close();
                        }
                    }
                    return Task::none();
                }
                if state.hint.plan() == bricks_components::TooltipPlan::Hidden
                    && state.app.test_output()
                {
                    println!("工具提示 iced 複製按鈕提示位置核對通過，退出後明細保留");
                }
            }
            if let Some(event) = state.rows.step(&state.app, state.focus, "iced") {
                return state.row_event(event);
            }
            if state.frames == 16
                && let Some(step) = state.page_walk.step(&state.app, "iced")
            {
                state.focus = Some(state.app.page_size_control().spec().mount);
                let key = if step == bricks_workbench::NumberStep::Increment {
                    Named::ArrowUp
                } else {
                    Named::ArrowDown
                };
                return state
                    .page_key(&Key::Named(key))
                    .map_or_else(Task::none, |action| state.dispatch(action));
            }
            state.frames += 1;
            if let Some(action) = state.app.choice_probe(state.frames) {
                return state.dispatch(action);
            }
            if state.frames >= 27
                && let Some(event) = state.walk.step(&state.app)
            {
                return state.palette_event(event);
            }
            if state.frames == 35 {
                println!(
                    "視窗繪製完成 {} 幀 {:?}",
                    state.frames,
                    state.app.theme().appearance.mode
                );
                return state.close();
            }
            return Task::none();
        }
        Message::Input(stamp, input) if stamp == state.app.input_stamp() => input,
        Message::Input(..) => return Task::none(),
    };
    if state.app.prompt.is_some()
        && !matches!(input, Input::Press(Action::Reply(..)) | Input::Key(..))
    {
        return Task::none();
    }
    if state.app.palette().is_some() && !matches!(input, Input::Palette(_)) {
        return Task::none();
    }
    if state.app.detail().is_some() && !matches!(input, Input::Row(_) | Input::Key(..)) {
        return Task::none();
    }
    match input {
        Input::Row(e) => return state.row_event(e),
        Input::Palette(event) => return state.palette_event(event),
        Input::Edit(value) => {
            state.focus = None;
            state.station_focus = false;
            state.app.edit(&value);
        }
        Input::Station(value) => {
            state.focus = None;
            state.station_focus = true;
            state.app.search_station(&value);
        }
        Input::ConfirmStation => {
            state.app.confirm_station();
        }
        Input::Choose(change) => {
            if let Some(change) = change
                && let Some(action) = state.app.resolve_choice(change)
            {
                if let Action::Toggle(k, _) = action
                    && let Some(row) = state.app.row_intent(k)
                {
                    return state.row_event(RowEvent::Key(row, RowKey::Toggle(state.shift)));
                }
                state.focus = Some(change.change.mount);
                state.app.dispatch(action);
            }
        }
        Input::Press(action) => return state.dispatch(action),
        Input::Page(action) => return action.map_or_else(Task::none, |a| state.dispatch(a)),
        Input::Key(key, mods) => {
            if let Some(id) = state.app.prompt.as_ref().map(|p| p.id) {
                match key {
                    Key::Named(Named::Tab) => {
                        state.app.prompt_tab(id);
                    }
                    Key::Named(Named::Escape) => return state.dispatch(Action::Reply(id, false)),
                    Key::Named(Named::Enter | Named::Space) => {
                        if let Some(answer) = state.app.prompt_positive(id) {
                            return state.dispatch(Action::Reply(id, answer));
                        }
                    }
                    _ => {}
                }
                return Task::none();
            }
            if let Some(op) = state.row_key(&key, mods) {
                return state.row_event(op);
            }
            if state.app.detail().is_some() {
                return Task::none();
            }
            if state.app.screen == Screen::Records {
                if matches!(&key,Key::Character(c) if c.as_str()=="/")
                    && !mods.command()
                    && !mods.alt()
                    && !mods.control()
                {
                    state.focus = None;
                    return iced::widget::operation::focus("main-field")
                        .chain(iced::widget::operation::select_all("main-field"));
                }
                if key == Key::Named(Named::Escape) && state.focus.is_none() {
                    state.app.dispatch(Action::ResetSearch);
                    return Task::none();
                }
            }
            if palette::shortcut(&key, mods) {
                return state.palette_event(PaletteInput::Open);
            }
            if let Some(action) = state.page_key(&key) {
                return state.dispatch(action);
            }
            let enabled: Vec<_> = state
                .app
                .groups()
                .into_iter()
                .flat_map(|g| g.controls)
                .filter(|c| c.tab_stop(&state.app) || c.row(&state.app).is_some())
                .collect();
            let current = enabled.iter().position(|c| Some(c.key) == state.focus);
            match key {
                Key::Named(Named::Tab) => {
                    if state.app.screen == Screen::Settings {
                        let to_station = if mods.shift() {
                            current == Some(0)
                        } else {
                            current.is_none() && !state.station_focus
                        };
                        if to_station {
                            state.focus = None;
                            state.station_focus = true;
                            return iced::widget::operation::focus("station-field");
                        }
                        if state.station_focus && mods.shift() {
                            state.station_focus = false;
                            return iced::widget::operation::focus("main-field");
                        }
                    }
                    state.station_focus = false;
                    let page = state.app.page_size_control().spec();
                    if page.operable() {
                        if state.focus == Some(page.mount) {
                            state.focus = if mods.shift() {
                                None
                            } else {
                                enabled.first().map(|c| c.key)
                            };
                            return iced::widget::operation::focus(if state.focus.is_none() {
                                "main-field"
                            } else {
                                "button-group"
                            });
                        }
                        if (state.focus.is_none() && !mods.shift())
                            || (current == Some(0) && mods.shift())
                        {
                            state.focus = Some(page.mount);
                            return iced::widget::operation::focus("button-group");
                        }
                    }
                    let next = if mods.shift() {
                        current.map_or(enabled.len().checked_sub(1), |i| i.checked_sub(1))
                    } else {
                        Some(current.map_or(0, |i| i + 1))
                    };
                    state.focus = next.and_then(|i| enabled.get(i)).map(|c| c.key);
                    if state.focus.is_none() {
                        return iced::widget::operation::focus("main-field");
                    }
                    return iced::widget::operation::focus("button-group");
                }
                Key::Named(
                    Named::ArrowUp | Named::ArrowDown | Named::ArrowLeft | Named::ArrowRight,
                ) if state.focus.is_some() => {
                    let forward = matches!(key, Key::Named(Named::ArrowDown | Named::ArrowRight));
                    if let Some((id, action)) =
                        state.focus.and_then(|id| state.app.radio_step(id, forward))
                    {
                        state.focus = Some(id);
                        state.app.dispatch(action);
                    }
                }
                Key::Named(Named::ArrowUp | Named::ArrowDown) if state.station_focus => {
                    state.app.move_station(key == Key::Named(Named::ArrowDown));
                }
                Key::Named(Named::Escape) if state.station_focus => {
                    state.app.dispatch(Action::ResetStation);
                }
                Key::Named(Named::Enter | Named::Space) => {
                    if let Some(i) = current
                        && let Some(action) = enabled[i].activation(&state.app)
                    {
                        return state.dispatch(action);
                    }
                }
                Key::Character(ref c) if mods.command() && c.as_str() == "s" => {
                    state.app.dispatch(Action::Save);
                }
                _ => {}
            }
        }
    }
    Task::none()
}

/// <summary>背景只接收快捷鍵和未由編輯器處理的按鍵。面板僅接收自己的導覽鍵。</summary>
fn subscription(state: &State) -> Subscription<Message> {
    let close = iced::window::close_requests().map(|_| Message::Close);
    let Ok(state) = state else {
        return close;
    };
    if !state.app.accepts_input() {
        return Subscription::batch([close, iced::window::frames().map(|_| Message::Detached)]);
    }
    // 文字欄位可能先刪掉最後一字。退格是否返回以按下當下的查詢判斷，
    // 不能借用更新後的空字串在同一鍵又切頁。
    let palette = state
        .app
        .palette()
        .map(|p| (p.stamp(), p.spec().query.is_empty()));
    let shift = iced::event::listen_with(|event, _, _| match event {
        iced::Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) => {
            Some(Message::Shift(mods.shift()))
        }
        iced::Event::Window(iced::window::Event::Unfocused) => Some(Message::Shift(false)),
        _ => None,
    });
    let keys = iced::event::listen_with(|event, status, _| {
        if let iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat: false,
            ..
        }) = event
        {
            return Some((key, modifiers, status));
        }
        None
    });
    let keys = keys
        .with((state.keys.clone(), state.app.input_stamp(), palette))
        .filter_map(|((_, stamp, panel), (key, mods, status))| {
            if let Some((generation, empty)) = panel {
                let k = palette::navigate(&key, mods, empty)?;
                return Some(Message::Input(
                    stamp,
                    Input::Palette(PaletteInput::Key(generation, k)),
                ));
            }
            (status == iced::event::Status::Ignored || palette::shortcut(&key, mods))
                .then_some(Message::Input(stamp, Input::Key(key, mods)))
        });
    let keys = Subscription::batch([keys, shift]);
    if state.smoke {
        return Subscription::batch([keys, close, iced::window::frames().map(|_| Message::Frame)]);
    }
    Subscription::batch([keys, close])
}

/// <summary>重建檢視只借用目前快照與文字，操作仍由核心裁決。</summary>
fn view(state: &State) -> Element<'_, Message> {
    let state = match state {
        Ok(state) => state,
        Err(e) => {
            return text(format!("無法開啟本機資料（{}）", e.code)).into();
        }
    };
    if !state.app.accepts_input() {
        return iced::widget::space().into();
    }
    let stamp = state.app.input_stamp();
    content(state).map(move |input| Message::Input(stamp, input))
}

/// <summary>整個子樹只採用一份輸入世代，離場後排隊的文字也不會套用。</summary>
fn content(state: &View) -> Element<'_, Input> {
    let app = &state.app;
    let style = BricksStyle::new(&state.adapter, app.theme(), None);
    let surface = style.tokens.surface;
    let card = style.card();
    if let Some(d) = app.detail() {
        return detail::page(d, &state.hint);
    }
    if let Some(panel) = app.palette() {
        return palette::content(panel);
    }
    if let Some(prompt) = &app.prompt {
        let positive = app.prompt_positive(prompt.id) == Some(true);
        let dialog = column![
            text(prompt.title).size(24),
            text(&prompt.message),
            row![
                button(if positive { "取消" } else { "→ 取消" })
                    .on_press(Input::Press(Action::Reply(prompt.id, false))),
                button(text(format!(
                    "{}{}",
                    if positive { "→ " } else { "" },
                    prompt.accept
                )))
                .on_press(Input::Press(Action::Reply(prompt.id, true))),
            ]
            .spacing(10)
        ]
        .spacing(18);
        return container(container(dialog).padding(24).style(move |_| card))
            .center(Fill)
            .into();
    }
    if app.screen == Screen::Settings {
        return settings::view(state);
    }
    let field = text_input(app.field_label(), app.text())
        .id("main-field")
        .on_input(Input::Edit)
        .padding(12)
        .style(style.field(app.error));
    let header = row![
        container(text(app.title()).size(26)).width(Fill),
        button(text(Palette::launcher())).on_press(Input::Palette(PaletteInput::Open))
    ];
    let mut body = column![header, text(app.field_label()), field].spacing(12);
    if !app.notice.is_empty() {
        body = body.push(text(&app.notice));
    }
    let page = app.page_size_control();
    body = body
        .push(style.record_summary(app.records.summary()))
        .push(style.number_stepper(
            page.spec(),
            state.focus == Some(page.spec().mount),
            |change| Input::Page(page.accept(change)),
        ));
    for group in app.groups() {
        let segments = group.segmented();
        let count = group.header_count();
        let panel = group.filters();
        let mut content = Column::new().spacing(8).push(text(group.title).size(16));
        if panel {
            let counts = app.records.scope_counts();
            let expanded = app.filter_panel().expanded;
            if expanded || counts.hidden > 0 {
                content = content.push(style.filter_details(counts, expanded));
            }
        }
        if count > 0 {
            let (headers, rows) = group.controls.split_at(count);
            let widths = headers.iter().map(|h| h.header_width()).collect::<Vec<_>>();
            let mut cells = Vec::with_capacity(rows.len() + 1);
            cells.push(
                headers
                    .iter()
                    .map(|c| {
                        let look = style.button(c.spec(), Some(c.key) == state.focus);
                        button(text(c.label.clone()))
                            .padding([9, 12])
                            .width(Fill)
                            .on_press_maybe(c.enabled.then_some(Input::Press(c.action)))
                            .style(look)
                            .into()
                    })
                    .collect::<Vec<Element<'static, Input>>>(),
            );
            for c in rows {
                if let Some(spec) = c.choice(app) {
                    let choice = bricks_iced::choice(
                        spec,
                        Some(c.key) == state.focus,
                        Input::Choose(c.intent(app)),
                    );
                    let focused = Some(c.key) == state.focus;
                    let mut line = vec![if let Some(r) = c.row(app) {
                        detail::entry(choice, r, focused, true)
                    } else {
                        choice
                    }];
                    line.extend(c.cells.iter().map(|&v| Element::from(text(v))));
                    cells.push(line);
                }
            }
            content = content.push(bricks_iced::data_table(&widths, cells));
            body = body.push(
                container(content)
                    .width(Fill)
                    .padding(surface.pad_px)
                    .style(move |_| card),
            );
            continue;
        }
        let mut buttons = row![].spacing(if segments { 2 } else { 8 });
        for c in group.controls {
            let chip = c.chip(app).is_some();
            if segments || chip {
                let base = style.button(c.spec(), Some(c.key) == state.focus);
                let look = move |theme: &Theme, status| {
                    let mut style = base(theme, status);
                    if chip {
                        style.border.radius = 20.into();
                    }
                    style
                };
                let event = Input::Choose(c.intent(app));
                buttons = buttons.push(
                    button(text(c.label))
                        .padding([9, 16])
                        .style(look)
                        .on_press_maybe(c.enabled.then_some(event)),
                );
                continue;
            }
            if let Some(spec) = c.choice(app) {
                let choice = bricks_iced::choice(
                    spec,
                    Some(c.key) == state.focus,
                    Input::Choose(c.intent(app)),
                );
                let choice = if let Some(r) = c.row(app) {
                    detail::entry(choice, r, Some(c.key) == state.focus, false)
                } else {
                    choice
                };
                if matches!(c.action, Action::Toggle(..))
                    && app.records.view_mode == bricks_components::apps::RecordViewMode::List
                {
                    content = content.push(choice);
                } else {
                    buttons = buttons.push(choice);
                }
                continue;
            }
            let look = style.button(c.spec(), Some(c.key) == state.focus);
            let control = button(text(c.label))
                .padding([10, 14])
                .on_press_maybe(c.enabled.then_some(Input::Press(c.action)))
                .style(look);
            if matches!(c.action, Action::Toggle(..))
                && app.records.view_mode == bricks_components::apps::RecordViewMode::List
            {
                content = content.push(control.width(Fill));
            } else {
                buttons = buttons.push(control);
            }
        }
        content = content.push(buttons.wrap());
        body = body.push(
            container(content)
                .width(Fill)
                .padding(surface.pad_px)
                .style(move |_| card),
        );
    }
    container(scrollable(body.padding(22).width(Fill)))
        .width(Fill)
        .height(Fill)
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(color(surface.canvas_background))),
            text_color: Some(color(surface.text)),
            ..Default::default()
        })
        .into()
}

/// <summary>建立單一視窗，資料讀取失敗直接回傳診斷。</summary>
pub fn run(screen: Screen) -> Result<(), Box<dyn std::error::Error>> {
    let title = match screen {
        Screen::Settings => "設定中心",
        Screen::Records => "紀錄瀏覽器",
    };
    let (mut host, model) = DesktopWindow::open(screen)?;
    let adapter = IcedAdapter::try_new(host.id())?;
    let lease = KeyStream(Arc::new(host.track_subscription()?));
    // 框架的建立者可以被重複呼叫，單一宿主不能將工作台再交給另一個視窗。
    let initial = std::sync::Mutex::new(Some((model, lease)));
    let smoke = std::env::args().any(|arg| arg == "--smoke");
    let init = move || {
        let (app, keys) = initial
            .lock()
            .map_err(|_| bricks_tokens::BricksError::host_failure("iced.init"))?
            .take()
            .ok_or_else(|| bricks_tokens::BricksError::stale("iced.init_reused"))?;
        Ok(View {
            app,
            keys,
            adapter,
            focus: None,
            station_focus: false,
            smoke,
            frames: 0,
            walk: Default::default(),
            rows: Default::default(),
            page_walk: Default::default(),
            hint: Default::default(),
            hint_dismissed: false,
            hint_wait: 0,
            shift: false,
        })
    };
    iced::application(init, update, view)
        .title(title)
        .subscription(subscription)
        .theme(|state: &State| {
            if state
                .as_ref()
                .is_ok_and(|s| s.app.theme().appearance.mode == bricks_tokens::ThemeMode::Dark)
            {
                Theme::Dark
            } else {
                Theme::Light
            }
        })
        .exit_on_close_request(false)
        .window_size((760., 720.))
        .centered()
        .run()?;
    host.confirm_removed(WindowRemoval::EventLoopReturned)?;
    host.finish(smoke)?;
    Ok(())
}
