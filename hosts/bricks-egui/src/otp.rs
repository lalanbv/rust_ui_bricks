//! 驗證碼只有一個鍵盤停駐點。展廳及按需版本使用同一套按鍵及貼上規則。
use crate::color;
use bricks_components::{
    Component, Interaction, OtpChange, OtpLayout, OtpState, behavior::OtpEngine, style::Styles,
};
use egui::{
    Align2, Context, Event, FontId, Id, ImeEvent, Key, Rect, Response, Sense, Stroke, StrokeKind,
    Ui, vec2,
};

/// <summary>只由目前有焦點的驗證欄消費已提交的文字。預編輯不寫入，組字中不攔截方向鍵及退格。</summary>
pub fn otp_events<const N: usize>(ctx: &Context, id: Id, slots: &mut OtpEngine<N>) {
    if slots.disabled || !ctx.memory(|m| m.has_focus(id)) || !ctx.input(|i| i.focused) {
        return;
    }
    ctx.memory_mut(|m| {
        m.set_focus_lock_filter(
            id,
            egui::EventFilter {
                horizontal_arrows: true,
                ..Default::default()
            },
        )
    });
    let key = id.with("otp-preedit");
    let mut composing = ctx.data(|d| d.get_temp(key)).unwrap_or(false);
    ctx.input_mut(|input| {
        input.events.retain(|event| {
            match event {
                Event::Ime(ImeEvent::Preedit(text)) => composing = !text.is_empty(),
                Event::Ime(ImeEvent::Enabled | ImeEvent::Disabled) => composing = false,
                Event::Ime(ImeEvent::Commit(text)) => {
                    composing = false;
                    slots.paste(text);
                }
                Event::Text(text) | Event::Paste(text) if !composing => {
                    slots.paste(text);
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.is_none() && !composing => match key {
                    Key::Backspace => {
                        slots.backspace();
                    }
                    Key::Delete => {
                        slots.delete();
                    }
                    Key::ArrowLeft => {
                        slots.move_left();
                    }
                    Key::ArrowRight => {
                        slots.move_right();
                    }
                    Key::Home => {
                        slots.focus_slot(0);
                    }
                    Key::End => {
                        slots.focus_slot(slots.slot_count() - 1);
                    }
                    _ => return true,
                },
                _ => return true,
            }
            false
        })
    });
    ctx.data_mut(|d| d.insert_temp(key, composing));
}

/// <summary>建立一個分格驗證欄。以掛載作為固定身分，回傳本輪候選，應用自行處理完成通知。</summary>
pub fn otp_input<const N: usize>(
    ui: &mut Ui,
    styles: Styles<'_>,
    label: &str,
    state: &OtpState<N>,
) -> (Response, Option<OtpChange<N>>) {
    let spec = state.spec(label, "");
    let id = ui.make_persistent_id(("bricks.otp", spec.mount));
    let ctx = ui.ctx().clone();
    let layout = OtpLayout::new(spec.slot_count, ui.available_width());
    let (w, h) = layout.size();
    let enabled = ui.is_enabled() && !spec.disabled;
    let label_row = ui.label(label);
    let (_, rect) = ui.allocate_space(vec2(w, h));
    let response = ui
        .interact(
            rect,
            id,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        )
        .labelled_by(label_row.id);
    // 重新發送後，舊的焦點和未提交組字不可跨挑戰流入新欄位。
    let replaced = ctx.data_mut(|data| {
        let key = id.with("otp-challenge");
        let previous = data.get_temp::<bricks_components::EditStamp>(key);
        data.insert_temp(key, state.challenge());
        previous.is_some_and(|old| old != state.challenge())
    });
    if !enabled || replaced {
        response.surrender_focus();
    } else if response.clicked() {
        response.request_focus();
    }
    let focused = enabled && response.has_focus();
    if !focused || response.gained_focus() {
        ctx.data_mut(|d| d.remove::<bool>(id.with("otp-preedit")));
    }
    let mut candidate = *state.slots();
    let change = if focused {
        state.editor().and_then(|mut editor| {
            editor.edit(|slots| {
                if response.clicked()
                    && let Some(p) = response.interact_pointer_pos()
                {
                    let offset = p - rect.min;
                    if let Some(slot) = layout.hit(offset.x, offset.y) {
                        slots.focus_slot(slot);
                    }
                }
                otp_events(&ctx, id, slots);
                candidate = *slots;
            })
        })
    } else {
        None
    };
    let pal = styles.scope.palette(styles.appearance.mode);
    let paint = spec.style(
        styles,
        Interaction {
            disabled: !enabled,
            ..Default::default()
        },
    );
    let accent = color(pal.accent);
    let painter = ui.painter_at(rect);
    for i in 0..N {
        let Some((x, y, width, height)) = layout.cell(i) else {
            continue;
        };
        let slot = Rect::from_min_size(rect.min + vec2(x, y), vec2(width, height));
        let active = focused && candidate.active_slot() == i;
        if active {
            painter.rect_filled(slot.expand(3.), 17., accent.gamma_multiply(0.15));
        }
        let edge = if active { accent } else { color(paint.border) };
        painter.rect(
            slot,
            14.,
            color(paint.background),
            Stroke::new(1_f32, edge),
            StrokeKind::Inside,
        );
        let mid = slot.center();
        if let Some(ch) = candidate.slot_char(i) {
            painter.text(
                mid,
                Align2::CENTER_CENTER,
                ch,
                FontId::proportional(18.),
                color(paint.foreground),
            );
        } else if active {
            painter.vline(mid.x, mid.y - 8. ..=mid.y + 8., Stroke::new(1_f32, accent));
        }
    }
    ctx.accesskit_node_builder(id, |node| {
        node.set_role(egui::accesskit::Role::PasswordInput);
        node.set_label(label);
        node.set_description(format!(
            "共 {N} 碼，已輸入 {} 碼，第 {} 格",
            candidate.filled_count(),
            candidate.active_slot() + 1
        ));
        if !enabled {
            node.set_disabled();
        }
    });
    (response, change)
}
