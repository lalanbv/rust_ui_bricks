//! 使用原生輸入框與可捲動候選列，在同一個檢視中處理方向鍵、取消和失焦。
use super::{Component, Interaction, Styles, Theme, color, input_style, widget};
use bricks_components::{
    ComboboxAction as Action, ComboboxPage, ComboboxState, EditStamp, Proposal,
    behavior::ComboboxOption, tokens::MountId,
};
use iced::{
    Element, Event, Length, Rectangle, Renderer, Size,
    advanced::{
        Clipboard, Layout, Shell, Widget, input_method, layout, mouse, renderer, text,
        widget::{
            Id, Operation, Tree,
            operation::{Scrollable, scrollable::AbsoluteOffset},
            tree,
        },
    },
    keyboard::{self, Key, key::Named},
};

type Change = Proposal<Action<String>>;

/// <summary>使用原生輸入框，篩選結果在下方展開。回呼固定攜帶繪製時的掛載與查詢版次。</summary>
pub fn combobox<'a, Message: Clone + 'a>(
    styles: Styles<'_>,
    label: &'a str,
    summary: &str,
    state: &ComboboxState<String>,
    rows: &[ComboboxOption<'_>],
    send: impl Fn(Change) -> Message + 'a,
) -> Element<'a, Message> {
    let spec = state.spec(label, summary);
    let stamp = state.stamp();
    let paint = spec.style(
        styles,
        Interaction {
            disabled: !state.enabled(),
            focus_visible: true,
            ..Default::default()
        },
    );
    let palette = styles.scope.palette(styles.appearance.mode);
    let input = widget::text_input(if spec.unresolved { label } else { summary }, state.query())
        .id(format!("bricks.combobox.{:?}", spec.mount))
        .padding(9)
        .on_input_maybe(
            state
                .enabled()
                .then_some(move |text| stamp.propose(Action::Input(text))),
        )
        .style(input_style(paint));
    // 第一個子元件固定是原生輸入框。候選變化不重建它的選取範圍與焦點。
    let mut body = widget::column![input].spacing(4);
    let mut keys = Vec::new();
    let mut cursor = None;
    if state.expanded() {
        // 候選的順序或可用性改變時，不得讓舊按壓落在另一個同名選項上。
        let mut options = widget::Column::new().spacing(3);
        for item in rows.iter().filter(|row| state.visible(row)) {
            let active = state.active_key() == Some(item.id);
            if active && item.enabled {
                cursor = Some(keys.len());
            }
            let selected = state.active_key().is_none() && Some(item.id) == state.confirmed_key();
            let title = format!("{}  {}", item.label, item.secondary);
            let enabled = item.enabled;
            let selected_fill = color(palette.accent);
            let bg = color(palette.surface);
            let ink = color(if enabled { palette.text } else { palette.sub });
            let mark = color(palette.on_accent);
            let candidate = widget::button(widget::text(title))
                .width(Length::Fill)
                .padding(8)
                .style(move |theme, status| {
                    let mut style = widget::button::secondary(theme, status);
                    let highlighted = enabled
                        && (active
                            || (selected && !matches!(status, widget::button::Status::Disabled))
                            || matches!(
                                status,
                                widget::button::Status::Hovered | widget::button::Status::Pressed
                            ));
                    style.background = Some(if highlighted { selected_fill } else { bg }.into());
                    style.text_color = if highlighted { mark } else { ink };
                    style.border.radius = 8.0.into();
                    style
                })
                .on_press_maybe(enabled.then_some(stamp.propose(Action::Choose(item.id))));
            options = options.push(candidate);
            keys.push((item.id, item.enabled));
        }
        if keys.is_empty() {
            options = options.push(widget::text(state.page().message()).color(color(palette.sub)));
            if state.page().retryable() {
                options = options.push(
                    widget::button(widget::text("重試")).on_press(stamp.propose(Action::Open)),
                );
            }
        }
        body = body.push(
            widget::scrollable(options)
                .height(Length::Shrink)
                .width(Length::Fill),
        );
    }
    let picker = SearchField {
        child: body.into(),
        cursor,
        keys: keys.into(),
        stamp,
        enabled: state.enabled(),
        open: state.expanded(),
        page: state.page(),
        unresolved: spec.unresolved,
    };
    widget::column![
        widget::text(label).color(color(palette.text)),
        Element::new(picker).map(send)
    ]
    .spacing(5)
    .into()
}

type Rows = std::sync::Arc<[(u64, bool)]>;

struct SearchField<'a> {
    child: Element<'a, Change>,
    cursor: Option<usize>,
    keys: Rows,
    stamp: EditStamp,
    enabled: bool,
    open: bool,
    page: ComboboxPage,
    unresolved: bool,
}

struct InputState {
    keys: Rows,
    mount: MountId,
    composing: bool,
    revealed: Option<(EditStamp, Rectangle, Size)>,
}

/// <summary>活動列相對於清單內容的位置。只在搜尋框的子樹中執行，避免移動外層頁面。</summary>
struct Reveal(Rectangle);

impl Operation for Reveal {
    /// <summary>沿著搜尋框進入原生捲動區。</summary>
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }

    /// <summary>以原生位移及實測換行高度計算最小移動量。超高列先顯示開頭。</summary>
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        view: Rectangle,
        content: Rectangle,
        offset: iced::Vector,
        state: &mut dyn Scrollable,
    ) {
        let top = self.0.y;
        let earliest = top - (view.height - self.0.height).max(0.);
        let target = offset
            .y
            .clamp(earliest, top)
            .clamp(0., (content.height - view.height).max(0.));
        if target != offset.y {
            state.scroll_to(AbsoluteOffset {
                x: None,
                y: Some(target),
            });
        }
    }
}

impl Widget<Change, Theme, Renderer> for SearchField<'_> {
    /// <summary>只有同一種欄位可以重用原生樹。</summary>
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<InputState>()
    }

    /// <summary>從首次掛載保存組字與來源識別。</summary>
    fn state(&self) -> tree::State {
        tree::State::new(InputState {
            keys: self.keys.clone(),
            mount: self.stamp.mount(),
            composing: false,
            revealed: None,
        })
    }

    /// <summary>將整個欄位內容交給框架維護。</summary>
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    /// <summary>掛載改變時捨棄舊輸入法與游標，普通重繪只更新必要的子樹。</summary>
    fn diff(&self, tree: &mut Tree) {
        if tree.state.downcast_ref::<InputState>().mount != self.stamp.mount() {
            tree.state = self.state();
            tree.children = self.children();
        } else {
            let stored = tree.state.downcast_mut::<InputState>();
            if stored.keys != self.keys {
                // 僅重建候選區。輸入框仍是第一個子樹，保留游標與組字。
                tree.children[0].children.truncate(1);
                stored.keys = self.keys.clone();
                stored.revealed = None;
            }
            tree.children[0].diff(&self.child);
        }
    }

    /// <summary>沿用原生欄位的尺寸偏好。</summary>
    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }

    /// <summary>保留宿主傳入的寬度限制，限制結果區高度。</summary>
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child = self.child.as_widget_mut();
        let body = &mut tree.children[0];
        let node = child.layout(body, renderer, &limits.max_height(240.));
        // 候選索引已排除搜尋隱藏列，保留停用列所佔的實際高度。
        let target = self.cursor.and_then(|i| {
            let list = node.children().get(1)?;
            let row = list.children().first()?.children().get(i)?;
            Some((self.stamp, row.bounds(), list.size()))
        });
        let stored = tree.state.downcast_mut::<InputState>();
        if stored.revealed != target {
            stored.revealed = target;
            if let Some((_, row, _)) = target {
                child.operate(body, Layout::new(&node), renderer, &mut Reveal(row));
            }
        }
        node
    }

    /// <summary>繼續讓框架執行定位、聚焦及文字選取操作。</summary>
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        op: &mut dyn Operation,
    ) {
        self.child
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, op);
    }

    /// <summary>只在輸入框有焦點且未組字時仲裁搜尋鍵。失焦保留草稿，退出鍵還原確認值。</summary>
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Change>,
        viewport: &Rectangle,
    ) {
        type Input = widget::text_input::State<<Renderer as text::Renderer>::Paragraph>;
        let state = tree.state.downcast_mut::<InputState>();
        let body = &mut tree.children[0];
        let focused = body.children[0].state.downcast_ref::<Input>().is_focused();
        if !self.enabled || !focused {
            state.composing = false;
        }
        if self.enabled && focused {
            match event {
                Event::InputMethod(input_method::Event::Preedit(text, _)) => {
                    state.composing = !text.is_empty()
                }
                Event::InputMethod(_) | Event::Window(iced::window::Event::Unfocused) => {
                    state.composing = false
                }
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: Key::Named(key),
                    modifiers,
                    ..
                }) if modifiers.is_empty() && !state.composing => {
                    if self.open
                        && self.page.blocks_selection()
                        && matches!(key, Named::ArrowDown | Named::ArrowUp | Named::Enter)
                    {
                        if *key == Named::Enter && self.page.retryable() {
                            shell.publish(self.stamp.propose(Action::Open));
                        }
                        shell.capture_event();
                        return;
                    }
                    let action = match key {
                        Named::ArrowDown if self.open => Some(Action::Next),
                        Named::ArrowUp if self.open => Some(Action::Previous),
                        Named::Enter if self.open => Some(Action::Confirm),
                        Named::ArrowDown | Named::ArrowUp | Named::Enter => Some(Action::Open),
                        Named::Escape if self.open || self.unresolved => Some(Action::Cancel),
                        _ => None,
                    };
                    if let Some(action) = action {
                        shell.publish(self.stamp.propose(action));
                        shell.capture_event();
                        return;
                    }
                }
                _ => {}
            }
        }
        let click = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
        );
        let outside = click && !cursor.is_over(layout.bounds());
        let tab = matches!(
            event,
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Tab),
                ..
            })
        );
        if self.open
            && (outside || tab || matches!(event, Event::Window(iced::window::Event::Unfocused)))
        {
            shell.publish(self.stamp.propose(Action::Blur));
        }
        self.child.as_widget_mut().update(
            body, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        if self.enabled
            && !self.open
            && click
            && !outside
            && body.children[0].state.downcast_ref::<Input>().is_focused()
        {
            shell.publish(self.stamp.propose(Action::Open));
        }
    }

    /// <summary>輸入框、選項及捲動條各自決定游標。</summary>
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.child.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    /// <summary>沿用框架的文字塑形、選取、裁切和命中版面。</summary>
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.child.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}
