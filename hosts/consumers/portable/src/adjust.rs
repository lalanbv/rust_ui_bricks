//! 透過實際事件系統驗證兩種原生介面，不使用桌面示範或外部應用。
use super::{
    Styles,
    bricks::{
        AdjustAction as Action, NumberState, NumberStepperSpec, SegmentState, SegmentedControlSpec,
        tokens::{BricksError, IdAllocator},
    },
};

/// <summary>建立兩個分開的掛載，第二個模式停用，最大人數為七。</summary>
fn fields(
    ids: &mut IdAllocator,
) -> Result<(SegmentState<'static>, NumberState<'static>), BricksError> {
    Ok((
        SegmentState::new(
            SegmentedControlSpec {
                mount: ids.next_id()?,
                labels: &["A", "B", "C"],
                selected_index: 0,
                full_width: true,
            },
            &[false, true, false],
        )?,
        NumberState::new(NumberStepperSpec {
            mount: ids.next_id()?,
            label: "Guests",
            min: 1,
            max: 7,
            value: 1,
            step: 2,
            disabled: false,
        })?,
    ))
}
/// <summary>共用命中座標與步距。獨立功能和兩個介面同時啟用時都驗證一次。</summary>
pub(super) fn check(_styles: Styles<'_>, ids: &mut IdAllocator) -> Result<(), BricksError> {
    let (s, n) = fields(ids)?;
    assert_eq!(
        s.editor("Mode").hit(120, (30., 92.)),
        Some(Action::Select(2))
    );
    assert_eq!(n.editor().hit(240, (225., 18.)), Some(Action::Next));
    #[cfg(feature = "egui")]
    immediate(_styles, ids)?;
    #[cfg(feature = "iced")]
    messages(_styles, ids)?;
    println!("分段選取、步進器、長按與改版撤銷通過");
    Ok(())
}

/// <summary>重播同幀點擊、兩次按鍵、跨幀長按、回填撤銷及讀屏節點。</summary>
#[cfg(feature = "egui")]
fn immediate(styles: Styles<'_>, ids: &mut IdAllocator) -> Result<(), BricksError> {
    use bricks_egui::{
        egui::{self, Event, Key, Modifiers, accesskit::Role},
        number_stepper, segmented_control,
    };
    let (mut s, mut n) = fields(ids)?;
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let frame = |s: &mut SegmentState<'_>, n: &mut NumberState<'_>, width: f32, time, events| {
        let mut result = None;
        let out = ctx.run(
            egui::RawInput {
                time: Some(time),
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width + 16., 300.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let (a, changes) = segmented_control(ui, styles, "Mode", s);
                    for c in changes {
                        s.update(c).unwrap();
                    }
                    let (b, changes) = number_stepper(ui, styles, n);
                    for c in changes {
                        n.update(c).unwrap();
                    }
                    result = Some((a, b));
                });
            },
        );
        let nodes = out.platform_output.accesskit_update.unwrap().nodes;
        assert!(nodes.iter().any(|(_, node)| node.role() == Role::RadioGroup
            && node.value() == Some(s.spec().labels[s.selected()])));
        assert!(nodes.iter().any(|(_, node)| node.role() == Role::SpinButton
            && node.numeric_value() == Some(n.value().into())
            && node.numeric_value_step() == Some(2.)));
        result.unwrap()
    };
    let pointer = |pos, pressed| Event::PointerButton {
        pos,
        pressed,
        button: egui::PointerButton::Primary,
        modifiers: Modifiers::NONE,
    };
    let click = |pos| {
        vec![
            Event::PointerMoved(pos),
            pointer(pos, true),
            pointer(pos, false),
        ]
    };
    let key = |key| Event::Key {
        key,
        modifiers: Modifiers::NONE,
        physical_key: None,
        pressed: true,
        repeat: false,
    };
    let (a, b) = frame(&mut s, &mut n, 240., 0., vec![]);
    assert_eq!(a.rect.height(), 40.);
    frame(&mut s, &mut n, 240., 0.1, click(a.rect.center()));
    assert_eq!(s.selected(), 0);
    a.request_focus();
    frame(&mut s, &mut n, 240., 0.2, vec![]);
    frame(&mut s, &mut n, 240., 0.3, vec![key(Key::ArrowRight)]);
    assert_eq!(s.selected(), 2);
    let plus = b.rect.right_center() - egui::vec2(15., 0.);
    frame(&mut s, &mut n, 240., 0.4, click(plus));
    assert_eq!(n.value(), 3);
    frame(&mut s, &mut n, 240., 0.5, vec![pointer(plus, true)]);
    frame(&mut s, &mut n, 240., 0.94, vec![]);
    assert_eq!(n.value(), 5);
    frame(&mut s, &mut n, 240., 1.05, vec![]);
    assert_eq!(n.value(), 7);
    frame(&mut s, &mut n, 240., 1.06, vec![pointer(plus, false)]);
    frame(
        &mut s,
        &mut n,
        240.,
        1.1,
        vec![key(Key::ArrowDown), key(Key::ArrowDown)],
    );
    assert_eq!(n.value(), 3);
    frame(&mut s, &mut n, 240., 1.2, vec![pointer(plus, true)]);
    n.reset(NumberStepperSpec { max: 5, ..n.spec() }).unwrap();
    frame(&mut s, &mut n, 240., 1.3, vec![pointer(plus, false)]);
    assert_eq!(n.value(), 3);
    let (a, b) = frame(&mut s, &mut n, 120., 1.4, vec![]);
    assert_eq!(a.rect.height(), 112.);
    assert_eq!(b.rect.height(), 64.);
    frame(
        &mut s,
        &mut n,
        120.,
        1.5,
        click(a.rect.min + egui::vec2(35., 20.)),
    );
    assert_eq!(s.selected(), 0);
    Ok(())
}

/// <summary>實際掛載、排版、分派及繪製。跨輪的觸控只接受最初按下的手指。</summary>
#[cfg(feature = "iced")]
fn messages(styles: Styles<'_>, ids: &mut IdAllocator) -> Result<(), BricksError> {
    use bricks_iced::{
        iced::{
            Event, Font, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector,
            advanced::{Layout, Shell, clipboard, layout, mouse, renderer, widget::Tree},
            keyboard::{
                self, Key, Location, Modifiers,
                key::{Code, Named, Physical},
            },
            touch, window,
        },
        number_stepper, segmented_control,
    };
    use std::time::{Duration, Instant};
    let (mut s, mut n) = fields(ids)?;
    let mut tree = Tree::empty();
    let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
    let mut draw = |s: &mut SegmentState<'_>,
                    n: &mut NumberState<'_>,
                    number: bool,
                    p: Point,
                    events: Vec<Event>| {
        let view = Rectangle::with_size(Size::new(if number { 240. } else { 120. }, 200.));
        let mut control = if number {
            number_stepper(styles, n, |c| c)
        } else {
            segmented_control(styles, "Mode", s, |c| c)
        };
        tree.diff(&control);
        let node = control.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, view.size()),
        );
        let layout = Layout::new(&node);
        assert_eq!(layout.bounds().height, if number { 36. } else { 112. });
        let cursor = mouse::Cursor::Available(p);
        let mut out = vec![];
        for event in events {
            control.as_widget_mut().update(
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
        control.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Light,
            &renderer::Style::default(),
            layout,
            cursor,
            &view,
        );
        drop(control);
        for c in out {
            if number {
                n.update(c).unwrap();
            } else {
                s.update(c).unwrap();
            }
        }
    };
    let press = || Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let release = || Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    let key = |name| {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(name),
            modified_key: Key::Named(name),
            physical_key: Physical::Code(Code::Enter),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: None,
            repeat: false,
        })
    };
    let first = Point::new(40., 20.);
    draw(
        &mut s,
        &mut n,
        false,
        first,
        vec![press(), release(), key(Named::ArrowDown)],
    );
    assert_eq!(s.selected(), 2);
    draw(
        &mut s,
        &mut n,
        false,
        first + Vector::new(0., 36.),
        vec![press(), release()],
    );
    assert_eq!(s.selected(), 2);
    draw(&mut s, &mut n, false, first, vec![press()]);
    s.reset(s.spec(), &[]).unwrap();
    draw(&mut s, &mut n, false, first, vec![release()]);
    assert_eq!(s.selected(), 2);
    let plus = Point::new(225., 18.);
    let touch = |id, pressed| {
        let id = touch::Finger(id);
        Event::Touch(if pressed {
            touch::Event::FingerPressed { id, position: plus }
        } else {
            touch::Event::FingerLifted { id, position: plus }
        })
    };
    draw(
        &mut s,
        &mut n,
        true,
        plus,
        vec![touch(1, true), touch(2, false)],
    );
    assert_eq!(n.value(), 1);
    draw(&mut s, &mut n, true, plus, vec![touch(1, false)]);
    assert_eq!(n.value(), 3);
    draw(&mut s, &mut n, true, plus, vec![press()]);
    let redraw = |ms| {
        Event::Window(window::Event::RedrawRequested(
            Instant::now() + Duration::from_millis(ms),
        ))
    };
    draw(&mut s, &mut n, true, plus, vec![redraw(450)]);
    assert_eq!(n.value(), 5);
    draw(&mut s, &mut n, true, plus, vec![redraw(650), release()]);
    assert_eq!(n.value(), 7);
    draw(
        &mut s,
        &mut n,
        true,
        plus,
        vec![key(Named::ArrowDown), key(Named::ArrowDown)],
    );
    assert_eq!(n.value(), 3);
    draw(
        &mut s,
        &mut n,
        true,
        plus,
        vec![
            press(),
            Event::Window(window::Event::Unfocused),
            release(),
            key(Named::ArrowUp),
        ],
    );
    assert_eq!(n.value(), 3);
    Ok(())
}
