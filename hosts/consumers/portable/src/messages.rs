//! 使用真正的 iced 佈局、繪製與訊息管線，測試不依賴桌面環境。
use super::{
    Panel, Styles,
    bricks::{ChoiceChange, tokens::ActionId},
};
use bricks_iced::{badge, button, iced, switch};
use iced::{
    Element, Event, Font, Pixels, Rectangle, Renderer, Size, Theme,
    advanced::{Layout, Shell, clipboard, layout, mouse, renderer, widget::Tree},
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Message {
    Save(ActionId),
    Notify(ChoiceChange),
    #[cfg(feature = "forms")]
    Option(usize),
    #[cfg(feature = "forms")]
    Size(i32),
    #[cfg(feature = "forms")]
    Text(String),
}

/// <summary>直接向控制項中央送入一次完整的主按鍵點擊。</summary>
fn click(element: Element<'_, Message>) -> Vec<Message> {
    interact(element, Action::Center)
}

#[derive(PartialEq)]
enum Action {
    Center,
    #[cfg(feature = "forms")]
    LastRadio,
    #[cfg(feature = "forms")]
    Type,
    #[cfg(feature = "forms")]
    Open,
}

/// <summary>維持同一棵原生元件樹與排版，先送入點擊，再處理文字或彈層輸入。</summary>
fn interact<M>(mut element: Element<'_, M>, action: Action) -> Vec<M> {
    let mut tree = Tree::new(&element);
    let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
    let view = Rectangle::with_size(Size::new(320., 100.));
    let node = element.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, view.size()),
    );
    let layout = Layout::new(&node);
    let point = match action {
        Action::Center => layout.bounds().center(),
        #[cfg(feature = "forms")]
        Action::LastRadio => iced::Point::new(8., layout.bounds().height - 9.),
        #[cfg(feature = "forms")]
        _ => layout.bounds().center(),
    };
    let cursor = mouse::Cursor::Available(point);
    let mut out = Vec::new();
    for event in [
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        element.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(event),
            layout,
            cursor,
            &renderer,
            &mut clipboard::Null,
            &mut Shell::new(&mut out),
            &view,
        );
    }
    #[cfg(feature = "forms")]
    if action == Action::Type {
        use iced::keyboard::{self, Key, Location, Modifiers};
        let event = Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character("中".into()),
            modified_key: Key::Character("中".into()),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyA),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: Some("中".into()),
            repeat: false,
        });
        element.as_widget_mut().update(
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
    #[cfg(feature = "forms")]
    if action == Action::Open
        && let Some(mut overlay) =
            element
                .as_widget_mut()
                .overlay(&mut tree, layout, &renderer, &view, iced::Vector::ZERO)
    {
        let size = Size::new(320., 320.);
        let node = overlay.as_overlay_mut().layout(&renderer, size);
        let position = iced::Point::new(12., node.bounds().y + node.bounds().height * 0.75);
        let menu_cursor = mouse::Cursor::Available(position);
        for event in [
            mouse::Event::CursorMoved { position },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            overlay.as_overlay_mut().update(
                &Event::Mouse(event),
                Layout::new(&node),
                menu_cursor,
                &renderer,
                &mut clipboard::Null,
                &mut Shell::new(&mut out),
            );
        }
    }
    element.as_widget().draw(
        &tree,
        &mut renderer,
        &Theme::Light,
        &renderer::Style::default(),
        layout,
        cursor,
        &view,
    );
    out
}

/// <summary>只有已啟用的控制項產生訊息，數量徽章不攔截命令。</summary>
pub(super) fn check(styles: Styles<'_>, mut panel: Panel<'_>) {
    let save = |spec| click(button(styles, spec, Message::Save).into());
    let notify = |spec| click(switch(styles, spec, Message::Notify).into());
    assert_eq!(save(panel.save), [Message::Save(panel.save.action)]);
    assert!(
        matches!(&notify(panel.notify)[..], [Message::Notify(c)] if !c.desired && c.mount == panel.notify.mount)
    );
    assert!(click(badge(styles, panel.status)).is_empty());
    panel.save.busy = true;
    panel.notify.disabled = true;
    assert!(save(panel.save).is_empty());
    assert!(notify(panel.notify).is_empty());
    println!("iced 原生佈局、繪製與訊息驗證通過");
}

/// <summary>檢查實際元件送出的訊息。清單直接點選第二個同名項目，無效輸入不應交付。</summary>
#[cfg(feature = "forms")]
pub(super) fn check_form(styles: Styles<'_>, mut form: super::forms::Form) {
    use bricks_iced::{checkbox, radio_group, select, slider, text_field};
    let check = |spec| click(checkbox(styles, spec, Message::Notify).into());
    assert!(
        matches!(&check(form.check)[..],[Message::Notify(c)] if c.desired && c.mount==form.check.mount)
    );
    let radio = |spec| {
        interact(
            radio_group(styles, spec, Message::Option),
            Action::LastRadio,
        )
    };
    assert_eq!(radio(form.radio), [Message::Option(1)]);
    let scale = |spec| click(slider(styles, spec, Message::Size));
    assert_eq!(scale(form.slider), [Message::Size(6)]);
    let text = |spec| {
        interact(
            text_field(styles, spec, "", Message::Text).into(),
            Action::Type,
        )
    };
    assert_eq!(text(form.field), [Message::Text("中".into())]);
    let menu = |spec| interact(select(styles, spec, Message::Option), Action::Open);
    assert_eq!(menu(form.select), [Message::Option(1)]);
    form.check.disabled = true;
    form.radio.selected_index = usize::MAX;
    form.slider.step = 0;
    form.field.readonly = true;
    let mut disabled = form.select.spec();
    disabled.disabled = true;
    assert!(
        check(form.check).is_empty()
            && radio(form.radio).is_empty()
            && scale(form.slider).is_empty()
            && text(form.field).is_empty()
    );
    let options = disabled
        .bind(form.select.labels(), form.select.selected())
        .expect("既有索引應能停用");
    assert!(menu(options).is_empty());
}

/// <summary>透過真正的文字編輯器收取輸入，回填同一份 Content。失焦只清除顯示權，不改寫草稿。</summary>
#[cfg(feature = "forms")]
pub(super) fn check_editors(styles: Styles<'_>, mut form: super::forms::Form) {
    use super::bricks::PasswordText;
    use bricks_iced::{password, password_window, textarea};
    use iced::{widget::text_editor, window};
    let mut content = text_editor::Content::with_text("line one\nline two");
    let edit = |input, content: &text_editor::Content| {
        interact(textarea(styles, input, content, |a| a).into(), Action::Type)
    };
    for action in edit(form.notes, &content) {
        content.perform(action);
    }
    let full = content.text();
    assert!(full.contains('中') && full.contains('\n'));
    assert!(!form.notes.accepts_text(&full));
    form.notes.rows = 1;
    let _ = textarea(styles, form.notes, &content, |a| a);
    assert_eq!(content.text(), full);
    form.notes.disabled = true;
    assert!(edit(form.notes, &content).is_empty());

    let draft = PasswordText::new(String::new());
    let write = |input| {
        interact(
            password(styles, input, &draft, |text| text).into(),
            Action::Type,
        )
    };
    let changes = write(form.password);
    assert!(matches!(&changes[..], [text] if text.expose() == "中"));
    assert!(!format!("{changes:?}").contains('中'));
    form.password.revealed = true;
    password_window(&mut form.password, &window::Event::Unfocused);
    password_window(&mut form.password, &window::Event::Focused);
    assert!(!form.password.revealed);
    form.password.disabled = true;
    assert!(write(form.password).is_empty());
}
