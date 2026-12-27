//! 以原生單一焦點控制所有槽位。只保存焦點及組字狀態，不在元件樹儲存驗證碼。
use crate::color;
use bricks_components::{
    Component, EditStamp, Interaction, OtpChange, OtpEditor, OtpLayout, OtpState,
    behavior::OtpEngine, style::Styles,
};
use iced::{
    Border, Color, Element, Event, Font, Length, Pixels, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget, clipboard, input_method, layout, mouse,
        renderer,
        text::{self, Renderer as _},
        widget::{Id, Operation, Tree, operation::Focusable, tree},
    },
    alignment,
    keyboard::{self, Key, key::Named},
    widget,
};

/// <summary>以共用欄位主題建立可直接嵌入的驗證碼輸入框。訊息綁定檢視建立時的掛載及版次。</summary>
pub fn otp_input<'a, Message: 'a, const N: usize>(
    styles: Styles<'_>,
    label: &'a str,
    state: &OtpState<N>,
    send: impl Fn(OtpChange<N>) -> Message + 'a,
) -> Element<'a, Message> {
    let spec = state.spec(label, "");
    let paint = spec.style(styles, Interaction::default());
    let palette = styles.scope.palette(styles.appearance.mode);
    let field = Slots {
        challenge: state.challenge(),
        id: Id::from(format!("bricks.otp.{:?}", spec.mount)),
        editor: state.editor(),
        digits: *state.slots(),
        background: color(paint.background),
        border: color(paint.border),
        ink: color(paint.foreground),
        accent: color(palette.accent),
    };
    widget::column![
        widget::text(label).color(color(palette.text)),
        Element::new(field).map(send)
    ]
    .spacing(5)
    .into()
}

struct Slots<const N: usize> {
    challenge: EditStamp,
    id: Id,
    editor: Option<OtpEditor<N>>,
    digits: OtpEngine<N>,
    background: Color,
    border: Color,
    ink: Color,
    accent: Color,
}

struct Focus {
    challenge: EditStamp,
    active: bool,
    composing: bool,
}

impl Focusable for Focus {
    /// <summary>只對整組回報一個鍵盤停駐點。</summary>
    fn is_focused(&self) -> bool {
        self.active
    }
    /// <summary>接受應用的循序或指定聚焦。</summary>
    fn focus(&mut self) {
        self.active = true;
    }
    /// <summary>離開時取消未提交的組字。</summary>
    fn unfocus(&mut self) {
        self.active = false;
        self.composing = false;
    }
}

impl<const N: usize> Slots<N> {
    /// <summary>同一輪內先更新局部副本，後續按鍵才能從正確的游標位置繼續。</summary>
    fn change(
        &mut self,
        shell: &mut Shell<'_, OtpChange<N>>,
        edit: impl FnOnce(&mut OtpEngine<N>),
    ) {
        if let Some(editor) = &mut self.editor
            && let Some(msg) = editor.edit(|slots| {
                edit(slots);
                self.digits = *slots;
            })
        {
            shell.publish(msg);
            shell.request_redraw();
        }
        shell.capture_event();
    }
}

impl<const N: usize> Widget<OtpChange<N>, Theme, Renderer> for Slots<N> {
    /// <summary>由槽數、欄寬及折行後的列數決定實際尺寸。</summary>
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    /// <summary>與其他類型的輸入框隔離焦點。</summary>
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Focus>()
    }

    /// <summary>只在新的挑戰上重置本地狀態。</summary>
    fn state(&self) -> tree::State {
        tree::State::new(Focus {
            challenge: self.challenge,
            active: false,
            composing: false,
        })
    }

    /// <summary>不把舊欄位的焦點或組字遷移到不同的驗證挑戰。</summary>
    fn diff(&self, tree: &mut Tree) {
        let focus = tree.state.downcast_mut::<Focus>();
        if focus.challenge != self.challenge || self.editor.is_none() {
            focus.unfocus();
            focus.challenge = self.challenge;
        }
    }

    /// <summary>保存每格的確切矩形，供繪製、指標與輸入法定位共用。</summary>
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let grid = OtpLayout::new(N as u8, limits.max().width);
        let (width, height) = grid.size();
        let size = limits.resolve(Length::Shrink, Length::Shrink, Size::new(width, height));
        let children = (0..N)
            .filter_map(|i| grid.cell(i))
            .map(|(x, y, w, h)| layout::Node::new(Size::new(w, h)).move_to(iced::Point::new(x, y)))
            .collect();
        layout::Node::with_children(size, children)
    }

    /// <summary>接入框架的焦點操作。停用時不進入循序聚焦。</summary>
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        op: &mut dyn Operation,
    ) {
        if self.editor.is_some() {
            op.focusable(
                Some(&self.id),
                layout.bounds(),
                tree.state.downcast_mut::<Focus>(),
            );
        }
    }

    /// <summary>指標或觸控只變更所在槽位。貼上只在明確的貼上快捷鍵發生時讀取剪貼簿。</summary>
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, OtpChange<N>>,
        viewport: &Rectangle,
    ) {
        if self.editor.is_none() {
            return;
        }
        let focus = tree.state.downcast_mut::<Focus>();
        let press = match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                Some(cursor.position())
            }
            Event::Touch(iced::touch::Event::FingerPressed { position, .. }) => {
                Some(Some(*position))
            }
            Event::Window(iced::window::Event::Unfocused) => Some(None),
            _ => None,
        };
        if let Some(point) = press {
            if let Some(p) = point
                && layout.bounds().contains(p)
                && viewport.contains(p)
            {
                focus.focus();
                if let Some(i) = layout.children().position(|row| row.bounds().contains(p)) {
                    self.change(shell, |slots| {
                        slots.focus_slot(i);
                    });
                }
            } else {
                focus.unfocus();
            }
            shell.request_redraw();
            return;
        }
        if !focus.active {
            return;
        }
        match event {
            Event::InputMethod(input_method::Event::Preedit(value, _)) => {
                focus.composing = !value.is_empty()
            }
            Event::InputMethod(input_method::Event::Closed) => focus.composing = false,
            Event::InputMethod(input_method::Event::Commit(value)) => {
                focus.composing = false;
                self.change(shell, |slots| {
                    slots.paste(value);
                });
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modifiers,
                text,
                repeat,
                ..
            }) if !focus.composing => {
                if modifiers.command() && matches!(key.as_ref(), Key::Character("v" | "V")) {
                    if !repeat && let Some(value) = clipboard.read(clipboard::Kind::Standard) {
                        self.change(shell, |slots| {
                            slots.paste(&value);
                        });
                    }
                    shell.capture_event();
                } else if !modifiers.command() && !modifiers.alt() && !modifiers.control() {
                    match key {
                        Key::Named(Named::ArrowLeft) => self.change(shell, |s| {
                            s.move_left();
                        }),
                        Key::Named(Named::ArrowRight) => self.change(shell, |s| {
                            s.move_right();
                        }),
                        Key::Named(Named::Home) => self.change(shell, |s| {
                            s.focus_slot(0);
                        }),
                        Key::Named(Named::End) => self.change(shell, |s| {
                            s.focus_slot(N - 1);
                        }),
                        Key::Named(Named::Backspace) => self.change(shell, |s| {
                            s.backspace();
                        }),
                        Key::Named(Named::Delete) => self.change(shell, |s| {
                            s.delete();
                        }),
                        Key::Character(_) => {
                            if let Some(value) = text {
                                self.change(shell, |s| {
                                    s.paste(value);
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
            Event::Window(iced::window::Event::RedrawRequested(_)) => {
                if let Some(cell) = layout.children().nth(self.digits.active_slot()) {
                    shell.request_input_method::<String>(&input_method::InputMethod::Enabled {
                        cursor: cell.bounds(),
                        purpose: input_method::Purpose::Secure,
                        preedit: None,
                    });
                }
            }
            _ => {}
        }
    }

    /// <summary>只有在可輸入區域內使用文字游標。</summary>
    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        view: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if self.editor.is_some() && cursor.is_over(layout.bounds()) && cursor.is_over(*view) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::default()
        }
    }

    /// <summary>保留展廳的圓角、焦點環和空格游標，並以原生框架的裁切範圍限制繪製。</summary>
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let Some(clip) = layout.bounds().intersection(viewport) else {
            return;
        };
        let focused = self.editor.is_some() && tree.state.downcast_ref::<Focus>().active;
        renderer.with_layer(clip, |renderer| {
            for (i, row) in layout.children().enumerate() {
                let active = focused && i == self.digits.active_slot();
                let bounds = row.bounds();
                if active {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: bounds.expand(3.),
                            border: Border::default().rounded(17),
                            ..Default::default()
                        },
                        self.accent.scale_alpha(0.15),
                    );
                }
                let edge = if active { self.accent } else { self.border };
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border::default().rounded(14).width(1).color(edge),
                        ..Default::default()
                    },
                    self.background,
                );
                if let Some(ch) = self.digits.slot_char(i) {
                    renderer.fill_text(
                        text::Text {
                            content: ch.to_string(),
                            bounds: bounds.size(),
                            size: Pixels(18.),
                            font: Font::MONOSPACE,
                            line_height: text::LineHeight::default(),
                            align_x: text::Alignment::Center,
                            align_y: alignment::Vertical::Center,
                            shaping: text::Shaping::Basic,
                            wrapping: text::Wrapping::None,
                        },
                        bounds.center(),
                        self.ink,
                        clip,
                    );
                } else if active {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: bounds.center_x() - 0.5,
                                y: bounds.center_y() - 8.,
                                width: 1.,
                                height: 16.,
                            },
                            ..Default::default()
                        },
                        self.accent,
                    );
                }
            }
        });
    }
}
