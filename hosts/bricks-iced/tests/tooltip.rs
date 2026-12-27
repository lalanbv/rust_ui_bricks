//! 不建立系統視窗，直接以實際排版、控制項、事件和浮層繪製驗證。
use bricks_components::{TooltipPlan, TooltipSpec};
use bricks_iced::{TooltipHandle, tooltip};
use iced::{
    Element, Event, Font, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{Layout, Shell, clipboard, layout, mouse, renderer, widget::Tree},
    widget::button,
};
use std::error::Error;

/// <summary>所有座標都是捲動容器內的座標。提示本身不得發送應用命令。</summary>
fn move_pointer(
    el: &mut Element<'_, ()>,
    tree: &mut Tree,
    node: &layout::Node,
    r: &Renderer,
    cursor: mouse::Cursor,
    view: Rectangle,
) {
    let mut out = Vec::new();
    let pos = cursor.land().position().unwrap_or(Point::ORIGIN);
    el.as_widget_mut().update(
        tree,
        &Event::Mouse(mouse::Event::CursorMoved { position: pos }),
        Layout::new(node),
        cursor,
        r,
        &mut clipboard::Null,
        &mut Shell::new(&mut out),
        &view,
    );
    assert!(out.is_empty());
}

/// <summary>指標從來源按鈕進到上層，必須接受框架標成位於上方的座標。回傳繪製位置要套用一次捲動偏移。</summary>
#[test]
fn hover_panel_survives_translation_and_leaves_cleanly() -> Result<(), Box<dyn Error>> {
    let h = TooltipHandle::default();
    let mut el = tooltip(
        button("Copy").on_press(()),
        TooltipSpec::plain("Paste to search"),
        &h,
        false,
        false,
    );
    let mut tree = Tree::new(&el);
    let mut r = Renderer::new(Font::DEFAULT, Pixels(16.));
    let viewport = Rectangle {
        x: 0.,
        y: 160.,
        width: 365.,
        height: 295.,
    };
    let node = el
        .as_widget_mut()
        .layout(
            &mut tree,
            &r,
            &layout::Limits::new(Size::ZERO, viewport.size()),
        )
        .move_to(Point::new(30., 288.));
    let button_position = Point::new(38., 300.);
    move_pointer(
        &mut el,
        &mut tree,
        &node,
        &r,
        mouse::Cursor::Levitating(button_position),
        viewport,
    );
    assert_eq!(h.plan(), TooltipPlan::Hidden);
    move_pointer(
        &mut el,
        &mut tree,
        &node,
        &r,
        mouse::Cursor::Available(button_position),
        viewport,
    );
    let TooltipPlan::Floating(rect) = h.plan() else {
        return Err("缺少浮動計畫".into());
    };
    let p = Point::new((rect.x + 7) as f32, (rect.y + 4) as f32);
    move_pointer(
        &mut el,
        &mut tree,
        &node,
        &r,
        mouse::Cursor::Levitating(p),
        viewport,
    );
    assert_eq!(h.plan(), TooltipPlan::Floating(rect));
    {
        let mut layer = el
            .as_widget_mut()
            .overlay(
                &mut tree,
                Layout::new(&node),
                &r,
                &viewport,
                Vector::new(0., -160.),
            )
            .ok_or("沒有掛載")?;
        let view = layer.as_overlay_mut().layout(&r, viewport.size());
        assert_eq!(view.bounds().y, rect.y as f32 - 160.);
        assert_eq!(view.bounds().x, rect.x as f32);
        layer.as_overlay().draw(
            &mut r,
            &Theme::Light,
            &renderer::Style::default(),
            Layout::new(&view),
            mouse::Cursor::Unavailable,
        );
        assert!(h.painted());
        assert_eq!(h.confirmed(), Some(rect));
    }
    move_pointer(
        &mut el,
        &mut tree,
        &node,
        &r,
        mouse::Cursor::Unavailable,
        viewport,
    );
    assert_eq!(h.plan(), TooltipPlan::Hidden);
    assert!(!h.painted() && !h.dismiss(false));
    Ok(())
}

/// <summary>容器縮窄時改成可換行的行內說明，不可從行內說明攔下退出鍵。</summary>
#[test]
fn narrow_parent_allocates_room_for_inline_text() {
    let h = TooltipHandle::default();
    let mut el = tooltip(
        button("Copy").on_press(()),
        TooltipSpec::plain("A long optional description with several words"),
        &h,
        true,
        false,
    );
    let mut tree = Tree::new(&el);
    let r = Renderer::new(Font::DEFAULT, Pixels(16.));
    let viewport = Rectangle::with_size(Size::new(142., 320.));
    let limits = layout::Limits::new(Size::ZERO, viewport.size());
    let node = el.as_widget_mut().layout(&mut tree, &r, &limits);
    move_pointer(
        &mut el,
        &mut tree,
        &node,
        &r,
        mouse::Cursor::Unavailable,
        viewport,
    );
    assert_eq!(h.plan(), TooltipPlan::Inline);
    assert!(!h.dismiss(false));
    let next = el.as_widget_mut().layout(&mut tree, &r, &limits);
    assert!(next.size().height > node.size().height && next.size().width <= 142.);
    assert!(
        el.as_widget_mut()
            .overlay(&mut tree, Layout::new(&next), &r, &viewport, Vector::ZERO)
            .is_none()
    );
}

/// <summary>在真正的繪製節點另加一像素位移。驗證錯位會撤銷票據，下一輪父容器為完整說明保留高度。</summary>
#[test]
fn mismatched_overlay_node_requires_inline_layout() -> Result<(), Box<dyn Error>> {
    let h = TooltipHandle::default();
    let mut el = tooltip(
        button("Copy").on_press(()),
        TooltipSpec::plain("Paste to search"),
        &h,
        true,
        false,
    );
    let mut tree = Tree::new(&el);
    let mut r = Renderer::new(Font::DEFAULT, Pixels(16.));
    let viewport = Rectangle {
        x: 0.,
        y: 0.,
        width: 340.,
        height: 260.,
    };
    let limits = layout::Limits::new(Size::ZERO, viewport.size());
    let origin = Point::new(70., 100.);
    let node = el
        .as_widget_mut()
        .layout(&mut tree, &r, &limits)
        .move_to(origin);
    let cursor = mouse::Cursor::Unavailable;
    move_pointer(&mut el, &mut tree, &node, &r, cursor, viewport);
    {
        let mut layer = el
            .as_widget_mut()
            .overlay(&mut tree, Layout::new(&node), &r, &viewport, Vector::ZERO)
            .ok_or("未建立提示")?;
        let view = layer.as_overlay_mut().layout(&r, viewport.size());
        let displaced = view.bounds().position() + Vector::new(1., 0.);
        let view = view.move_to(displaced);
        layer.as_overlay().draw(
            &mut r,
            &Theme::Light,
            &renderer::Style::default(),
            Layout::new(&view),
            cursor,
        );
    }
    assert_eq!(h.plan(), TooltipPlan::Inline);
    assert!(!h.dismiss(false) && !h.painted() && h.confirmed().is_none());
    let mut commands = Vec::new();
    let mut shell = Shell::new(&mut commands);
    el.as_widget_mut().update(
        &mut tree,
        &Event::Mouse(mouse::Event::CursorLeft),
        Layout::new(&node),
        cursor,
        &r,
        &mut clipboard::Null,
        &mut shell,
        &viewport,
    );
    assert!(shell.is_layout_invalid());
    let reflow = el.as_widget_mut().layout(&mut tree, &r, &limits);
    assert!(reflow.size().height > node.size().height);
    Ok(())
}
