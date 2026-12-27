//! 原生分段控制器與步進器。每一組只有一個循序焦點，按住狀態以掛載區隔。
use super::color;
use bricks_components::{
    AdjustAction as Action, AdjustEditor, AdjustHold, Adjustment, style::Styles,
    tokens::palette::SemanticPalette,
};
use egui::{
    Align2, Event, FontId, Key, PointerButton, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2,
};
use std::time::Duration;

/// <summary>用同一組標籤建立自動換向的分段欄。窄欄以直排保留足夠的命中區。</summary>
#[cfg(feature = "segmented_control")]
pub fn segmented_control(
    ui: &mut Ui,
    styles: Styles<'_>,
    label: &str,
    state: &bricks_components::SegmentState<'_>,
) -> (Response, Vec<Adjustment>) {
    adjust_with_palette(
        ui,
        styles.scope.palette(styles.appearance.mode),
        state.editor(label),
        FontId::proportional(1.),
        9,
    )
}
/// <summary>原生整數步進器。依序將所有變更交給狀態，支援滑鼠長按與方向鍵連發。</summary>
#[cfg(feature = "number_stepper")]
pub fn number_stepper(
    ui: &mut Ui,
    styles: Styles<'_>,
    state: &bricks_components::NumberState<'_>,
) -> (Response, Vec<Adjustment>) {
    adjust_with_palette(
        ui,
        styles.scope.palette(styles.appearance.mode),
        state.editor(),
        FontId::proportional(1.),
        9,
    )
}

/// <summary>上下鍵對數字是增減，對直排選項則是前後切換。水平鏡射由核心處理。</summary>
fn shortcut(key: Key, number: bool) -> Option<Action> {
    Some(match key {
        Key::ArrowLeft => Action::Left,
        Key::ArrowRight => Action::Right,
        Key::ArrowDown if number => Action::Previous,
        Key::ArrowUp if number => Action::Next,
        Key::ArrowDown => Action::Next,
        Key::ArrowUp => Action::Previous,
        Key::Home => Action::First,
        Key::End => Action::Last,
        _ => return None,
    })
}

/// <summary>自訂桌面主題與輕量適配器共用事件、無障礙節點和繪製，僅由外部指定色盤、字形與圓角。</summary>
pub fn adjust_with_palette(
    ui: &mut Ui,
    pal: &SemanticPalette,
    mut editor: AdjustEditor<'_>,
    face: FontId,
    radius: u8,
) -> (Response, Vec<Adjustment>) {
    let ctx = ui.ctx().clone();
    let number = editor.limits().is_some();
    let id = ui.make_persistent_id(("bricks.adjust", editor.stamp().mount(), number));
    let armed = id.with("hold");
    let enabled = ui.is_enabled() && editor.enabled();
    let (w, h) = editor.dimensions(ui.available_width().floor() as i32);
    let (_, rect) = ui.allocate_space(vec2(w as f32, h as f32));
    let mut response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let mut changes = Vec::new();
    let hit = |p: egui::Pos2| {
        let local = p - rect.min;
        editor.hit(w, (local.x, local.y))
    };
    let hover = response.hover_pos().and_then(hit).filter(|_| enabled);
    let mut held = ctx.data_mut(|d| {
        let last = d.get_temp::<AdjustHold>(armed);
        d.remove::<AdjustHold>(armed);
        last
    });
    if !enabled {
        response.surrender_focus();
    } else if ctx.input(|i| i.focused) {
        let (now, pressed, release, down) = ctx.input(|i| {
            // 同一幀放開時 press_origin 可能已被重設，從原始按鍵取得座標。
            let press = i.events.iter().rev().find_map(|e| match e {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } => Some(*pos),
                _ => None,
            });
            (
                (i.time * 1000.) as u64,
                press,
                i.pointer.primary_released(),
                i.pointer.primary_down(),
            )
        });
        if let Some(pos) = pressed {
            held = None;
            if rect.contains(pos) && response.contains_pointer() {
                response.request_focus();
                held = hit(pos).and_then(|a| AdjustHold::new(&editor, a, now));
            }
        }
        if let Some(mut hold) = held {
            if release {
                if response.clicked_by(PointerButton::Primary)
                    && let Some(c) = hold.release(&mut editor, hover)
                {
                    changes.push(c);
                }
            } else if down && response.is_pointer_button_down_on() && hold.current(&editor, hover) {
                if let Some(c) = hold.tick(&mut editor, hover, now) {
                    changes.push(c);
                }
                if let Some(ms) = hold.wait(&editor, now) {
                    ctx.request_repaint_after(Duration::from_millis(ms));
                }
                ctx.data_mut(|d| d.insert_temp(armed, hold));
            }
        }
        if response.has_focus() {
            ctx.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                )
            });
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    if let Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } = e
                        && !modifiers.command
                        && !modifiers.ctrl
                        && !modifiers.alt
                        && let Some(action) = shortcut(*key, number)
                    {
                        if let Some(c) = editor.act(action) {
                            changes.push(c);
                        }
                        return false;
                    }
                    true
                })
            });
        }
        // 輔助操作也走同一個受控入口，不直接更改應用資料。
        ctx.input_mut(|input| {
            input.consume_accesskit_action_requests(id, |request| {
                let action = match request.action {
                    egui::accesskit::Action::Increment => Action::Next,
                    egui::accesskit::Action::Decrement => Action::Previous,
                    _ => return false,
                };
                if let Some(c) = editor.act(action) {
                    changes.push(c);
                }
                true
            });
        });
    }
    if !changes.is_empty() {
        response.mark_changed();
    }
    ctx.accesskit_node_builder(id, |n| {
        use egui::accesskit::{Action, Role};
        n.set_label(editor.label());
        if let Some((min, max, step)) = editor.limits() {
            n.set_role(Role::SpinButton);
            n.set_min_numeric_value(min.into());
            n.set_max_numeric_value(max.into());
            n.set_numeric_value_step(step.into());
            n.set_numeric_value(editor.value().into());
        } else if let Some(value) = editor.selection() {
            n.set_role(Role::RadioGroup);
            n.set_value(value);
        }
        if !enabled {
            n.set_disabled();
        } else {
            if editor
                .limits()
                .is_none_or(|(_, max, _)| editor.value() < max)
            {
                n.add_action(Action::Increment);
            }
            if editor
                .limits()
                .is_none_or(|(min, _, _)| editor.value() > min)
            {
                n.add_action(Action::Decrement);
            }
        }
    });
    let painter = ui.painter_at(rect);
    editor.tiles(w, pal, enabled && response.has_focus(), hover, |tile| {
        let (x, y, width, height) = tile.bounds;
        let area = Rect::from_min_size(
            rect.min + vec2(x as f32, y as f32),
            vec2(width as f32, height as f32),
        );
        let r = tile.radius.min(if radius == 0 {
            0
        } else {
            radius.saturating_add(tile.radius.saturating_sub(9))
        });
        if tile.elevated {
            painter.add(
                egui::epaint::Shadow {
                    offset: [0, 2],
                    blur: 5,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(28),
                }
                .as_shape(area, r),
            );
        }
        if let Some(fill) = tile.fill {
            painter.rect_filled(area, r, color(fill));
        }
        if let Some(ink) = tile.ring {
            painter.rect_stroke(
                area,
                r,
                Stroke::new(1.5_f32, color(ink)),
                StrokeKind::Inside,
            );
        }
        if !tile.text.is_empty() {
            let (point, align) = match tile.align {
                core::fmt::Alignment::Left => (area.left_center(), Align2::LEFT_CENTER),
                core::fmt::Alignment::Right => (area.right_center(), Align2::RIGHT_CENTER),
                core::fmt::Alignment::Center => (area.center(), Align2::CENTER_CENTER),
            };
            painter
                .with_clip_rect(area.intersect(painter.clip_rect()))
                .text(
                    point,
                    align,
                    tile.text,
                    FontId::new(tile.size * face.size, face.family.clone()),
                    color(tile.ink),
                );
        }
    });
    (response, changes)
}
