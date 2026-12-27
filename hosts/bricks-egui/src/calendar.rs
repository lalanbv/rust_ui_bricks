//! 單一鍵盤停駐點的原生月曆。滑鼠和鍵盤走同一個受控編輯器。
use super::color;
use bricks_components::{
    CalendarAction as Action, CalendarChange, CalendarState, EditStamp,
    behavior::{CalendarNavKey as Nav, CivilDate},
    style::Styles,
};
use egui::{Align2, Event, FontId, Key, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2};

/// <summary>單日月曆。以原順序將本輪的變更交回狀態。</summary>
#[cfg(feature = "date_picker")]
pub fn date_picker(
    ui: &mut Ui,
    styles: Styles<'_>,
    label: &str,
    state: &bricks_components::DateState,
) -> (Response, Vec<CalendarChange>) {
    standard(ui, styles, label, state)
}
/// <summary>區間月曆。新起點不覆寫正式值，按退出鍵取消草稿。</summary>
#[cfg(feature = "date_range_picker")]
pub fn date_range_picker(
    ui: &mut Ui,
    styles: Styles<'_>,
    label: &str,
    state: &bricks_components::DateRangeState,
) -> (Response, Vec<CalendarChange>) {
    standard(ui, styles, label, state)
}

/// <summary>輕量入口不依賴展廳的字型和材質，外部介面可用相同的語義色盤。</summary>
fn standard<const RANGE: bool>(
    ui: &mut Ui,
    styles: Styles<'_>,
    label: &str,
    state: &CalendarState<RANGE>,
) -> (Response, Vec<CalendarChange>) {
    let pal = styles.scope.palette(styles.appearance.mode);
    calendar_with_palette(
        ui,
        pal,
        label,
        state,
        FontId::proportional(1.),
        |ui, rect| {
            ui.painter().rect(
                rect,
                20.,
                color(pal.surface),
                Stroke::new(1_f32, color(pal.line)),
                StrokeKind::Inside,
            );
        },
    )
}

/// <summary>換頁鍵加上 Shift（上檔鍵）跨年，普通換頁鍵跨月。</summary>
fn action(key: Key, shift: bool, date: CivilDate) -> Option<Action> {
    Some(match key {
        Key::PageUp | Key::PageDown if shift => Action::Year {
            forward: key == Key::PageDown,
        },
        Key::Enter | Key::Space => Action::Pick(date),
        Key::Escape => Action::Cancel,
        key => Action::Move(match key {
            Key::ArrowLeft => Nav::Left,
            Key::ArrowRight => Nav::Right,
            Key::ArrowUp => Nav::Up,
            Key::ArrowDown => Nav::Down,
            Key::Home => Nav::Home,
            Key::End => Nav::End,
            Key::PageUp => Nav::PageUp,
            Key::PageDown => Nav::PageDown,
            _ => return None,
        }),
    })
}

/// <summary>記住按下時的日期、掛載與版次，換月或回填後的放開不觸發另一格。</summary>
pub fn calendar_with_palette<const RANGE: bool>(
    ui: &mut Ui,
    pal: &bricks_tokens::palette::SemanticPalette,
    label: &str,
    state: &CalendarState<RANGE>,
    face: FontId,
    card: impl FnOnce(&Ui, Rect),
) -> (Response, Vec<CalendarChange>) {
    let ctx = ui.ctx().clone();
    let id = ui.make_persistent_id(("bricks.calendar", state.mount()));
    let enabled = ui.is_enabled() && state.enabled();
    let width = ui.available_width().clamp(0., 480.).floor() as i32;
    let (_, rect) = ui.allocate_space(vec2(width as f32, 288.));
    let response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let mut editor = state.editor();
    let mut changes = Vec::new();
    let armed = id.with("press");
    let hit = |p: egui::Pos2| {
        let local = p - rect.min;
        editor.hit(width, (local.x, local.y))
    };
    let hover = response.hover_pos().and_then(hit).filter(|_| enabled);
    let mut pick = None;
    if !enabled {
        response.surrender_focus();
        ctx.data_mut(|d| d.remove::<(EditStamp, Action)>(armed));
    } else {
        let (press, release) =
            ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released()));
        if press {
            // 快速點按在同一輪內已放開，框架此時會清掉持續按住的起點。
            // 使用本輪主要按鍵最後一次按下的位置，仍須通過框架點擊與版次檢查。
            let pressed = ctx
                .input(|i| {
                    i.events.iter().rev().find_map(|event| {
                        if let Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            ..
                        } = event
                        {
                            Some(*pos)
                        } else {
                            None
                        }
                    })
                })
                .filter(|p| rect.contains(*p) && response.contains_pointer())
                .and_then(hit);
            ctx.data_mut(|d| {
                d.remove::<(EditStamp, Action)>(armed);
                if let Some(target) = pressed {
                    d.insert_temp(armed, (editor.stamp(), target));
                }
            });
        }
        if release {
            let origin = ctx.data_mut(|d| {
                let saved = d.get_temp::<(EditStamp, Action)>(armed);
                d.remove::<(EditStamp, Action)>(armed);
                saved
            });
            if response.clicked_by(egui::PointerButton::Primary) {
                response.request_focus();
                pick = response
                    .interact_pointer_pos()
                    .and_then(hit)
                    .filter(|a| origin == Some((editor.stamp(), *a)));
            }
        }
    }
    if let Some(change) = pick.and_then(|a| editor.act(a).ok()) {
        changes.push(change);
    }
    let focused = enabled && response.has_focus();
    if focused {
        ctx.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                    ..Default::default()
                },
            )
        });
        ctx.input_mut(|i| {
            i.events.retain(|event| {
                if let Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } = event
                    && !modifiers.command
                    && !modifiers.ctrl
                    && !modifiers.alt
                    && let Some(input) = action(*key, modifiers.shift, editor.calendar().focused)
                {
                    if *repeat && matches!(input, Action::Pick(_) | Action::Cancel) {
                        return false;
                    }
                    if let Ok(change) = editor.act(input) {
                        changes.push(change);
                    } else if input == Action::Cancel {
                        return true;
                    }
                    return false;
                }
                true
            })
        });
    }
    card(ui, rect);
    let painter = ui.painter_at(rect);
    editor.tiles(width, pal, focused, hover, |tile| {
        let (x, y, w, h) = tile.bounds;
        let b = Rect::from_min_size(
            rect.min + vec2(x as f32, y as f32),
            vec2(w as f32, h as f32),
        );
        if let Some(fill) = tile.fill {
            painter.rect_filled(b, tile.radius, color(fill));
        }
        if let Some(ring) = tile.ring {
            painter.rect_stroke(
                b.shrink(1.5),
                tile.radius,
                Stroke::new(1.5_f32, color(ring)),
                StrokeKind::Inside,
            );
        }
        painter
            .with_clip_rect(b.intersect(painter.clip_rect()))
            .text(
                b.center(),
                Align2::CENTER_CENTER,
                tile.text,
                FontId::new(tile.font_size * face.size, face.family.clone()),
                color(tile.ink),
            );
    });
    let view = editor.calendar();
    ctx.accesskit_node_builder(id, |node| {
        node.set_role(egui::accesskit::Role::DateInput);
        node.set_label(label);
        let current = view.focused;
        let date = |day: CivilDate| format!("{} 年 {} 月 {} 日", day.year, day.month, day.day);
        node.set_description(format!(
            "目前 {}，方向鍵移動，換頁切月，確認選取，退出取消",
            date(current)
        ));
        if let Some(start) = view.selected_start {
            node.set_value(match view.selected_end {
                Some(end) if RANGE => format!("{} 至 {}", date(start), date(end)),
                None => format!("暫選 {}，請選擇結束日", date(start)),
                _ => date(start),
            });
        }
        if !enabled {
            node.set_disabled();
        }
    });
    (response, changes)
}
