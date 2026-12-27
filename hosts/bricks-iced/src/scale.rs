//! 訊息驅動的雙端滑桿、整星與半星評分。拖曳生命週期保存在原生元件樹。
use super::color;
use bricks_components::{
    ScaleChange, ScaleDrag, ScaleEditor, ScaleHandle, ScaleKey, ScaleValue,
    style::Styles,
    tokens::{MountId, palette::SemanticPalette},
};
use iced::{
    Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, renderer,
        widget::{Id, Operation, Tree, operation::Focusable, tree},
    },
    keyboard::{self, Key, key::Named},
    touch, window,
};

/// <summary>只有放開或鍵盤調整會送出訊息，兩個把手各自支援循序焦點。</summary>
#[cfg(feature = "range_slider")]
pub fn range_slider<'a, Message: 'a>(
    styles: Styles<'_>,
    state: &bricks_components::RangeState<'_>,
    send: impl Fn(ScaleChange) -> Message + 'a,
) -> Element<'a, Message> {
    show(styles, state.editor(), send)
}
/// <summary>以原生向量路徑繪製半星，不要求系統字型含有評分符號。</summary>
#[cfg(feature = "rate")]
pub fn rate<'a, Message: 'a>(
    styles: Styles<'_>,
    state: &bricks_components::RatingState<'_>,
    send: impl Fn(ScaleChange) -> Message + 'a,
) -> Element<'a, Message> {
    show(styles, state.editor(), send)
}
/// <summary>製作沒有應用借用的檢視，視覺主題不參與焦點識別。</summary>
fn show<'a, Message: 'a>(
    styles: Styles<'_>,
    editor: ScaleEditor,
    send: impl Fn(ScaleChange) -> Message + 'a,
) -> Element<'a, Message> {
    let mount = editor.stamp().map(|s| s.mount());
    Element::new(Track {
        editor,
        mount,
        pal: *styles.scope.palette(styles.appearance.mode),
        ids: [
            Id::from(format!("bricks.scale.{mount:?}.first")),
            Id::from(format!("bricks.scale.{mount:?}.last")),
        ],
    })
    .map(send)
}
struct Track {
    editor: ScaleEditor,
    mount: Option<MountId>,
    pal: SemanticPalette,
    ids: [Id; 2],
}
#[derive(Default)]
struct Handle {
    focused: bool,
    hold: Option<(Option<touch::Finger>, ScaleDrag)>,
}
impl Focusable for Handle {
    /// <summary>向原生焦點操作回報目前狀態。</summary>
    fn is_focused(&self) -> bool {
        self.focused
    }
    /// <summary>鍵盤聚焦不直接送出數值。</summary>
    fn focus(&mut self) {
        self.focused = true;
    }
    /// <summary>失焦直接丟棄預覽，不提交最後的指標位置。</summary>
    fn unfocus(&mut self) {
        self.focused = false;
        self.hold = None;
    }
}
struct Session {
    mount: Option<MountId>,
    handles: [Handle; 2],
}
const PARTS: [ScaleHandle; 2] = [ScaleHandle::First, ScaleHandle::Last];
impl Session {
    /// <summary>同一個元件在任一時間只捕捉一根手指或滑鼠。</summary>
    fn pressed(&mut self) -> Option<&mut Handle> {
        self.handles.iter_mut().find(|h| h.hold.is_some())
    }
    /// <summary>按下空白或視窗失去焦點時一併撤銷兩端。</summary>
    fn clear(&mut self) {
        for h in &mut self.handles {
            h.unfocus();
        }
    }
}

/// <summary>以同一組鍵盤語義驅動原生事件。實體左右鍵由核心處理閱讀方向。</summary>
fn shortcut(key: Named) -> Option<ScaleKey> {
    Some(match key {
        Named::ArrowRight => ScaleKey::Right,
        Named::ArrowLeft => ScaleKey::Left,
        Named::ArrowUp => ScaleKey::Increase,
        Named::ArrowDown => ScaleKey::Decrease,
        Named::Home => ScaleKey::Home,
        Named::End => ScaleKey::End,
        _ => return None,
    })
}
/// <summary>保留輸入來源。滑鼠放開不得終止觸控，第二根手指也不能移動已捕捉的滑塊。</summary>
enum Pointer {
    Down,
    Move,
    Up,
    Cancel,
}
/// <summary>只映射本控制項支援的實體指標事件。</summary>
fn pointer(
    event: &Event,
    cursor: mouse::Cursor,
) -> Option<(Pointer, Option<touch::Finger>, Option<Point>)> {
    use touch::Event::*;
    Some(match event {
        Event::Touch(FingerPressed { id, position }) => (Pointer::Down, Some(*id), Some(*position)),
        Event::Touch(FingerLifted { id, position }) => (Pointer::Up, Some(*id), Some(*position)),
        Event::Touch(FingerMoved { id, position }) => (Pointer::Move, Some(*id), Some(*position)),
        Event::Touch(FingerLost { id, .. }) => (Pointer::Cancel, Some(*id), None),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
            (Pointer::Down, None, cursor.position())
        }
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
            (Pointer::Up, None, cursor.position())
        }
        Event::Mouse(mouse::Event::CursorMoved { position }) => {
            (Pointer::Move, None, Some(*position))
        }
        _ => return None,
    })
}
impl Track {
    /// <summary>雙端範圍可拖出邊界，評分需要在元件中放開。</summary>
    fn dual(&self) -> bool {
        match self.editor.value() {
            #[cfg(feature = "range_slider")]
            ScaleValue::Range(_) => true,
            #[cfg(feature = "rate")]
            ScaleValue::Stars(_) => false,
        }
    }
}
impl Widget<ScaleChange, Theme, Renderer> for Track {
    /// <summary>元件寬度由宿主和刻度數共同決定。</summary>
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    /// <summary>使用本機元件的狀態型別識別。</summary>
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Session>()
    }
    /// <summary>每個新掛載都有獨立的按下狀態。</summary>
    fn state(&self) -> tree::State {
        tree::State::new(Session {
            mount: self.mount,
            handles: Default::default(),
        })
    }
    /// <summary>換色保留焦點，外部回填使已捕捉的輸入立即失效。</summary>
    fn diff(&self, tree: &mut Tree) {
        let session = tree.state.downcast_mut::<Session>();
        if self.mount != session.mount {
            tree.state = self.state();
        } else if !self.editor.enabled() {
            session.clear();
        } else if let Some(h) = session.pressed()
            && h.hold
                .is_some_and(|(_, d)| d.preview(self.editor).is_none())
        {
            h.hold = None;
        }
    }
    /// <summary>固定高度，在無限寬容器中採用有界的預設寬度。</summary>
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let max = limits.max().width;
        let (w, h) = self
            .editor
            .dimensions(if max.is_finite() { max } else { 320. });
        layout::Node::new(limits.resolve(Length::Shrink, Length::Shrink, Size::new(w, h)))
    }
    /// <summary>兩端依數值順序登記鍵盤焦點，唯讀與停用狀態均略過。</summary>
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        op: &mut dyn Operation,
    ) {
        if !self.editor.enabled() {
            return;
        }
        let session = tree.state.downcast_mut::<Session>();
        for (id, h) in self
            .ids
            .iter()
            .zip(&mut session.handles)
            .take(if self.dual() { 2 } else { 1 })
        {
            op.focusable(Some(id), layout.bounds(), h);
        }
    }
    /// <summary>預覽只要求重繪，按退出鍵取消並保留焦點。只向應用發布已完成的操作。</summary>
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, ScaleChange>,
        viewport: &Rectangle,
    ) {
        if !self.editor.enabled() {
            return;
        }
        let session = tree.state.downcast_mut::<Session>();
        let b = layout.bounds();
        let inside = |p: Point| b.contains(p) && viewport.contains(p);
        let mut change = None;
        if matches!(event, Event::Window(window::Event::Unfocused)) {
            session.clear();
            shell.request_redraw();
            return;
        }
        if let Some((action, finger, point)) = pointer(event, cursor) {
            if matches!(action, Pointer::Down) {
                if session.pressed().is_some() {
                    return;
                }
                session.clear();
                shell.request_redraw();
                let Some(p) = point.filter(|p| inside(*p)) else {
                    return;
                };
                let Some(d) = self.editor.press(p.x - b.x, b.width) else {
                    return;
                };
                let h = &mut session.handles[usize::from(d.handle() == ScaleHandle::Last)];
                h.focus();
                h.hold = Some((finger, d));
            } else {
                let Some(h) = session.pressed() else {
                    return;
                };
                let Some((source, mut drag)) = h.hold else {
                    return;
                };
                if source != finger {
                    return;
                }
                h.hold = None;
                match (action, point) {
                    (Pointer::Move, Some(p)) => {
                        if drag.move_to(self.editor, p.x - b.x, b.width).is_some() {
                            h.hold = Some((source, drag));
                        }
                    }
                    (Pointer::Up, Some(p)) if self.dual() || inside(p) => {
                        change = drag.release(&mut self.editor, p.x - b.x, b.width);
                    }
                    _ => {}
                }
            }
        } else if let Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(key),
            modifiers,
            ..
        }) = event
            && !modifiers.command()
            && !modifiers.control()
            && !modifiers.alt()
            && let Some((i, h)) = session
                .handles
                .iter_mut()
                .enumerate()
                .find(|(_, h)| h.focused)
        {
            if *key == Named::Escape {
                if h.hold.take().is_none() {
                    return;
                }
            } else if let Some(k) = shortcut(*key) {
                h.hold = None;
                change = self.editor.key(PARTS[i], k);
            } else {
                return;
            }
        } else {
            return;
        }
        shell.capture_event();
        shell.request_redraw();
        if let Some(c) = change {
            shell.publish(c);
        }
    }
    /// <summary>只在可操作且可見時提供點選游標。</summary>
    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        view: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if self.editor.enabled() && cursor.is_over(layout.bounds()) && cursor.is_over(*view) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
    /// <summary>顯示有效的暫選值。被捲動或父容器遮住的區域不繪製。</summary>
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
        let b = layout.bounds();
        let Some(clip) = b.intersection(viewport) else {
            return;
        };
        let session = tree.state.downcast_ref::<Session>();
        let value = session
            .handles
            .iter()
            .find_map(|h| h.hold.and_then(|(_, d)| d.preview(self.editor)))
            .unwrap_or_else(|| self.editor.value());
        let pal = &self.pal;
        let accent = color(pal.accent);
        let _ = cursor;
        renderer.with_layer(clip, |renderer| match value {
            #[cfg(feature = "range_slider")]
            ScaleValue::Range(s) => {
                let (a, z) = bricks_components::range_points(s, b.width);
                let pad = (b.width * 0.2).min(12.);
                let ink = if self.editor.enabled() {
                    accent
                } else {
                    color(pal.edge)
                };
                let mid = b.center_y();
                let hover = cursor
                    .position()
                    .filter(|p| clip.contains(*p))
                    .and_then(|p| self.editor.hit(p.x - b.x, b.width));
                for (left, right, fill) in [
                    (pad, b.width - pad, color(pal.neutral)),
                    (a.min(z), a.max(z), ink),
                ] {
                    if right > left {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle {
                                    x: b.x + left,
                                    y: mid - 3.5,
                                    width: right - left,
                                    height: 7.,
                                },
                                ..Default::default()
                            },
                            fill,
                        );
                    }
                }
                for (i, x) in [a, z].into_iter().enumerate() {
                    if session.handles[i].focused || hover == Some(PARTS[i]) {
                        circle(
                            renderer,
                            Point::new(b.x + x, mid),
                            12.,
                            2.,
                            accent,
                            Color::TRANSPARENT,
                        );
                    }
                    circle(
                        renderer,
                        Point::new(b.x + x, mid),
                        8.,
                        3.,
                        ink,
                        color(pal.surface),
                    );
                }
            }
            #[cfg(feature = "rate")]
            ScaleValue::Stars(s) => {
                stars(renderer, b, s, color(pal.line_strong));
                if session.handles[0].focused {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: b,
                            border: Border::default().color(accent).width(1.5_f32).rounded(9),
                            ..Default::default()
                        },
                        Color::TRANSPARENT,
                    );
                }
            }
        });
    }
}
/// <summary>圓形把手和用鍵盤選取時的外框採用相同中心。</summary>
#[cfg(feature = "range_slider")]
fn circle(renderer: &mut Renderer, at: Point, r: f32, width: f32, edge: Color, fill: Color) {
    renderer.fill_quad(
        renderer::Quad {
            bounds: Rectangle {
                x: at.x - r,
                y: at.y - r,
                width: r * 2.,
                height: r * 2.,
            },
            border: Border::default().rounded(r).width(width).color(edge),
            ..Default::default()
        },
        fill,
    );
}
/// <summary>兩邊半星直接沿星形中線閉合，免去字型依賴及半星文字方向差異。</summary>
#[cfg(feature = "rate")]
fn stars(
    renderer: &mut Renderer,
    b: Rectangle,
    s: bricks_components::behavior::RateEngine,
    empty: Color,
) {
    use iced::{
        advanced::graphics::geometry::Renderer as _,
        widget::canvas::{Frame, Path},
    };
    let mut frame = Frame::new(renderer, b.size());
    let n = s.max_tenths() / 10;
    let unit = b.width / f32::from(n);
    for i in 0..n {
        let pos = if s.rtl { n - i - 1 } else { i };
        let x = (f32::from(pos) + 0.5) * unit;
        let shape = |start: usize, end: usize| {
            Path::new(|p| {
                for j in start..=end {
                    let angle = std::f32::consts::PI * (j as f32 / 5. - 0.5);
                    let r = unit * 0.42 * if j % 2 == 0 { 1. } else { 0.46 };
                    let point = Point::new(x + angle.cos() * r, b.height / 2. + angle.sin() * r);
                    if j == start {
                        p.move_to(point);
                    } else {
                        p.line_to(point);
                    }
                }
                p.close();
            })
        };
        frame.fill(&shape(0, 9), empty);
        let value = s.value_tenths().saturating_sub(i * 10).min(10);
        if value != 0 {
            let filled = if value == 10 {
                shape(0, 9)
            } else if s.rtl {
                shape(0, 5)
            } else {
                shape(5, 10)
            };
            frame.fill(&filled, Color::from_rgb8(245, 162, 17));
        }
    }
    renderer.with_translation(iced::Vector::new(b.x, b.y), |r| {
        r.draw_geometry(frame.into_geometry())
    });
}
