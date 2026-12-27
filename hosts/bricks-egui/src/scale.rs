//! 雙端滑桿與評分的即時模式適配。應用版與獨立功能共用同一份互動及原生繪製。
use super::color;
use bricks_components::{
    ScaleChange, ScaleDrag, ScaleEditor, ScaleHandle, ScaleKey, ScaleValue, style::Styles,
    tokens::palette::SemanticPalette,
};
#[cfg(feature = "rate")]
use egui::{Color32 as Ink, Pos2};
use egui::{
    Event, Id, Key, PointerButton, Rect, Response, Sense, Stroke, Ui, accesskit::Action, vec2,
};

/// <summary>雙端價格區間。外部可自行顯示標題和已確認值，按住後的預覽只屬於把手。</summary>
#[cfg(feature = "range_slider")]
pub fn range_slider(
    ui: &mut Ui,
    styles: Styles<'_>,
    state: &bricks_components::RangeState<'_>,
) -> (Response, Vec<ScaleChange>) {
    render(ui, styles, state.label(), state.editor())
}
/// <summary>半星評分。按下和放開須在同一個有效的評分控制項內。</summary>
#[cfg(feature = "rate")]
pub fn rate(
    ui: &mut Ui,
    styles: Styles<'_>,
    state: &bricks_components::RatingState<'_>,
) -> (Response, Vec<ScaleChange>) {
    render(ui, styles, state.label(), state.editor())
}
/// <summary>掛載不受版次影響，換主題時保留焦點。</summary>
fn render(
    ui: &mut Ui,
    styles: Styles<'_>,
    label: &str,
    mut editor: ScaleEditor,
) -> (Response, Vec<ScaleChange>) {
    let id = ui.make_persistent_id(("bricks.scale", editor.stamp().map(|s| s.mount())));
    scale_with_palette(
        ui,
        id,
        styles.scope.palette(styles.appearance.mode),
        label,
        &mut editor,
    )
}
/// <summary>兩個滑塊和評分共用方向鍵。水平鍵須依閱讀方向鏡射，垂直鍵永遠以上為增加。</summary>
fn shortcut(key: Key) -> Option<ScaleKey> {
    Some(match key {
        Key::ArrowRight => ScaleKey::Right,
        Key::ArrowLeft => ScaleKey::Left,
        Key::ArrowUp => ScaleKey::Increase,
        Key::ArrowDown => ScaleKey::Decrease,
        Key::Home => ScaleKey::Home,
        Key::End => ScaleKey::End,
        _ => return None,
    })
}
/// <summary>每一端擁有自己的讀屏節點，讀取的是數值，與螢幕上的位置無關。</summary>
fn announce(r: &Response, label: &str, values: (f64, f64, f64, f64), enabled: bool) {
    let (value, min, max, step) = values;
    r.ctx.accesskit_node_builder(r.id, |n| {
        n.set_label(label);
        n.set_role(egui::accesskit::Role::Slider);
        n.set_numeric_value(value);
        n.set_min_numeric_value(min);
        n.set_max_numeric_value(max);
        n.set_numeric_value_step(step);
        if !enabled {
            n.set_read_only();
        } else {
            if value < max {
                n.add_action(Action::Increment);
            }
            if value > min {
                n.add_action(Action::Decrement);
            }
        }
    });
}
#[cfg(feature = "rate")]
/// <summary>原生畫星形。以中心三角扇分割凹多邊形，避免依賴星號字型。</summary>
fn star(p: &egui::Painter, center: Pos2, radius: f32, ink: Ink) {
    let points: [Pos2; 10] = std::array::from_fn(|i| {
        let angle = std::f32::consts::PI * (i as f32 / 5. - 0.5);
        center + vec2(angle.cos(), angle.sin()) * radius * if i % 2 == 0 { 1. } else { 0.46 }
    });
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, ink);
    for point in points {
        mesh.colored_vertex(point, ink);
    }
    for i in 0..10 {
        mesh.add_triangle(0, i + 1, (i + 1) % 10 + 1);
    }
    p.add(mesh);
}

/// <summary>在軌道中線分隔兩個鍵盤焦點。實際拖曳綁定初始把手，不受中線移動影響。</summary>
fn handles(
    ui: &mut Ui,
    id: Id,
    area: Rect,
    value: ScaleValue,
    enabled: bool,
) -> (Response, Option<Response>) {
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    match value {
        #[cfg(feature = "range_slider")]
        ScaleValue::Range(s) => {
            let (a, b) = bricks_components::range_points(s, area.width());
            let middle = area.left() + (a + b) * 0.5;
            let mut left = area;
            let mut right = area;
            left.max.x = middle;
            right.min.x = middle;
            let (first, last) = if s.rtl { (right, left) } else { (left, right) };
            (
                ui.interact(first, id.with("下限"), sense),
                Some(ui.interact(last, id.with("上限"), sense)),
            )
        }
        #[cfg(feature = "rate")]
        ScaleValue::Stars(_) => (ui.interact(area, id, sense), None),
    }
}
/// <summary>同一個繪製回合可含按下、移動、退出與放開，事件必須依原順序處理。</summary>
pub fn scale_with_palette(
    ui: &mut Ui,
    id: Id,
    pal: &SemanticPalette,
    label: &str,
    editor: &mut ScaleEditor,
) -> (Response, Vec<ScaleChange>) {
    let (w, h) = editor.dimensions(ui.available_width());
    let (_, area) = ui.allocate_space(vec2(w, h));
    let ctx = ui.ctx().clone();
    let enabled = editor.enabled() && ui.is_enabled();
    let (first, last) = handles(ui, id, area, editor.value(), enabled);
    let response = |handle: ScaleHandle| {
        if handle == ScaleHandle::Last {
            last.as_ref().unwrap_or(&first)
        } else {
            &first
        }
    };
    let drag_id = id.with("captured");
    let mut drag = ctx
        .data_mut(|data| {
            let held = data.get_temp::<ScaleDrag>(drag_id);
            data.remove::<ScaleDrag>(drag_id);
            held
        })
        .filter(|d| d.preview(*editor).is_some());
    let mut changes = Vec::new();
    let clip = area.intersect(ui.clip_rect());
    if enabled && ctx.input(|i| i.focused) {
        let mut focused = if first.has_focus() {
            Some(ScaleHandle::First)
        } else if last.as_ref().is_some_and(Response::has_focus) {
            Some(ScaleHandle::Last)
        } else {
            None
        };
        if let Some(d) = drag
            && focused != Some(d.handle())
            && !ctx.input(|i| i.key_pressed(Key::Escape))
        {
            drag = None;
        }
        // 只借用輸入佇列，記憶體與焦點操作在返回後執行，避免重入同一把鎖。
        let hovered =
            first.contains_pointer() || last.as_ref().is_some_and(Response::contains_pointer);
        let own = first.is_pointer_button_down_on()
            || last
                .as_ref()
                .is_some_and(Response::is_pointer_button_down_on);
        let mut request = None;
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                match event {
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: true,
                        ..
                    } => {
                        drag = None;
                        if clip.contains(*pos) && (hovered || own) {
                            drag = editor.press(pos.x - area.left(), w);
                            if let Some(d) = drag {
                                focused = Some(d.handle());
                                request = focused;
                            }
                        }
                    }
                    Event::PointerMoved(pos) => {
                        if let Some(d) = &mut drag {
                            d.move_to(*editor, pos.x - area.left(), w);
                            if focused != Some(d.handle()) {
                                focused = Some(d.handle());
                                request = focused;
                            }
                        }
                    }
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: false,
                        ..
                    } => {
                        if let Some(d) = drag.take()
                            && (last.is_some() || clip.contains(*pos))
                            && let Some(change) = d.release(editor, pos.x - area.left(), w)
                        {
                            changes.push(change);
                        }
                    }
                    Event::PointerGone
                    | Event::WindowFocused(false)
                    | Event::Touch {
                        phase: egui::TouchPhase::Cancel,
                        ..
                    }
                    | Event::Key {
                        key: Key::Tab,
                        pressed: true,
                        ..
                    } => {
                        drag = None;
                        request = None;
                        focused = None;
                    }
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } if drag.is_some() => {
                        request = drag.take().map(ScaleDrag::handle);
                        focused = request;
                        return false;
                    }
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } if !modifiers.command && !modifiers.alt && !modifiers.ctrl => {
                        let action = match editor.value() {
                            #[cfg(feature = "range_slider")]
                            ScaleValue::Range(s) => match key {
                                Key::PageUp => Some((ScaleKey::Increase, 4)),
                                Key::PageDown => Some((ScaleKey::Decrease, 4)),
                                _ => shortcut(*key)
                                    .map(|k| (k, if modifiers.shift { s.shift_step } else { 1 })),
                            },
                            #[cfg(feature = "rate")]
                            ScaleValue::Stars(_) => shortcut(*key).map(|k| (k, 1)),
                        };
                        if let Some(handle) = focused
                            && let Some((key, steps)) = action
                        {
                            drag = None;
                            if let Some(change) = editor.key_steps(handle, key, steps) {
                                changes.push(change);
                            }
                            return false;
                        }
                    }
                    _ => {}
                }
                true
            });
            for (r, handle) in [(&first, ScaleHandle::First)]
                .into_iter()
                .chain(last.as_ref().map(|r| (r, ScaleHandle::Last)))
            {
                input.consume_accesskit_action_requests(r.id, |request| {
                    let key = match request.action {
                        Action::Increment => ScaleKey::Increase,
                        Action::Decrement => ScaleKey::Decrease,
                        _ => return false,
                    };
                    drag = None;
                    if let Some(c) = editor.key(handle, key) {
                        changes.push(c);
                    }
                    true
                });
            }
        });
        if let Some(handle) = request {
            response(handle).request_focus();
        }
        if let Some(handle) = focused {
            // 否則宿主可能在第一個方向鍵之後把焦點移到相鄰控制項。
            ctx.memory_mut(|m| {
                m.set_focus_lock_filter(
                    response(handle).id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: drag.is_some(),
                        ..Default::default()
                    },
                )
            });
        }
        if let Some(d) = drag {
            ctx.data_mut(|data| data.insert_temp(drag_id, d));
        }
    } else {
        drag = None;
    }
    let visible = drag
        .and_then(|d| d.preview(*editor))
        .unwrap_or_else(|| editor.value());
    let painter = ui.painter_at(area);
    let accent = color(pal.accent);
    match visible {
        #[cfg(feature = "range_slider")]
        ScaleValue::Range(s) => {
            let (a, b) = bricks_components::range_points(s, w);
            let (lo, hi) = s.range();
            let pad = (w * 0.2).min(12.);
            let lane = area.shrink2(vec2(pad, 0.));
            let point = |x| area.left_center() + vec2(x, 0.);
            painter.line_segment(
                [lane.left_center(), lane.right_center()],
                Stroke::new(7_f32, color(pal.neutral)),
            );
            painter.line_segment(
                [point(a), point(b)],
                Stroke::new(7_f32, if enabled { accent } else { color(pal.edge) }),
            );
            let (low, high) = s.bounds();
            for &mark in s.marks() {
                let ratio = ((f64::from(mark) - f64::from(low))
                    / (f64::from(high) - f64::from(low))) as f32;
                let x = pad + lane.width() * if s.rtl { 1. - ratio } else { ratio };
                painter.circle_filled(point(x), 1.5, color(pal.surface));
            }
            for (handle, name, x, value) in [
                (ScaleHandle::First, "下限", a, lo),
                (ScaleHandle::Last, "上限", b, hi),
            ] {
                let r = response(handle);
                if enabled && (r.has_focus() || r.hovered()) {
                    painter.circle_stroke(point(x), 11., Stroke::new(2_f32, accent));
                }
                let (min, max) = s.limits(handle.thumb());
                painter.circle(
                    point(x),
                    8.,
                    color(pal.surface),
                    Stroke::new(3_f32, if enabled { accent } else { color(pal.edge) }),
                );
                announce(
                    r,
                    &format!("{label} · {name}"),
                    (value.into(), min.into(), max.into(), s.step().into()),
                    enabled,
                );
            }
        }
        #[cfg(feature = "rate")]
        ScaleValue::Stars(s) => {
            let count = s.max_tenths() / 10;
            let unit = w / f32::from(count);
            for i in 0..count {
                let index = if s.rtl { count - i - 1 } else { i };
                let point = area.left_center() + vec2((f32::from(index) + 0.5) * unit, 0.);
                let radius = unit * 0.42;
                star(&painter, point, radius, color(pal.line_strong));
                let filled = s.value_tenths().saturating_sub(i * 10).min(10);
                if filled > 0 {
                    let mut mask = Rect::from_center_size(point, vec2(unit, unit));
                    if filled == 5 {
                        if s.rtl {
                            mask.min.x = point.x;
                        } else {
                            mask.max.x = point.x;
                        }
                    }
                    star(
                        &painter.with_clip_rect(mask.intersect(clip)),
                        point,
                        radius,
                        Ink::from_rgb(245, 162, 17),
                    );
                }
            }
            if enabled && first.has_focus() {
                painter.rect_stroke(
                    area,
                    9,
                    Stroke::new(1.5_f32, accent),
                    egui::StrokeKind::Inside,
                );
            }
            announce(
                &first,
                label,
                (
                    f64::from(s.value_tenths()) / 10.,
                    0.,
                    f64::from(count),
                    if s.allow_half { 0.5 } else { 1. },
                ),
                enabled,
            );
        }
    }
    if !changes.is_empty() {
        ctx.request_repaint();
    }
    (
        if let Some(end) = last {
            first.union(end)
        } else {
            first
        },
        changes,
    )
}
