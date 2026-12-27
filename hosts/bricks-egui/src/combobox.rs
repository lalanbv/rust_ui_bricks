//! 搜尋框只交付一次操作。應用將操作交給共用狀態，外部查詢可在回合外完成。
use super::{Component, Interaction, Response, Styles, Ui, color, field_paint};
use crate::composition::Composition;
use bricks_components::{
    ComboboxAction as Action, ComboboxState, Proposal, behavior::ComboboxOption,
};
use egui::{Key, Modifiers};

/// <summary>以掛載識別保存編輯器和組字副本。摘要與查詢文字分離，候選以資料鍵交付。</summary>
pub fn combobox(
    ui: &mut Ui,
    styles: Styles<'_>,
    label: &str,
    summary: &str,
    state: &ComboboxState<String>,
    rows: &[ComboboxOption<'_>],
) -> (Response, Option<Proposal<Action<String>>>) {
    let spec = state.spec(label, summary);
    let ctx = ui.ctx().clone();
    let id = ui.make_persistent_id(("bricks.combobox", spec.mount));
    let mut composition = ctx
        .data_mut(|d| d.remove_temp::<Composition>(id))
        .unwrap_or_default();
    let enabled = ui.is_enabled() && state.enabled();
    let mut draft = state.query().to_owned();
    let composing = composition.begin(&ctx, &[(id, &draft)]);
    let mut action = None;
    if enabled && !composing && ctx.memory(|m| m.has_focus(id)) {
        action = ctx.input_mut(|i| {
            let mut key = |k| i.consume_key(Modifiers::NONE, k);
            if (spec.expanded || spec.unresolved) && key(Key::Escape) {
                Some(Action::Cancel)
            } else if spec.expanded && state.page().blocks_selection() {
                // 佔用搜尋導覽鍵，避免穿透至外層。只有失敗後的新確認才發出重試。
                let enter = key(Key::Enter);
                key(Key::ArrowDown);
                key(Key::ArrowUp);
                (enter && state.page().retryable()).then_some(Action::Open)
            } else if key(Key::ArrowDown) {
                Some(if spec.expanded {
                    Action::Next
                } else {
                    Action::Open
                })
            } else if key(Key::ArrowUp) {
                Some(if spec.expanded {
                    Action::Previous
                } else {
                    Action::Open
                })
            } else if key(Key::Enter) {
                Some(if spec.expanded {
                    Action::Confirm
                } else {
                    Action::Open
                })
            } else {
                None
            }
        });
    }
    let response = ui
        .scope(|ui| {
            let paint = spec.style(
                styles,
                Interaction {
                    disabled: !enabled,
                    focus_visible: true,
                    ..Default::default()
                },
            );
            field_paint(ui, paint);
            let title = ui.label(label);
            composition.edit(&ctx, id, &mut draft, |text| {
                ui.add_enabled(
                    enabled,
                    egui::TextEdit::singleline(text)
                        .id(id)
                        .desired_width(f32::INFINITY)
                        .hint_text(if spec.unresolved { label } else { summary })
                        .text_color(color(paint.foreground)),
                )
                .labelled_by(title.id)
            })
        })
        .inner;
    composition.check_focus(&ctx);
    ctx.data_mut(|d| d.insert_temp(id, composition));
    let pending = spec.expanded || spec.unresolved;
    if response.has_focus() {
        ctx.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: pending,
                    ..Default::default()
                },
            )
        });
    }
    if enabled && draft != spec.input_text {
        action = Some(Action::Input(draft));
    } else if enabled
        && !composing
        && pending
        && response.lost_focus()
        && ctx.memory(|m| m.focused().is_none())
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        action = Some(Action::Cancel);
    } else if response.clicked() && !spec.expanded && !composing {
        action = Some(Action::Open);
    }
    let mut open = enabled && spec.expanded;
    if open && !composing && !matches!(action, Some(Action::Cancel)) {
        let palette = styles.scope.palette(styles.appearance.mode);
        let frame = egui::Frame::popup(ui.style())
            .inner_margin(6)
            .fill(color(palette.surface))
            .corner_radius(10);
        egui::Popup::from_response(&response)
            .open_bool(&mut open)
            .width(response.rect.width())
            .frame(frame)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width((response.rect.width() - 12.).max(1.));
                ui.visuals_mut().override_text_color = Some(color(palette.text));
                egui::ScrollArea::vertical()
                    .animated(false)
                    .max_height(196.)
                    .show(ui, |ui| {
                        let mut count = 0;
                        for (index, item) in rows
                            .iter()
                            .enumerate()
                            .filter(|(_, item)| state.visible(item))
                        {
                            count += 1;
                            let selected = state.confirmed() == item.id;
                            let active = state.active_key() == Some(item.id);
                            let title = format!("{}  {}", item.label, item.secondary);
                            let row = ui
                                .push_id((item.id, index), |ui| {
                                    let button = egui::Button::new(&title)
                                        .selected(
                                            active || (selected && state.active_key().is_none()),
                                        )
                                        .min_size(egui::vec2(ui.available_width(), 32.))
                                        .wrap();
                                    ui.add_enabled(item.enabled, button)
                                })
                                .inner;
                            ctx.accesskit_node_builder(row.id, |node| {
                                node.set_role(egui::accesskit::Role::ListBoxOption);
                                node.set_label(title);
                                node.set_selected(selected);
                            });
                            if row.clicked() && action.is_none() {
                                action = Some(Action::Choose(item.id));
                            }
                            if active && item.enabled {
                                // 使用相對座標，避免滾輪瀏覽清單時又被拉回活動列。
                                let y = (row.rect.top() - ui.min_rect().top()).round();
                                let target =
                                    (state.stamp(), y, row.rect.size(), ui.clip_rect().size());
                                if ctx.data(|data| data.get_temp(id)) != Some(target) {
                                    let oversized = row.rect.height() > ui.clip_rect().height();
                                    row.scroll_to_me(oversized.then_some(egui::Align::TOP));
                                    ctx.data_mut(|data| data.insert_temp(id, target));
                                }
                            }
                        }
                        if count == 0 {
                            ui.label(state.page().message());
                            if state.page().retryable()
                                && ui.button("重試").clicked()
                                && action.is_none()
                            {
                                action = Some(Action::Open);
                                response.request_focus();
                            }
                        }
                    });
            });
    }
    if state.enabled()
        && spec.expanded
        && action.is_none()
        && (!open || ctx.input(|i| !i.focused || i.key_pressed(Key::Tab)))
    {
        action = Some(Action::Blur);
    }
    if matches!(
        action,
        Some(Action::Cancel | Action::Choose(_) | Action::Confirm)
    ) {
        response.request_focus();
    }
    ctx.accesskit_node_builder(id, |node| {
        node.set_role(egui::accesskit::Role::EditableComboBox);
        node.set_label(label);
        node.set_expanded(open && !composing);
        node.set_description(summary);
    });
    if action.is_some() {
        ctx.request_repaint();
    }
    (response, action.map(|a| state.stamp().propose(a)))
}
