//! 從套件公開入口建立驗證欄。鍵盤、組字與剪貼簿只使用本機測試資料。
use super::{
    Styles,
    bricks::{
        EditError, OtpState,
        behavior::OtpPattern,
        tokens::{BricksError, IdAllocator},
    },
};

/// <summary>同一組規格可供應用自行繪製，或交由兩個原生框架接收輸入。</summary>
pub(super) fn check(_styles: Styles<'_>, ids: &mut IdAllocator) -> Result<(), BricksError> {
    let mut state = OtpState::<5>::new(ids.next_id()?, OtpPattern::Numeric)?;
    let edit = state
        .editor()
        .unwrap()
        .edit(|s| {
            s.paste("73-920");
        })
        .unwrap();
    assert!(state.update(edit).unwrap());
    let sent = state.submit().unwrap();
    assert_eq!(sent.expose(), b"73920");
    state.resend().unwrap();
    assert_eq!(
        state.resolve(sent.stamp.propose(true)),
        Err(EditError::Stale)
    );
    #[cfg(feature = "egui")]
    immediate(_styles, OtpState::new(ids.next_id()?, OtpPattern::Numeric)?);
    #[cfg(feature = "iced")]
    messages(
        _styles,
        OtpState::new(ids.next_id()?, OtpPattern::Numeric)?,
        OtpState::new(ids.next_id()?, OtpPattern::Numeric)?,
    );
    println!("分格驗證碼、窄欄及舊回覆拒收檢查通過");
    Ok(())
}

/// <summary>一個輔助節點代表五格，只有已提交的文字可以填值。換發時清除焦點及組字。</summary>
#[cfg(feature = "egui")]
fn immediate(styles: Styles<'_>, mut state: OtpState<5>) {
    use bricks_egui::{
        egui::{self, Event, ImeEvent, Key, Modifiers, accesskit::Role},
        otp_input,
    };
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let draw = |state: &mut OtpState<5>, events| {
        let mut result = None;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(132., 250.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    result = Some(otp_input(ui, styles, "Code", state));
                });
            },
        );
        let (response, change) = result.unwrap();
        if let Some(change) = change {
            state.update(change).unwrap();
        }
        let tree = output.platform_output.accesskit_update.unwrap();
        let mut nodes = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == Role::PasswordInput);
        let (_, node) = nodes.next().expect("驗證欄缺少輔助節點");
        assert!(node.value().is_none() && nodes.next().is_none());
        assert!(!node.description().unwrap().contains("73920"));
        assert_eq!(response.rect.height(), 106.);
        response
    };
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    draw(&mut state, vec![]).request_focus();
    draw(&mut state, vec![Event::Paste("73-920".into())]);
    assert!(state.slots().is_complete());
    draw(&mut state, vec![key(Key::ArrowLeft), key(Key::Delete)]);
    assert_eq!(state.slots().slot_char(3), None);
    draw(
        &mut state,
        vec![
            Event::Ime(ImeEvent::Preedit("2".into())),
            key(Key::Backspace),
        ],
    );
    assert_eq!(state.slots().filled_count(), 4);
    draw(&mut state, vec![Event::Ime(ImeEvent::Commit("8".into()))]);
    assert_eq!(state.slots().slot_char(3), Some('8'));
    draw(&mut state, vec![Event::Ime(ImeEvent::Preedit("7".into()))]);
    state.resend().unwrap();
    let field = draw(&mut state, vec![Event::Ime(ImeEvent::Commit("7".into()))]);
    assert!(!field.has_focus());
    assert_eq!(state.slots().filled_count(), 0);
    let pos = field.rect.min + egui::vec2(16., 70.);
    let click = |pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    draw(&mut state, vec![Event::PointerMoved(pos), click(true)]);
    draw(&mut state, vec![click(false)]);
    draw(&mut state, vec![Event::Text("4".into())]);
    assert_eq!(state.slots().slot_char(3), Some('4'));
    state.set_enabled(false).unwrap();
    draw(&mut state, vec![Event::Paste("12345".into())]);
    assert_eq!(state.slots().filled_count(), 0);
}

/// <summary>在同一份檢視先連按再交付訊息，並確認重繪、折行和剪貼簿沒有改變鍵盤歸屬。</summary>
#[cfg(feature = "iced")]
fn messages(styles: Styles<'_>, mut state: OtpState<5>, mut fresh: OtpState<5>) {
    use bricks_iced::{
        iced::{
            Event, Font, Pixels, Rectangle, Renderer, Size, Theme,
            advanced::{
                Clipboard, Layout, Shell, clipboard, input_method, layout, mouse, renderer,
                widget::Tree,
            },
            keyboard::{
                self, Key, Location, Modifiers,
                key::{Code, Named, Physical},
            },
        },
        otp_input,
    };
    struct Sample;
    impl Clipboard for Sample {
        /// <summary>測試只讀模擬資料。</summary>
        fn read(&self, _: clipboard::Kind) -> Option<String> {
            Some("73-920".into())
        }
        /// <summary>驗證欄不得主動寫入剪貼簿。</summary>
        fn write(&mut self, _: clipboard::Kind, _: String) {
            panic!("意外寫入剪貼簿");
        }
    }
    let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
    let mut tree = Tree::empty();
    let mut draw = |state: &mut OtpState<5>, index: usize, events: Vec<Event>| {
        let view = Rectangle::with_size(Size::new(116., 224.));
        let mut ui = otp_input(styles, "Code", state, |change| change);
        tree.diff(&ui);
        let node = ui.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, view.size()),
        );
        let layout = Layout::new(&node);
        let grid = layout.children().nth(1).unwrap();
        assert_eq!(grid.bounds().height, 106.);
        let point = grid.children().nth(index).unwrap().bounds().center();
        let cursor = mouse::Cursor::Available(point);
        let mut out = vec![];
        for event in events {
            ui.as_widget_mut().update(
                &mut tree,
                &event,
                layout,
                cursor,
                &renderer,
                &mut Sample,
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
            state.update(change).unwrap();
        }
    };
    let key = |key: Key, text: Option<&str>, modifiers| {
        Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: Physical::Code(Code::KeyV),
            location: Location::Standard,
            modifiers,
            text: text.map(Into::into),
            repeat: false,
        })
    };
    let press = || Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let digit = |n: &str| key(Key::Character(n.into()), Some(n), Modifiers::empty());
    let paste = || key(Key::Character("v".into()), None, Modifiers::COMMAND);
    draw(&mut state, 3, vec![press(), digit("5"), digit("6")]);
    assert_eq!(state.slots().slot_char(3), Some('5'));
    assert_eq!(state.slots().slot_char(4), Some('6'));
    draw(&mut state, 3, vec![paste()]);
    assert!(state.slots().is_complete());
    draw(
        &mut state,
        3,
        vec![
            key(Key::Named(Named::ArrowLeft), None, Modifiers::empty()),
            Event::InputMethod(input_method::Event::Preedit("2".into(), None)),
            digit("9"),
            Event::InputMethod(input_method::Event::Commit("8".into())),
        ],
    );
    assert_eq!(state.slots().slot_char(3), Some('8'));
    assert_eq!(state.slots().slot_char(4), Some('0'));
    state.resend().unwrap();
    draw(&mut state, 3, vec![paste(), digit("9")]);
    assert_eq!(state.slots().filled_count(), 0);
    draw(
        &mut state,
        0,
        vec![
            press(),
            Event::Window(bricks_iced::iced::window::Event::Unfocused),
            paste(),
        ],
    );
    assert_eq!(state.slots().filled_count(), 0);
    draw(&mut state, 0, vec![press()]);
    draw(&mut fresh, 0, vec![paste()]);
    assert_eq!(fresh.slots().filled_count(), 0);
    state.set_enabled(false).unwrap();
    draw(&mut state, 0, vec![press(), paste()]);
    assert_eq!(state.slots().filled_count(), 0);
}
