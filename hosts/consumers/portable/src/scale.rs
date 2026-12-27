//! 雙端滑桿與星級評分的獨立消費端，透過兩個宿主的事件系統實際操作。
use super::{
    Styles,
    bricks::{
        RangeSliderSpec, RangeState, RateSpec, RatingState,
        tokens::{BricksError, IdAllocator},
    },
};

/// <summary>相同的一對格點和星數資料用於三種獨立建置。</summary>
fn fields(
    ids: &mut IdAllocator,
) -> Result<(RangeState<'static>, RatingState<'static>), BricksError> {
    Ok((
        RangeState::new(
            RangeSliderSpec {
                mount: ids.next_id()?,
                label: "Price",
                min: 0,
                max: 100,
                start: 20,
                end: 80,
                step: 5,
                disabled: false,
            },
            15,
        )?,
        RatingState::new(
            RateSpec {
                mount: ids.next_id()?,
                label: "Stars",
                max_stars: 5,
                value_tenths: 0,
                allow_half: true,
                readonly: false,
            },
            true,
        )?,
    ))
}

/// <summary>確認兩種欄位在窄窗自適應，啟用原生框架時重播實際事件。</summary>
pub(super) fn check(_styles: Styles<'_>, ids: &mut IdAllocator) -> Result<(), BricksError> {
    let (s, n) = fields(ids)?;
    assert_eq!(s.editor().dimensions(98.), (98., 36.));
    assert_eq!(n.editor().dimensions(98.), (98., 40.));
    #[cfg(feature = "egui")]
    immediate(_styles, ids)?;
    #[cfg(feature = "iced")]
    messages(_styles, ids)?;
    println!("雙端拖曳取消、觸控、半星與唯讀重播通過");
    Ok(())
}
/// <summary>重播跨界拖曳、取消、重填、半星與方向鍵，並確認兩端讀屏節點的實際邊界。</summary>
#[cfg(feature = "egui")]
fn immediate(styles: Styles<'_>, ids: &mut IdAllocator) -> Result<(), BricksError> {
    use bricks_egui::{
        egui::{self, Event, Key, Modifiers, accesskit::Role},
        range_slider, rate,
    };
    let (mut s, mut n) = fields(ids)?;
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let frame = |s: &mut RangeState<'_>, n: &mut RatingState<'_>, width: f32, time, events| {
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
                    let (a, changes) = range_slider(ui, styles, s);
                    for c in changes {
                        s.update(c).unwrap();
                    }
                    let (b, changes) = rate(ui, styles, n);
                    for c in changes {
                        n.update(c).unwrap();
                    }
                    result = Some((a, b));
                });
            },
        );
        let nodes = out.platform_output.accesskit_update.unwrap().nodes;
        let node = |label: &str| {
            nodes
                .iter()
                .find_map(|(_, node)| {
                    (node.label() == Some(label) && node.role() == Role::Slider).then_some(node)
                })
                .unwrap()
        };
        let lower = node("Price · 下限");
        let upper = node("Price · 上限");
        // 拖曳時朗讀暫選位置和相依邊界，取消後回復兩端的正式值。
        let shown = if time == 0.2 {
            65.
        } else if time == 0.5 {
            // 已用鍵盤調到 30，再按原本 20 的位置開始第二次預覽。
            20.
        } else {
            f64::from(s.range().0)
        };
        assert_eq!(lower.numeric_value(), Some(shown), "time={time}");
        assert_eq!(lower.min_numeric_value(), Some(0.));
        assert_eq!(lower.max_numeric_value(), Some(65.));
        assert_eq!(upper.numeric_value(), Some(80.));
        assert_eq!(upper.min_numeric_value(), Some(shown + 15.));
        assert_eq!(upper.max_numeric_value(), Some(100.));
        assert_eq!(node("Stars").numeric_value_step(), Some(0.5));
        assert_eq!(
            node("Stars").numeric_value(),
            Some(f64::from(n.value_tenths()) / 10.)
        );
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

    let (a, b) = frame(&mut s, &mut n, 200., 0., vec![]);
    let low = a.rect.left_center() + egui::vec2(47., 0.);
    let high = a.rect.right_center() - egui::vec2(3., 0.);
    frame(
        &mut s,
        &mut n,
        200.,
        0.1,
        vec![Event::PointerMoved(low), pointer(low, true)],
    );
    frame(&mut s, &mut n, 200., 0.2, vec![Event::PointerMoved(high)]);
    assert_eq!(s.range(), (20, 80));
    frame(
        &mut s,
        &mut n,
        200.,
        0.3,
        vec![key(Key::Escape), pointer(high, false)],
    );
    assert_eq!(s.range(), (20, 80));
    frame(
        &mut s,
        &mut n,
        200.,
        0.4,
        vec![key(Key::ArrowRight), key(Key::ArrowRight)],
    );
    assert_eq!(s.range(), (30, 80));
    frame(
        &mut s,
        &mut n,
        200.,
        0.5,
        vec![Event::PointerMoved(low), pointer(low, true)],
    );
    s.reset(s.value()).unwrap();
    frame(
        &mut s,
        &mut n,
        200.,
        0.6,
        vec![Event::PointerMoved(high), pointer(high, false)],
    );
    assert_eq!(s.range(), (30, 80));
    let midway = b.rect.left_center() + egui::vec2(83., 0.);
    frame(&mut s, &mut n, 200., 0.7, click(midway));
    assert_eq!(n.value_tenths(), 25);
    frame(&mut s, &mut n, 200., 0.8, vec![key(Key::ArrowUp)]);
    assert_eq!(n.value_tenths(), 30);
    let mut value = n.value();
    value.readonly = true;
    n.reset(value).unwrap();
    frame(&mut s, &mut n, 200., 0.9, click(midway));
    assert_eq!(n.value_tenths(), 30);
    Ok(())
}
/// <summary>實際掛載、排版、分派及繪製。跨輪的觸控只接受最初按下的手指。</summary>
#[cfg(feature = "iced")]
fn messages(styles: Styles<'_>, ids: &mut IdAllocator) -> Result<(), BricksError> {
    use bricks_iced::{
        iced::{
            Event, Font, Pixels, Point, Rectangle, Renderer, Size, Theme,
            advanced::{Layout, Shell, clipboard, layout, mouse, renderer, widget::Tree},
            keyboard::{
                self, Key, Location, Modifiers,
                key::{Code, Named, Physical},
            },
            touch, window,
        },
        range_slider, rate,
    };

    let (mut s, mut n) = fields(ids)?;
    let mut tree = Tree::empty();
    let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
    let mut draw = |s: &mut RangeState<'_>,
                    n: &mut RatingState<'_>,
                    stars: bool,
                    p: Point,
                    events: Vec<Event>| {
        let view = Rectangle::with_size(Size::new(200., 200.));
        let mut control = if stars {
            rate(styles, n, |c| c)
        } else {
            range_slider(styles, s, |c| c)
        };
        tree.diff(&control);
        let node = control.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, view.size()),
        );
        let layout = Layout::new(&node);
        assert_eq!(layout.bounds().height, if stars { 40. } else { 36. });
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
            if stars {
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

    let low = Point::new(47., 18.);
    let high = Point::new(195., 18.);
    let halfway = Point::new(83., 20.);
    let slide = |position| Event::Mouse(mouse::Event::CursorMoved { position });
    draw(&mut s, &mut n, false, low, vec![press(), slide(high)]);
    assert_eq!(s.range(), (20, 80));
    draw(
        &mut s,
        &mut n,
        false,
        high,
        vec![key(Named::Escape), release()],
    );
    assert_eq!(s.range(), (20, 80));
    draw(
        &mut s,
        &mut n,
        false,
        high,
        vec![key(Named::ArrowRight), key(Named::ArrowRight)],
    );
    assert_eq!(s.range(), (30, 80));
    draw(&mut s, &mut n, false, low, vec![press()]);
    s.reset(s.value()).unwrap();
    draw(&mut s, &mut n, false, high, vec![release()]);
    assert_eq!(s.range(), (30, 80));
    let down = |id, position| {
        Event::Touch(touch::Event::FingerPressed {
            id: touch::Finger(id),
            position,
        })
    };
    let up = |id, position| {
        Event::Touch(touch::Event::FingerLifted {
            id: touch::Finger(id),
            position,
        })
    };
    draw(
        &mut s,
        &mut n,
        false,
        low,
        vec![down(3, low), down(4, high), up(4, high)],
    );
    assert_eq!(s.range(), (30, 80));
    draw(&mut s, &mut n, false, high, vec![up(3, high)]);
    assert_eq!(s.range(), (65, 80));
    draw(
        &mut s,
        &mut n,
        false,
        low,
        vec![press(), Event::Window(window::Event::Unfocused), release()],
    );
    assert_eq!(s.range(), (65, 80));
    draw(&mut s, &mut n, true, halfway, vec![press(), release()]);
    assert_eq!(n.value_tenths(), 25);
    draw(&mut s, &mut n, true, halfway, vec![key(Named::ArrowUp)]);
    assert_eq!(n.value_tenths(), 30);
    draw(&mut s, &mut n, true, halfway, vec![down(3, halfway)]);
    let mut value = n.value();
    value.readonly = true;
    n.reset(value).unwrap();
    draw(
        &mut s,
        &mut n,
        true,
        halfway,
        vec![up(3, halfway), key(Named::ArrowRight)],
    );
    assert_eq!(n.value_tenths(), 30);
    Ok(())
}
