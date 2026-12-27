//! 使用兩個原生框架的實際編輯器和事件管線驗證同一份搜尋狀態。
use super::{
    Styles,
    bricks::{
        ComboboxAction as Action, ComboboxPage, ComboboxState, EditError,
        behavior::ComboboxOption,
        tokens::{BricksError, IdAllocator},
    },
};

const ROWS: [ComboboxOption<'static>; 3] = [
    ComboboxOption {
        id: 3,
        label: "北站",
        secondary: "河東",
        enabled: true,
    },
    ComboboxOption {
        id: 4,
        label: "北站",
        secondary: "山城",
        enabled: false,
    },
    ComboboxOption {
        id: 8,
        label: "北站",
        secondary: "港區",
        enabled: true,
    },
];

/// <summary>兩個宿主都只經由再次匯出的型別取得搜尋狀態與回覆憑據。</summary>
pub(super) fn check(_styles: Styles<'_>, ids: &mut IdAllocator) -> Result<(), BricksError> {
    // 只引用同一個元件套件即可使用可空值及受控交付。業務鍵與顯示名稱各自保存。
    use super::bricks::{ComboboxCatalog, ControlledCombobox};
    let generations = [ids.next_id()?; 3];
    let catalog = ComboboxCatalog::new(ids.next_id()?, &ROWS, &generations, &[0, 1, 2])?;
    let mut controlled = ControlledCombobox::<&str>::new(ids.next_id()?, catalog, None)?;
    controlled
        .update(controlled.field().stamp().propose(Action::Input("港")))
        .unwrap();
    let choice = controlled
        .update(controlled.field().stamp().propose(Action::Choose(8)))
        .unwrap()
        .unwrap();
    assert!(controlled.value().is_none());
    assert!(controlled.accept(choice).unwrap());
    let frozen = controlled.freeze(true).unwrap();
    assert_eq!(controlled.deliver(frozen), Ok(catalog.identity(8)));
    let mut state = ComboboxState::<String>::remote(ids.next_id()?, 3)?;
    let mut rows = ROWS;
    state
        .update(state.stamp().propose(Action::Input("北".into())), &rows)
        .unwrap();
    let old = state.request().unwrap().0;
    state
        .update(state.stamp().propose(Action::Input("港".into())), &rows)
        .unwrap();
    let current = state.request().unwrap().0;
    // CMB-05、CMB-06。有效頁、拒絕和重試共用同一套版次，錯頁不會留下可點的舊候選。
    let mut scratch = [0; 3];
    assert_eq!(
        state.resolve_page(current.propose(Some(ROWS)), &mut rows, &mut scratch),
        Ok(ComboboxPage::Ready)
    );
    assert_eq!(
        state.resolve(old.propose([ROWS[0]; 3]), &mut rows),
        Err(EditError::Stale)
    );
    assert_eq!(rows, ROWS);
    state
        .update(state.stamp().propose(Action::Input("港".into())), &rows)
        .unwrap();
    let bad = state.request().unwrap().0;
    assert_eq!(
        state.resolve_page(bad.propose(Some([ROWS[0]; 3])), &mut rows, &mut scratch),
        Ok(ComboboxPage::DuplicateKey)
    );
    assert_eq!(rows, ROWS);
    assert!(!state.visible(&rows[0]));
    state
        .update(state.stamp().propose(Action::Open), &rows)
        .unwrap();
    let retry = state.request().unwrap().0;
    assert_ne!(retry, bad);
    assert_eq!(
        state.resolve_page(retry.propose(None), &mut rows, &mut scratch),
        Ok(ComboboxPage::Failed)
    );
    #[cfg(feature = "egui")]
    immediate(
        _styles,
        ComboboxState::new(ids.next_id()?, 3)?,
        ComboboxState::remote(ids.next_id()?, 3)?,
    );
    #[cfg(feature = "iced")]
    messages(
        _styles,
        ComboboxState::new(ids.next_id()?, 3)?,
        ComboboxState::remote(ids.next_id()?, 3)?,
    );
    #[cfg(any(feature = "egui", feature = "iced"))]
    super::search_scroll::check(_styles, ids)?;
    Ok(())
}

/// <summary>組字時不把預編輯當查詢，換色保留鍵盤焦點，退出鍵和確認鍵只處理候選。</summary>
#[cfg(feature = "egui")]
fn immediate(
    styles: Styles<'_>,
    mut state: ComboboxState<String>,
    mut remote: ComboboxState<String>,
) {
    use bricks_egui::{
        combobox,
        egui::{self, Context, Event, ImeEvent, Key, Modifiers, RawInput, accesskit::Role},
    };
    let ctx = Context::default();
    ctx.enable_accesskit();
    let first = std::cell::Cell::new(None);
    let entries = std::cell::Cell::new(ROWS);
    let draw = |state: &mut ComboboxState<String>, events| {
        let mut response = None;
        let mut style = styles;
        if state.expanded() {
            style.appearance.mode = super::bricks::tokens::ThemeMode::Dark;
        }
        let result = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    response = Some(combobox(
                        ui,
                        style,
                        "站點",
                        "北站 河東",
                        state,
                        &entries.get(),
                    ));
                });
            },
        );
        let tree = result.platform_output.accesskit_update.unwrap();
        first.set(tree.nodes.iter().find_map(|(_, node)| {
            if node.role() != Role::ListBoxOption || node.label() != Some("北站  河東") {
                return None;
            }
            let b = node.bounds()?;
            Some(egui::pos2(
                ((b.x0 + b.x1) / 2.) as f32,
                ((b.y0 + b.y1) / 2.) as f32,
            ))
        }));
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.role() == Role::EditableComboBox)
        );
        let (field, action) = response.unwrap();
        if let Some(change) = action {
            state.update(change, &entries.get()).unwrap();
        }
        field
    };
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    draw(&mut state, vec![]).request_focus();
    draw(
        &mut state,
        vec![
            Event::Ime(ImeEvent::Enabled),
            Event::Ime(ImeEvent::Preedit("bei".into())),
            key(Key::Enter),
        ],
    );
    assert_eq!(state.query(), "");
    assert!(!state.expanded());
    draw(&mut state, vec![Event::Ime(ImeEvent::Commit("北".into()))]);
    assert_eq!(state.query(), "北");
    assert!(draw(&mut state, vec![]).has_focus());
    for expected in [3, 8] {
        draw(&mut state, vec![key(Key::ArrowDown)]);
        assert_eq!(state.active_key(), Some(expected));
    }
    draw(&mut state, vec![key(Key::Escape)]);
    assert_eq!((state.query(), state.confirmed()), ("", 3));
    draw(&mut state, vec![Event::Paste("港".into())]);
    draw(&mut state, vec![key(Key::ArrowDown)]);
    draw(&mut state, vec![key(Key::Enter)]);
    assert_eq!((state.query(), state.confirmed()), ("", 8));
    draw(&mut state, vec![key(Key::ArrowDown)]);
    draw(&mut state, vec![]);
    draw(&mut state, vec![]);
    let pos = first.get().expect("展開後應有第一個同名選項");
    draw(&mut state, vec![Event::PointerMoved(pos)]);
    let click = |pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    draw(&mut state, vec![click(true)]);
    entries.set([ROWS[2], ROWS[1], ROWS[0]]);
    draw(&mut state, vec![click(false)]);
    assert!(state.expanded(), "清單重排不能繼承原本的按壓");
    entries.set(ROWS);
    draw(&mut state, vec![Event::PointerMoved(pos)]);
    // 不同版本的同鍵同位置也不能承接先前的按壓。
    draw(&mut state, vec![click(true)]);
    state
        .update(state.stamp().propose(Action::Input(String::new())), &ROWS)
        .unwrap();
    draw(&mut state, vec![click(false)]);
    assert!(state.expanded());
    assert_eq!(state.confirmed(), 8);
    draw(&mut state, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        draw(
            &mut state,
            vec![Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    assert_eq!(state.confirmed(), 3);
    assert!(!state.expanded());
    state.set_enabled(false).unwrap();
    assert!(!draw(&mut state, vec![Event::Text("河".into())]).enabled());
    assert!(state.query().is_empty());
    let mut previous = ROWS;
    draw(&mut remote, vec![]).request_focus();
    draw(&mut remote, vec![Event::Paste("北".into())]);
    let failed = remote.request().unwrap().0;
    remote
        .resolve_page(failed.propose(None), &mut previous, &mut [])
        .unwrap();
    draw(&mut remote, vec![key(Key::ArrowDown)]);
    assert_eq!(remote.page(), ComboboxPage::Failed);
    draw(&mut remote, vec![key(Key::Enter)]);
    assert_ne!(remote.request().unwrap().0, failed);
    assert_eq!((remote.confirmed(), remote.query()), (3, "北"));
}

/// <summary>保留輸入框的原生樹並重建檢視。用真實佈局座標點擊，重播組字、方向鍵與視窗失焦。</summary>
#[cfg(feature = "iced")]
fn messages(
    styles: Styles<'_>,
    mut state: ComboboxState<String>,
    mut remote: ComboboxState<String>,
) {
    use bricks_iced::{
        combobox,
        iced::{
            self, Event, Font, Pixels, Rectangle, Renderer, Size, Theme,
            advanced::{
                Layout, Shell, clipboard, input_method, layout, mouse, renderer, widget::Tree,
            },
            keyboard::{
                self, Key, Location, Modifiers,
                key::{Code, Named, Physical},
            },
        },
    };
    let view = Rectangle::with_size(Size::new(300., 350.));
    let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
    let mut tree = Tree::empty();
    let candidate = std::cell::Cell::new(None);
    let entries = std::cell::Cell::new(ROWS);
    let mut send = |state: &mut ComboboxState<String>, event, point| {
        let mut ui = combobox(
            styles,
            "站點",
            "北站 河東",
            state,
            &entries.get(),
            |change| change,
        );
        tree.diff(&ui);
        let node = ui.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, view.size()),
        );
        let layout = Layout::new(&node);
        candidate.set(
            layout
                .children()
                .nth(1)
                .and_then(|body| body.children().nth(1))
                .and_then(|list| list.children().next())
                .and_then(|items| items.children().next())
                .map(|row| row.bounds().center()),
        );
        let cursor = mouse::Cursor::Available(point);
        let mut out = vec![];
        ui.as_widget_mut().update(
            &mut tree,
            &event,
            layout,
            cursor,
            &renderer,
            &mut clipboard::Null,
            &mut Shell::new(&mut out),
            &view,
        );
        ui.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Light,
            &renderer::Style::default(),
            layout,
            cursor,
            &view,
        );
        assert!(out.len() <= 1);
        for action in out {
            state.update(action, &entries.get()).unwrap();
        }
    };
    let p = iced::Point::new(26., 42.);
    let key = |key, code| {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(key),
            modified_key: Key::Named(key),
            physical_key: Physical::Code(code),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: None,
            repeat: false,
        })
    };
    let down = || key(Named::ArrowDown, Code::ArrowDown);
    let press = || Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let release = || Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    send(&mut state, press(), p);
    send(&mut state, release(), p);
    assert!(state.expanded());
    send(
        &mut state,
        Event::InputMethod(input_method::Event::Preedit("bei".into(), None)),
        p,
    );
    send(&mut state, down(), p);
    assert_eq!((state.active_key(), state.query()), (None, ""));
    send(
        &mut state,
        Event::InputMethod(input_method::Event::Commit("北".into())),
        p,
    );
    assert_eq!(state.query(), "北");
    for expected in [3, 8] {
        send(&mut state, down(), p);
        assert_eq!(state.active_key(), Some(expected));
    }
    send(&mut state, key(Named::Escape, Code::Escape), p);
    assert_eq!((state.query(), state.confirmed()), ("", 3));
    send(&mut state, press(), p);
    send(&mut state, release(), p);
    send(&mut state, key(Named::ArrowUp, Code::ArrowUp), p);
    send(&mut state, key(Named::Enter, Code::Enter), p);
    assert_eq!(state.confirmed(), 8);
    send(
        &mut state,
        Event::InputMethod(input_method::Event::Commit("港".into())),
        p,
    );
    send(&mut state, Event::Window(iced::window::Event::Unfocused), p);
    assert!(!state.expanded());
    assert_eq!(state.query(), "港");
    assert!(!state.can_submit());
    send(&mut state, Event::Window(iced::window::Event::Focused), p);
    send(&mut state, key(Named::Escape, Code::Escape), p);
    send(&mut state, press(), p);
    send(&mut state, release(), p);
    let first = candidate.get().expect("缺少第一筆候選");
    send(&mut state, press(), first);
    entries.set([ROWS[2], ROWS[1], ROWS[0]]);
    send(&mut state, release(), first);
    assert!(state.expanded(), "按下後清單重排不得誤收另一個同名站點");
    entries.set(ROWS);
    send(&mut state, press(), first);
    send(&mut state, release(), first);
    assert_eq!(state.confirmed(), 3);
    assert!(!state.expanded());
    state.set_enabled(false).unwrap();
    send(&mut state, press(), p);
    send(&mut state, release(), p);
    assert!(!state.expanded());
    let mut previous = ROWS;
    send(&mut remote, press(), p);
    send(&mut remote, release(), p);
    let failed = remote.request().unwrap().0;
    remote
        .resolve_page(failed.propose(None), &mut previous, &mut [])
        .unwrap();
    send(&mut remote, down(), p);
    assert_eq!(remote.page(), ComboboxPage::Failed);
    send(&mut remote, key(Named::Enter, Code::Enter), p);
    assert_ne!(remote.request().unwrap().0, failed);
    assert_eq!(remote.confirmed(), 3);
}
