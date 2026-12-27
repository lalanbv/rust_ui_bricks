//! 同一列的查閱與核取分開。按鍵先依目前列解析，再交還框架處理其他輸入。
use super::*;
use bricks_adapters::tooltip::TooltipHandle;
use bricks_components::TooltipPlan;
use bricks_workbench::{Detail, RowIntent, RowKey};

#[derive(Default)]
pub(super) struct Rows {
    pub(super) hint: TooltipHandle,
    pub(super) plan: TooltipPlan,
    pub(super) walk: RecordWalk,
    pub(super) restore: Option<MountId>,
    pub(super) focused: Option<MountId>,
}

impl Rows {
    /// <summary>在同一列內先處理鍵盤，再判斷點擊。按住空白或確認鍵不重複提交。</summary>
    pub(super) fn entry(
        &mut self,
        ui: &mut egui::Ui,
        view: &BricksUi<'_>,
        item: ListRow<'_>,
        r: RowIntent,
        colors: RowPalette,
        event: &mut Option<RowEvent>,
    ) {
        let mount = r.mount();
        let choice = view.choice_id(mount);
        // 個別控制項的焦點記憶可能早於原生視窗啟用。背景排版不應吃掉待復焦的列。
        let window_focused = ui.input(|i| i.focused);
        let was_choice = window_focused && ui.memory(|m| m.has_focus(choice));

        let (check, button) = item.show(ui, choice, colors);
        ui.ctx().accesskit_node_builder(button.id, |n| {
            n.set_label(format!("查閱 PK-{} 明細", r.key))
        });
        if self.restore == Some(mount) && button.enabled() && window_focused {
            // 重新啟用視窗時若使用者已指向其他控制項，舊復焦請求必須讓位。
            if !ui.input(|i| i.pointer.any_pressed() || i.key_pressed(Key::Tab)) {
                button.request_focus();
                button.scroll_to_me(None);
            }
            self.restore = None;
        }
        // 遮罩出現當輪，背景列可能還留有上一幀的焦點，不能先取走面板按鍵。
        let active = button.enabled() && (button.has_focus() || check.has_focus() || was_choice);
        if active {
            self.focused = Some(mount);
            let focused_id = if check.has_focus() { choice } else { button.id };
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    focused_id,
                    egui::EventFilter {
                        escape: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                )
            });
            ui.input_mut(|input| {
                input.events.retain(|e| {
                    let egui::Event::Key {
                        key,
                        modifiers: m,
                        pressed: true,
                        repeat,
                        ..
                    } = e
                    else {
                        return true;
                    };
                    if m.alt {
                        return true;
                    }
                    let op = match key {
                        Key::A if (m.command || m.ctrl) && !m.shift => RowKey::All,
                        _ if m.command || m.ctrl => return true,
                        Key::ArrowDown => RowKey::Down(m.shift),
                        Key::ArrowUp => RowKey::Up(m.shift),
                        Key::Enter => RowKey::Open,
                        Key::Space => RowKey::Toggle(m.shift),
                        Key::Escape => RowKey::Reset,
                        _ => return true,
                    };
                    if !repeat || matches!(op, RowKey::Up(false) | RowKey::Down(false)) {
                        event.get_or_insert(RowEvent::Key(r, op));
                    }
                    false
                });
            });
        }
        // 指標按下與放開需落在同一個有效控制項。鍵盤已於上方處理。
        if ListRow::activated(&button)
            && (button.clicked_by(egui::PointerButton::Primary)
                || !ui.input(|i| i.key_down(Key::Space) || i.key_down(Key::Enter)))
        {
            event.get_or_insert(RowEvent::Key(r, RowKey::Open));
        } else if ListRow::activated(&check)
            && !ui.input(|i| i.key_down(Key::Space) || i.key_down(Key::Enter))
        {
            event.get_or_insert(RowEvent::Key(
                r,
                RowKey::Toggle(ui.input(|i| i.modifiers.shift)),
            ));
        }
    }
}

/// <summary>背景輸入停用。按鍵只在關閉與複製間循環，縮小視窗時可捲動閱讀。</summary>
pub(super) fn modal(
    rows: &mut Rows,
    ctx: &Context,
    view: &BricksUi<'_>,
    d: Detail,
) -> Option<RowEvent> {
    let mut event = None;
    ctx.input_mut(|input| {
        input.events.retain(|e| {
            let egui::Event::Key {
                key,
                pressed: true,
                repeat,
                ..
            } = e
            else {
                return true;
            };
            let op = match key {
                Key::Escape if *repeat || rows.hint.dismiss(false) => return false,
                Key::Escape => RowEvent::Close(d.id),
                Key::Tab => RowEvent::Tab(d.id),
                Key::Enter | Key::Space => d.activate(),
                _ => return true,
            };
            if !repeat {
                event.get_or_insert(op);
            }
            false
        })
    });
    let o = view.tokens.overlay;
    egui::Modal::new(Id::new(("record-info", d.id)))
        .frame(
            Frame::new()
                .fill(color(o.panel_background))
                .inner_margin(o.pad_px as f32)
                .corner_radius(o.radius_px as f32),
        )
        .backdrop_color(color(o.backdrop))
        .show(ctx, |ui| {
            view.dialog(ui, |ui| {
                ui.set_width((ctx.content_rect().width() - 74.).clamp(190., 380.));
                ctx.accesskit_node_builder(ui.id(), |n| {
                    n.set_role(egui::accesskit::Role::Dialog);
                    n.set_modal();
                    n.set_label("印件明細");
                });
                ui.small("印件明細");
                ui.heading(d.info.row.title);
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 204.).max(70.))
                    .show(ui, |ui| {
                        for (k, v) in d.fields() {
                            ui.horizontal_wrapped(|ui| {
                                ui.add_sized([74., 25.], egui::Label::new(k));
                                ui.strong(v);
                            });
                        }
                    });
                ui.separator();
                let copy = ui
                    .horizontal_wrapped(|ui| {
                        let close = ui.button("關閉  Esc");
                        let copy = view.dialog_action(ui, d.copy_label());
                        if d.copy_focus {
                            copy.request_focus();
                        } else {
                            close.request_focus();
                        }
                        if close.clicked() {
                            event = Some(RowEvent::Close(d.id));
                        }
                        if copy.clicked() {
                            event = Some(RowEvent::Copy(d.id));
                        }
                        copy
                    })
                    .inner;
                rows.plan = view.measured_tooltip(ui, &copy, &rows.hint, d.copy_hint(), false);
                if rows.plan == TooltipPlan::Inline {
                    ui.label(d.copy_hint().text);
                }
                ui.label(d.feedback());
            });
        });
    event
}
