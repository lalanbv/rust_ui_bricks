//! 原生分段控制器與步進器。由宿主重繪時鐘推進長按，不建立計時執行緒。
use super::color;
use bricks_components::{
    AdjustAction as Action, AdjustEditor, AdjustHold, Adjustment,
    style::Styles,
    tokens::{MountId, palette::SemanticPalette},
};
use iced::{
    Border, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, renderer,
        text::{self, Renderer as _},
        widget::{Id, Operation, Tree, operation::Focusable, tree},
    },
    alignment,
    keyboard::{self, Key, key::Named},
    touch, window,
};
use std::time::{Duration, Instant};

/// <summary>訊息回呼取得本輪分段變更，沒有重排後才查找索引的步驟。</summary>
#[cfg(feature = "segmented_control")]
pub fn segmented_control<'a, Message: 'a>(
    styles: Styles<'_>,
    label: &'a str,
    state: &bricks_components::SegmentState<'a>,
    send: impl Fn(Adjustment) -> Message + 'a,
) -> Element<'a, Message> {
    show(styles, state.editor(label), send)
}
/// <summary>讓外層持有數值與有效範圍。控制項保留焦點、觸控來源及長按進度。</summary>
#[cfg(feature = "number_stepper")]
pub fn number_stepper<'a, Message: 'a>(
    styles: Styles<'_>,
    state: &bricks_components::NumberState<'a>,
    send: impl Fn(Adjustment) -> Message + 'a,
) -> Element<'a, Message> {
    show(styles, state.editor(), send)
}
/// <summary>一次取得當前主題，不把樣式納入焦點識別。</summary>
fn show<'a, Message: 'a>(
    styles: Styles<'_>,
    editor: AdjustEditor<'a>,
    send: impl Fn(Adjustment) -> Message + 'a,
) -> Element<'a, Message> {
    Element::new(RowControl {
        id: Id::from(format!("bricks.adjust.{:?}", editor.stamp().mount())),
        pal: *styles.scope.palette(styles.appearance.mode),
        editor,
    })
    .map(send)
}
struct RowControl<'a> {
    id: Id,
    pal: SemanticPalette,
    editor: AdjustEditor<'a>,
}
struct Press {
    finger: Option<touch::Finger>,
    position: Point,
    start: Instant,
    hold: AdjustHold,
}
struct Focus {
    mount: MountId,
    number: bool,
    active: bool,
    armed: Option<Press>,
    hover: Option<Action>,
}
impl Focusable for Focus {
    /// <summary>一個群組只佔用一次循序焦點。</summary>
    fn is_focused(&self) -> bool {
        self.active
    }
    /// <summary>取得鍵盤焦點。</summary>
    fn focus(&mut self) {
        self.active = true;
    }
    /// <summary>失焦即停止所有連發。</summary>
    fn unfocus(&mut self) {
        self.active = false;
        self.armed = None;
    }
}
impl RowControl<'_> {
    /// <summary>先裁切到實際視口再命中，可避免捲動後收到已離開畫面的點擊。</summary>
    fn hit(&self, bounds: Rectangle, viewport: &Rectangle, point: Option<Point>) -> Option<Action> {
        let p = point.filter(|p| bounds.contains(*p) && viewport.contains(*p))?;
        self.editor
            .hit(bounds.width as i32, (p.x - bounds.x, p.y - bounds.y))
    }
    /// <summary>數值上下鍵表示增減，選項上下鍵則依邏輯順序移動。</summary>
    fn shortcut(&self, key: Named) -> Option<Action> {
        Some(match key {
            Named::ArrowRight => Action::Right,
            Named::ArrowLeft => Action::Left,
            Named::ArrowUp if self.editor.limits().is_some() => Action::Next,
            Named::ArrowDown if self.editor.limits().is_some() => Action::Previous,
            Named::ArrowUp => Action::Previous,
            Named::ArrowDown => Action::Next,
            Named::Home => Action::First,
            Named::End => Action::Last,
            _ => return None,
        })
    }
}
impl Widget<Adjustment, Theme, Renderer> for RowControl<'_> {
    /// <summary>預設填滿可用寬度。非滿欄的分段只佔用內容寬度。</summary>
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    /// <summary>狀態樹只和同類控制項共用。</summary>
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Focus>()
    }
    /// <summary>記錄目前掛載，並以未聚焦狀態開始。</summary>
    fn state(&self) -> tree::State {
        tree::State::new(Focus {
            mount: self.editor.stamp().mount(),
            number: self.editor.limits().is_some(),
            active: false,
            armed: None,
            hover: None,
        })
    }
    /// <summary>掛載替換時丟棄焦點。每輪的按下憑據在釋放與重繪時計算是否仍然有效。</summary>
    fn diff(&self, tree: &mut Tree) {
        let focus = tree.state.downcast_mut::<Focus>();
        if focus.mount != self.editor.stamp().mount()
            || focus.number != self.editor.limits().is_some()
        {
            tree.state = self.state();
        } else if !self.editor.enabled() {
            focus.unfocus();
            focus.hover = None;
        }
    }
    /// <summary>依父容器寬度決定是否改用直排。</summary>
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let max = limits.max().width;
        let (w, h) = self
            .editor
            .dimensions(if max.is_finite() { max as i32 } else { 320 });
        layout::Node::new(limits.resolve(
            Length::Shrink,
            Length::Shrink,
            Size::new(w as f32, h as f32),
        ))
    }
    /// <summary>停用時不參加鍵盤焦點輪轉。</summary>
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        op: &mut dyn Operation,
    ) {
        if self.editor.enabled() {
            op.focusable(
                Some(&self.id),
                layout.bounds(),
                tree.state.downcast_mut::<Focus>(),
            );
        }
    }
    /// <summary>配對同一根手指的按下和放開。長按重複由重繪事件驅動，鍵盤輸入沿用系統的重複速率。</summary>
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Adjustment>,
        viewport: &Rectangle,
    ) {
        if !self.editor.enabled() {
            return;
        }
        let focus = tree.state.downcast_mut::<Focus>();
        let bounds = layout.bounds();
        let hit = |p| self.hit(bounds, viewport, p);
        let mut change = None;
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
                if focus.armed.as_ref().is_some_and(|a| a.finger == Some(*id)) {
                    focus.armed = None;
                }
                return;
            }
            Event::Window(window::Event::Unfocused) => {
                focus.unfocus();
                focus.hover = None;
                shell.request_redraw();
                return;
            }
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft)
            | Event::Touch(touch::Event::FingerMoved { .. }) => {
                let (finger, point) = match event {
                    Event::Touch(touch::Event::FingerMoved { id, position }) => {
                        (Some(*id), Some(*position))
                    }
                    Event::Mouse(mouse::Event::CursorLeft) => (None, None),
                    _ => (None, cursor.position()),
                };
                let hover = hit(point);
                if let Some(p) = &mut focus.armed
                    && p.finger == finger
                {
                    if let Some(pos) = point
                        && p.hold.current(&self.editor, hover)
                    {
                        p.position = pos;
                    } else {
                        focus.armed = None;
                    }
                }
                if focus.hover != hover {
                    focus.hover = hover;
                    shell.request_redraw();
                }
                return;
            }
            _ => None,
        };
        if let Some((press, finger, point)) = pointer {
            if press {
                if focus.armed.is_some() {
                    return;
                }
                if let Some(position) =
                    point.filter(|p| bounds.contains(*p) && viewport.contains(*p))
                {
                    focus.focus();
                    if let Some(action) = hit(point)
                        && let Some(hold) = AdjustHold::new(&self.editor, action, 0)
                    {
                        focus.armed = Some(Press {
                            finger,
                            position,
                            start: Instant::now(),
                            hold,
                        });
                    }
                    shell.capture_event();
                } else {
                    focus.unfocus();
                }
                shell.request_redraw();
            } else if focus.armed.as_ref().is_some_and(|p| p.finger == finger)
                && let Some(p) = focus.armed.take()
            {
                let hovered = hit(point);
                change = p.hold.release(&mut self.editor, hovered);
                shell.capture_event();
            }
        } else if let Event::Window(window::Event::RedrawRequested(now)) = event
            && let Some(p) = &mut focus.armed
        {
            let hover = hit(Some(p.position));
            if !p.hold.current(&self.editor, hover) {
                focus.armed = None;
                return;
            }
            let elapsed = now.saturating_duration_since(p.start).as_millis() as u64;
            change = p.hold.tick(&mut self.editor, hover, elapsed);
            if let Some(ms) = p.hold.wait(&self.editor, elapsed) {
                shell.request_redraw_at(*now + Duration::from_millis(ms));
            }
        } else if let Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(key),
            modifiers,
            ..
        }) = event
            && focus.active
            && !modifiers.command()
            && !modifiers.control()
            && !modifiers.alt()
            && let Some(a) = self.shortcut(*key)
        {
            focus.armed = None;
            change = self.editor.act(a);
            shell.capture_event();
        }
        if let Some(c) = change {
            shell.publish(c);
            shell.request_redraw();
        }
    }
    /// <summary>僅在可按的部位顯示點擊游標。</summary>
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
    /// <summary>按光柵化前的邏輯尺寸逐項裁切，每個選項均保留實際焦點描邊。</summary>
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
                                shadow: if tile.elevated {
                                    iced::Shadow {
                                        color: iced::Color::from_rgba(0., 0., 0., 0.11),
                                        offset: Vector::new(0., 2.),
                                        blur_radius: 5.,
                                    }
                                } else {
                                    iced::Shadow::default()
                                },
                                ..Default::default()
                            },
                            color(fill),
                        );
                    }
                    if let Some(ink) = tile.ring {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: rect,
                                border: Border::default()
                                    .rounded(tile.radius)
                                    .width(1.5_f32)
                                    .color(color(ink)),
                                ..Default::default()
                            },
                            iced::Color::TRANSPARENT,
                        );
                    }
                    if !tile.text.is_empty() {
                        let (position, align_x) = match tile.align {
                            core::fmt::Alignment::Left => {
                                (Point::new(rect.x, rect.center_y()), text::Alignment::Left)
                            }
                            core::fmt::Alignment::Right => (
                                Point::new(rect.x + rect.width, rect.center_y()),
                                text::Alignment::Right,
                            ),
                            core::fmt::Alignment::Center => {
                                (rect.center(), text::Alignment::Center)
                            }
                        };
                        renderer.fill_text(
                            text::Text {
                                content: tile.text.to_owned(),
                                bounds: rect.size(),
                                size: Pixels(tile.size),
                                font: Font {
                                    weight: iced::font::Weight::Semibold,
                                    ..Font::DEFAULT
                                },
                                line_height: text::LineHeight::default(),
                                align_x,
                                align_y: alignment::Vertical::Center,
                                shaping: text::Shaping::Advanced,
                                wrapping: text::Wrapping::None,
                            },
                            position,
                            color(tile.ink),
                            tile_clip,
                        );
                    }
                });
        });
    }
}
