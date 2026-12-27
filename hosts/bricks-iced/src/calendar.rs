//! 月曆由一個原生焦點節點負責。應用持有已確認的日期和起點草稿。
use super::color;
use bricks_components::{
    CalendarAction as Action, CalendarChange, CalendarEditor, CalendarState, EditStamp,
    behavior::CalendarNavKey as Nav, style::Styles, tokens::palette::SemanticPalette,
};
use iced::{
    Border, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, renderer,
        text::{self, Renderer as _},
        widget::{Id, Operation, Tree, operation::Focusable, tree},
    },
    alignment,
    keyboard::{self, Key, key::Named},
    touch, widget,
};

/// <summary>以應用持有的單日狀態建立原生月曆。</summary>
#[cfg(feature = "date_picker")]
pub fn date_picker<'a, Message: 'a>(
    styles: Styles<'_>,
    label: &'a str,
    state: &bricks_components::DateState,
    send: impl Fn(CalendarChange) -> Message + 'a,
) -> Element<'a, Message> {
    show(styles, label, state, send)
}
/// <summary>新的起點在應用確認第二端前保持草稿。可用退出鍵或標題按鈕取消。</summary>
#[cfg(feature = "date_range_picker")]
pub fn date_range_picker<'a, Message: 'a>(
    styles: Styles<'_>,
    label: &'a str,
    state: &bricks_components::DateRangeState,
    send: impl Fn(CalendarChange) -> Message + 'a,
) -> Element<'a, Message> {
    show(styles, label, state, send)
}

/// <summary>沿用同一個語義色盤。訊息產生時就綁定本次檢視的掛載及版次。</summary>
fn show<'a, Message: 'a, const RANGE: bool>(
    styles: Styles<'_>,
    label: &'a str,
    state: &CalendarState<RANGE>,
    send: impl Fn(CalendarChange) -> Message + 'a,
) -> Element<'a, Message> {
    let pal = *styles.scope.palette(styles.appearance.mode);
    let month = Month {
        id: Id::from(format!("bricks.month.{:?}", state.mount())),
        pal,
        editor: state.editor(),
        enabled: state.enabled(),
    };
    widget::column![
        widget::text(label).color(color(pal.text)),
        Element::new(month).map(send)
    ]
    .spacing(5)
    .into()
}

struct Month {
    id: Id,
    pal: SemanticPalette,
    editor: CalendarEditor,
    enabled: bool,
}

struct Focus {
    stamp: EditStamp,
    active: bool,
    armed: Option<(Option<touch::Finger>, Action)>,
}

impl Focusable for Focus {
    /// <summary>只回報整個月曆的焦點。</summary>
    fn is_focused(&self) -> bool {
        self.active
    }
    /// <summary>支援循序聚焦。</summary>
    fn focus(&mut self) {
        self.active = true;
    }
    /// <summary>失焦後不得補送按下中的日期。</summary>
    fn unfocus(&mut self) {
        self.active = false;
        self.armed = None;
    }
}

impl Month {
    /// <summary>同一套裁切與命中規則套用於懸停、點擊及觸控。</summary>
    fn hit(&self, bounds: Rectangle, viewport: &Rectangle, point: Option<Point>) -> Option<Action> {
        let p = point.filter(|p| bounds.contains(*p) && viewport.contains(*p))?;
        self.editor
            .hit(bounds.width as i32, (p.x - bounds.x, p.y - bounds.y))
    }
    /// <summary>上檔加換頁鍵跳年。自動重複只用於移動，不能重複提交端點。</summary>
    fn shortcut(&self, key: Named, shift: bool, repeat: bool) -> Option<Action> {
        Some(match key {
            Named::PageUp | Named::PageDown if shift => Action::Year {
                forward: key == Named::PageDown,
            },
            Named::Enter | Named::Space if !repeat => Action::Pick(self.editor.calendar().focused),
            Named::Escape if !repeat => Action::Cancel,
            key => Action::Move(match key {
                Named::ArrowLeft => Nav::Left,
                Named::ArrowRight => Nav::Right,
                Named::ArrowUp => Nav::Up,
                Named::ArrowDown => Nav::Down,
                Named::Home => Nav::Home,
                Named::End => Nav::End,
                Named::PageUp => Nav::PageUp,
                Named::PageDown => Nav::PageDown,
                _ => return None,
            }),
        })
    }
}

impl Widget<CalendarChange, Theme, Renderer> for Month {
    /// <summary>寬度跟隨容器，列數變動維持卡片高度。</summary>
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    /// <summary>焦點不與其他元件類型混用。</summary>
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Focus>()
    }
    /// <summary>元件樹只保留焦點及未放開的指標。</summary>
    fn state(&self) -> tree::State {
        tree::State::new(Focus {
            stamp: self.editor.stamp(),
            active: false,
            armed: None,
        })
    }
    /// <summary>不同掛載不繼承焦點。更新版次也要清掉舊的按下記錄。</summary>
    fn diff(&self, tree: &mut Tree) {
        let focus = tree.state.downcast_mut::<Focus>();
        let stamp = self.editor.stamp();
        if !self.enabled || focus.stamp.mount() != stamp.mount() {
            focus.unfocus();
        }
        if focus.stamp != stamp {
            focus.armed = None;
            focus.stamp = stamp;
        }
    }
    /// <summary>用實際可用寬度計算七欄月曆。</summary>
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Shrink, Length::Shrink, Size::new(480., 288.)))
    }
    /// <summary>停用月曆不參加循序焦點操作。</summary>
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        op: &mut dyn Operation,
    ) {
        if self.enabled {
            op.focusable(
                Some(&self.id),
                layout.bounds(),
                tree.state.downcast_mut::<Focus>(),
            );
        }
    }
    /// <summary>按下與放開的來源和日期都要相同。只派發符合當前規則的訊息。</summary>
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, CalendarChange>,
        viewport: &Rectangle,
    ) {
        if !self.enabled {
            return;
        }
        let focus = tree.state.downcast_mut::<Focus>();
        let bounds = layout.bounds();
        let pointer = match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                Some((true, None, cursor.position()))
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                Some((false, None, cursor.position()))
            }
            Event::Touch(touch::Event::FingerPressed { id, position }) => {
                Some((true, Some(*id), Some(*position)))
            }
            Event::Touch(touch::Event::FingerLifted { id, position }) => {
                Some((false, Some(*id), Some(*position)))
            }
            Event::Touch(touch::Event::FingerLost { id, .. }) => {
                if focus.armed.is_some_and(|(finger, _)| finger == Some(*id)) {
                    focus.armed = None;
                }
                return;
            }
            Event::Window(iced::window::Event::Unfocused) => {
                focus.unfocus();
                shell.request_redraw();
                return;
            }
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) => {
                shell.request_redraw();
                return;
            }
            _ => None,
        };
        let mut action = None;
        if let Some((press, finger, point)) = pointer {
            let target = self.hit(bounds, viewport, point);
            if press {
                if point.is_some_and(|p| bounds.contains(p) && viewport.contains(p)) {
                    focus.focus();
                    focus.armed = target.map(|a| (finger, a));
                    shell.capture_event();
                } else {
                    focus.unfocus();
                }
                shell.request_redraw();
            } else if let Some((source, original)) = focus.armed
                && source == finger
            {
                focus.armed = None;
                action = target.filter(|a| *a == original);
                shell.capture_event();
            }
        } else if let Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(key),
            modifiers,
            repeat,
            ..
        }) = event
            && focus.active
            && !modifiers.command()
            && !modifiers.control()
            && !modifiers.alt()
        {
            action = self.shortcut(*key, modifiers.shift(), *repeat);
            if action.is_some() {
                focus.armed = None;
            }
        }
        if let Some(a) = action {
            if let Ok(change) = self.editor.act(a) {
                shell.publish(change);
                shell.request_redraw();
            } else if a == Action::Cancel {
                return;
            }
            shell.capture_event();
        }
    }

    /// <summary>不在停用日期顯示可點擊游標。</summary>
    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        view: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if self.hit(layout.bounds(), view, cursor.position()).is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    /// <summary>以宿主排版器繪製標題和數字，視口、部位框與焦點環使用共用座標。</summary>
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let hover = self.hit(bounds, viewport, cursor.position());
        let focused = tree.state.downcast_ref::<Focus>().active;
        renderer.with_layer(clip, |renderer| {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border::default()
                        .width(1)
                        .rounded(20)
                        .color(color(self.pal.line)),
                    ..Default::default()
                },
                color(self.pal.surface),
            );
            self.editor
                .tiles(bounds.width as i32, &self.pal, focused, hover, |tile| {
                    let (x, y, w, h) = tile.bounds;
                    let rect = Rectangle {
                        x: bounds.x + x as f32,
                        y: bounds.y + y as f32,
                        width: w as f32,
                        height: h as f32,
                    };
                    let Some(tile_clip) = rect.intersection(&clip) else {
                        return;
                    };
                    if let Some(fill) = tile.fill {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: rect,
                                border: Border::default().rounded(tile.radius),
                                ..Default::default()
                            },
                            color(fill),
                        );
                    }
                    if let Some(ring) = tile.ring {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: rect.shrink(1.5),
                                border: Border::default()
                                    .rounded(tile.radius)
                                    .width(1.5_f32)
                                    .color(color(ring)),
                                ..Default::default()
                            },
                            iced::Color::TRANSPARENT,
                        );
                    }
                    renderer.fill_text(
                        text::Text {
                            content: tile.text.to_string(),
                            bounds: rect.size(),
                            size: Pixels(tile.font_size),
                            font: Font {
                                weight: iced::font::Weight::Semibold,
                                ..Font::DEFAULT
                            },
                            line_height: text::LineHeight::default(),
                            align_x: text::Alignment::Center,
                            align_y: alignment::Vertical::Center,
                            shaping: text::Shaping::Advanced,
                            wrapping: text::Wrapping::None,
                        },
                        rect.center(),
                        color(tile.ink),
                        tile_clip,
                    );
                });
        });
    }
}
