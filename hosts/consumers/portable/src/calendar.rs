//! 以兩個原生宿主的實際排版、輸入管線重播相同日期規則。
use super::{
    Styles,
    bricks::{
        CalendarAction as Action, DateRangeState, DateState, EditError,
        behavior::{CalendarEngine, CalendarMode, CivilDate},
        tokens::{BricksError, IdAllocator},
    },
};

/// <summary>星期二停用，兩端合法但中間經過星期二的區間也要拒絕。</summary>
pub(super) fn check(_styles: Styles<'_>, ids: &mut IdAllocator) -> Result<(), BricksError> {
    let leap = CivilDate::new(2024, 2, 29)?;
    let mut single = CalendarEngine::new(CalendarMode::Single, leap);
    single.disabled_weekday_mask = 1 << 5;
    let start = CivilDate::new(2026, 12, 24)?;
    let mut range = CalendarEngine::new(CalendarMode::Range, start);
    range.exclude_disabled_in_range = true;
    range.disabled_weekday_mask = 1 << 2;
    range.min_range_days = Some(1);
    range.select(start)?;
    range.select(start.add_days(4))?;
    let mut state = DateRangeState::new(ids.next_id()?, range)?;
    let mut editor = state.editor();
    assert!(
        !state
            .update(editor.act(Action::Pick(start.add_days(4))).unwrap())
            .unwrap()
    );
    assert_eq!(
        editor.act(Action::Pick(start.add_days(6))).unwrap_err(),
        EditError::Invalid
    );
    assert!(!state.update(editor.act(Action::Cancel).unwrap()).unwrap());
    assert_eq!(state.confirmed(), Some((start, start.add_days(4))));
    let field = DateState::new(ids.next_id()?, single)?;
    assert_eq!(field.focused(), leap);
    #[cfg(feature = "egui")]
    immediate(
        _styles,
        DateState::new(ids.next_id()?, single)?,
        DateRangeState::new(ids.next_id()?, range)?,
    );
    #[cfg(feature = "iced")]
    messages(_styles, field, state);
    println!("單日與區間月曆、禁選日和跨月取消檢查通過");
    Ok(())
}

/// <summary>先用鍵盤挑選閏年後的有效日期，再用指標驗證區間。位置從標準 246 點寬月曆量取。</summary>
#[cfg(feature = "egui")]
fn immediate(styles: Styles<'_>, mut single: DateState, mut range: DateRangeState) {
    use bricks_egui::{
        date_picker, date_range_picker,
        egui::{self, Event, Key, Modifiers},
    };
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let draw = |single: &mut DateState, range: &mut DateRangeState, events| {
        let mut responses = None;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(262., 660.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let (s, changes) = date_picker(ui, styles, "Date", single);
                    for change in changes {
                        single.update(change).unwrap();
                    }
                    let (r, changes) = date_range_picker(ui, styles, "Stay", range);
                    for change in changes {
                        range.update(change).unwrap();
                    }
                    responses = Some((s, r));
                });
            },
        );
        let nodes = output.platform_output.accesskit_update.unwrap().nodes;
        assert_eq!(
            nodes
                .iter()
                .filter(|(_, n)| n.role() == egui::accesskit::Role::DateInput)
                .count(),
            2
        );
        responses.unwrap()
    };
    let key = |key, modifiers| Event::Key {
        key,
        modifiers,
        physical_key: None,
        pressed: true,
        repeat: false,
    };
    let (date, stay) = draw(&mut single, &mut range, vec![]);
    assert_eq!(stay.rect.width(), 246.);
    date.request_focus();
    draw(&mut single, &mut range, vec![]);
    draw(
        &mut single,
        &mut range,
        vec![
            key(Key::PageDown, Modifiers::SHIFT),
            key(Key::Enter, Modifiers::NONE),
        ],
    );
    assert_eq!(
        single.confirmed().unwrap().0,
        CivilDate::new(2025, 2, 27).unwrap()
    );
    draw(
        &mut single,
        &mut range,
        vec![
            // 上一次確認必須先放開，否則即時模式會把第二次按下識別為按住重複。
            Event::Key {
                key: Key::Enter,
                modifiers: Modifiers::NONE,
                physical_key: None,
                pressed: false,
                repeat: false,
            },
            key(Key::ArrowRight, Modifiers::NONE),
            key(Key::Enter, Modifiers::NONE),
        ],
    );
    assert_eq!(single.focused(), CivilDate::new(2025, 3, 1).unwrap());
    assert_eq!(
        single.confirmed().unwrap().0,
        CivilDate::new(2025, 3, 1).unwrap()
    );
    let click = |single: &mut DateState, range: &mut DateRangeState, x, y| {
        let pos = stay.rect.min + egui::vec2(x, y);
        let press = |pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        draw(single, range, vec![Event::PointerMoved(pos), press(true)]);
        draw(single, range, vec![press(false)]);
    };
    let original = range.confirmed();
    click(&mut single, &mut range, 33., 253.);
    assert_eq!(range.pending(), Some(CivilDate::new(2026, 12, 28).unwrap()));
    click(&mut single, &mut range, 93., 253.);
    assert_eq!(range.confirmed(), original);
    assert!(range.pending().is_some());
    draw(
        &mut single,
        &mut range,
        vec![key(Key::PageDown, Modifiers::NONE)],
    );
    assert_eq!(range.focused().month, 1);
    draw(
        &mut single,
        &mut range,
        vec![key(Key::Escape, Modifiers::NONE)],
    );
    assert_eq!(range.confirmed(), original);
    assert_eq!(range.pending(), None);
    assert_eq!(range.focused().month, 12);
    click(&mut single, &mut range, 123., 218.);
    click(&mut single, &mut range, 153., 218.);
    assert_eq!(range.confirmed().unwrap().1.day, 25);
    // 一次觸控點按可能在同一輪輸入送達按下與放開，不能依賴跨幀的按下座標。
    let pos = stay.rect.min + egui::vec2(183., 218.);
    let pointer = |pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    draw(
        &mut single,
        &mut range,
        vec![Event::PointerMoved(pos), pointer(true), pointer(false)],
    );
    assert_eq!(range.pending(), Some(CivilDate::new(2026, 12, 26).unwrap()));
    // 按住期間撤銷草稿，再放開原按鈕，不能重新開始選取。
    draw(&mut single, &mut range, vec![pointer(true)]);
    let cancel = range.editor().act(Action::Cancel).unwrap();
    range.update(cancel).unwrap();
    draw(&mut single, &mut range, vec![pointer(false)]);
    assert_eq!(range.pending(), None);
    assert_eq!(range.confirmed().unwrap().1.day, 25);
}

/// <summary>同一輪連續按鍵和不同輪指標事件。測試按住時改版、換月、指標取消及停用。</summary>
#[cfg(feature = "iced")]
fn messages(styles: Styles<'_>, mut single: DateState, mut range: DateRangeState) {
    use bricks_iced::{
        date_picker, date_range_picker,
        iced::{
            Event, Font, Pixels, Rectangle, Renderer, Size, Theme,
            advanced::{Layout, Shell, clipboard, layout, mouse, renderer, widget::Tree},
            keyboard::{
                self, Key, Location, Modifiers,
                key::{Code, Named, Physical},
            },
        },
    };
    let mut tree = Tree::empty();
    let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
    let mut draw = |single: &mut DateState,
                    range: &mut DateRangeState,
                    is_range: bool,
                    x,
                    y,
                    events: Vec<Event>| {
        let view = Rectangle::with_size(Size::new(246., 350.));
        let mut ui = if is_range {
            date_range_picker(styles, "Stay", range, |c| c)
        } else {
            date_picker(styles, "Date", single, |c| c)
        };
        tree.diff(&ui);
        let node = ui.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, view.size()),
        );
        let layout = Layout::new(&node);
        let card = layout.children().nth(1).unwrap().bounds();
        assert_eq!(card.size(), Size::new(246., 288.));
        let cursor =
            mouse::Cursor::Available(card.position() + bricks_iced::iced::Vector::new(x, y));
        let mut out = vec![];
        for event in events {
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
        }
        ui.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Light,
            &renderer::Style::default(),
            layout,
            cursor,
            &view,
        );
        for change in out {
            if is_range {
                range.update(change).unwrap();
            } else {
                single.update(change).unwrap();
            }
        }
    };
    let press = || Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let release = || Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    let key = |name, modifiers| {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(name),
            modified_key: Key::Named(name),
            physical_key: Physical::Code(Code::Enter),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        })
    };
    let normal = |name| key(name, Modifiers::empty());
    draw(
        &mut single,
        &mut range,
        false,
        4.,
        5.,
        vec![
            press(),
            release(),
            key(Named::PageDown, Modifiers::SHIFT),
            normal(Named::Enter),
        ],
    );
    assert_eq!(
        single.confirmed().unwrap().0,
        CivilDate::new(2025, 2, 27).unwrap()
    );
    draw(
        &mut single,
        &mut range,
        false,
        4.,
        5.,
        vec![normal(Named::ArrowRight), normal(Named::Enter)],
    );
    assert_eq!(
        single.confirmed().unwrap().0,
        CivilDate::new(2025, 3, 1).unwrap()
    );
    let original = range.confirmed();
    draw(
        &mut single,
        &mut range,
        true,
        33.,
        253.,
        vec![press(), release()],
    );
    assert_eq!(range.pending(), Some(CivilDate::new(2026, 12, 28).unwrap()));
    draw(
        &mut single,
        &mut range,
        true,
        93.,
        253.,
        vec![press(), release()],
    );
    assert_eq!(range.confirmed(), original);
    draw(
        &mut single,
        &mut range,
        true,
        153.,
        218.,
        vec![press(), normal(Named::PageDown)],
    );
    draw(&mut single, &mut range, true, 153., 218., vec![release()]);
    assert_eq!(range.focused().month, 1);
    assert!(range.pending().is_some());
    draw(
        &mut single,
        &mut range,
        true,
        4.,
        4.,
        vec![normal(Named::Escape)],
    );
    assert_eq!(range.confirmed(), original);
    assert_eq!(range.pending(), None);
    draw(&mut single, &mut range, true, 123., 218., vec![press()]);
    range.reset(range.editor().calendar()).unwrap();
    draw(&mut single, &mut range, true, 123., 218., vec![release()]);
    assert_eq!(range.pending(), None);
    draw(
        &mut single,
        &mut range,
        true,
        123.,
        218.,
        vec![press(), release()],
    );
    draw(
        &mut single,
        &mut range,
        true,
        153.,
        218.,
        vec![press(), release()],
    );
    assert_eq!(range.confirmed().unwrap().1.day, 25);
    range.set_enabled(false).unwrap();
    draw(
        &mut single,
        &mut range,
        true,
        123.,
        218.,
        vec![press(), release()],
    );
    assert_eq!(range.pending(), None);
}
