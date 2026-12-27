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
    let (response, change, _) = combobox_editor(ui, styles, label, summary, state, rows);
    (response, change)
}

/// <summary>內嵌至表單或紀錄面板時，額外回傳是否仍有預編輯文字，供外層保護焦點與提交。</summary>
pub fn combobox_editor(
    ui: &mut Ui,
    styles: Styles<'_>,
    label: &str,
    summary: &str,
    state: &ComboboxState<String>,
    rows: &[ComboboxOption<'_>],
) -> (Response, Option<Proposal<Action<String>>>, bool) {
    combobox_editor_with_field(
        ui,
        styles,
        label,
        summary,
        state,
        rows,
        |ui, id, title, hint, text| {
            let title = ui.label(title);
            let height = ui.spacing().interact_size.y;
            ui.add(
                egui::TextEdit::singleline(text)
                    .id(id)
                    .desired_width(f32::INFINITY)
                    .margin(egui::Margin::symmetric(11, 8))
                    .min_size(egui::vec2(0., height))
                    .hint_text(hint),
            )
            .labelled_by(title.id)
        },
    )
}

/// <summary>借用應用既有的單行欄位繪製標題與輸入區，候選、組字和確認仍由同一個搜尋元件管理。</summary>
/// 欄位必須使用傳入的掛載識別和本輪文字，回傳實際編輯器的回應，不可將組字副本寫回表單。
pub fn combobox_editor_with_field(
    ui: &mut Ui,
    styles: Styles<'_>,
    label: &str,
    summary: &str,
    state: &ComboboxState<String>,
    rows: &[ComboboxOption<'_>],
    field: impl FnOnce(&mut Ui, egui::Id, &str, &str, &mut String) -> Response,
) -> (Response, Option<Proposal<Action<String>>>, bool) {
    let spec = state.spec(label, summary);
    let paint = spec.style(
        styles,
        Interaction {
            disabled: !ui.is_enabled() || !state.enabled(),
            focus_visible: true,
            ..Default::default()
        },
    );
    combobox_with_palette(
        ui,
        ComboboxPalette {
            colors: styles.scope.palette(styles.appearance.mode),
            strong: styles.appearance.forced_colors || styles.appearance.high_contrast,
            radius: paint.radius_px.min(255) as u8,
        },
        label,
        summary,
        state,
        rows,
        |ui, id, title, hint, text| {
            field_paint(ui, paint);
            ui.visuals_mut().override_text_color = Some(color(paint.foreground));
            ui.spacing_mut().interact_size.y = f32::from(paint.min_height_px);
            field(ui, id, title, hint, text)
        },
    )
}

/// <summary>讓內嵌表單的彈層借用所在區域的語義色、圓角和強對比選項，不改動全域外觀。</summary>
#[derive(Clone, Copy, Debug)]
pub struct ComboboxPalette<'a> {
    pub colors: &'a bricks_tokens::SemanticPalette,
    pub strong: bool,
    pub radius: u8,
}

/// <summary>由外層傳入已解析的色盤與欄位。焦點、預編輯、候選定位和確認規則與輕量入口完全共用。</summary>
pub fn combobox_with_palette(
    ui: &mut Ui,
    look: ComboboxPalette<'_>,
    label: &str,
    summary: &str,
    state: &ComboboxState<String>,
    rows: &[ComboboxOption<'_>],
    field: impl FnOnce(&mut Ui, egui::Id, &str, &str, &mut String) -> Response,
) -> (Response, Option<Proposal<Action<String>>>, bool) {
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
    let editor = ui.scope(|ui| {
        if !enabled {
            ui.disable();
        }
        let hint = if spec.unresolved { label } else { summary };
        composition.edit(&ctx, id, &mut draft, |text| {
            field(ui, id, label, hint, text)
        })
    });
    // 輔助焦點留在真正的編輯器，清單則對齊包含左右內距的整個欄位。
    let anchor = editor.response.rect;
    let response = editor.inner;
    debug_assert_eq!(response.id, id);
    let preediting = composition.check_focus(&ctx).is_some();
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
    // 只能延續同一列、同一幾何和同一發布的按壓。指標手勢和輔助技術的直接動作分開辨認。
    let press_id = id.with("choice-press");
    type Press = (
        bricks_components::EditStamp,
        egui::Id,
        egui::Rect,
        egui::Rect,
    );
    let (pressed, released, valid) = ctx.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_released(),
            i.focused
                && !i.pointer.is_decidedly_dragging()
                && !i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Touch {
                            phase: egui::TouchPhase::Cancel,
                            ..
                        } | egui::Event::MouseWheel { .. }
                    )
                }),
        )
    });
    let held = ctx.data_mut(|d| d.remove_temp::<Option<Press>>(press_id).flatten());
    let mut keep = None;
    let mut visible_target = None;
    let mut list = None;
    if open && !composing && !matches!(action, Some(Action::Cancel)) {
        let palette = look.colors;
        // 彈出層是獨立的原生區域，明暗和按鈕外觀不可沿用視窗根部的另一套預設。
        let inherited = ui.style().clone();
        let strong = look.strong;
        let edge = color(if strong {
            palette.text
        } else {
            palette.line_strong
        });
        let frame = egui::Frame::popup(ui.style())
            .stroke(egui::Stroke::new(1_f32, edge))
            .inner_margin(6)
            .fill(color(palette.surface))
            .corner_radius(look.radius.min(13));
        egui::Popup::from_response(&response)
            .open_bool(&mut open)
            .anchor(anchor)
            .width(anchor.width())
            .frame(frame)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_style(inherited);
                ui.set_width((anchor.width() - 14.).max(1.));
                ui.spacing_mut().button_padding = egui::vec2(10., 6.);
                let visuals = ui.visuals_mut();
                visuals.override_text_color = Some(color(palette.text));
                visuals.disabled_alpha = 1.;
                visuals.selection.bg_fill = color(palette.chosen);
                visuals.selection.stroke = egui::Stroke::new(1_f32, color(palette.marked));
                for (item, hover) in [
                    (&mut visuals.widgets.inactive, false),
                    (&mut visuals.widgets.hovered, true),
                    (&mut visuals.widgets.active, true),
                    (&mut visuals.widgets.open, true),
                ] {
                    item.weak_bg_fill = color(if hover {
                        palette.neutral
                    } else {
                        palette.surface
                    });
                    item.bg_fill = item.weak_bg_fill;
                    item.bg_stroke = egui::Stroke::NONE;
                    item.fg_stroke = egui::Stroke::new(1_f32, color(palette.text));
                    item.corner_radius = look.radius.min(7).into();
                    item.expansion = 0.;
                }
                let list_id = ui.unique_id();
                list = Some(egui::accesskit::NodeId(list_id.value()));
                ctx.accesskit_node_builder(list_id, |node| {
                    node.set_role(egui::accesskit::Role::ListBox);
                    node.set_label(label);
                });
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
                            let selected = state.confirmed_key() == Some(item.id);
                            let active = state.active_key() == Some(item.id);
                            let title = format!("{}  {}", item.label, item.secondary);
                            let row = ui
                                .push_id((item.id, index), |ui| {
                                    let highlighted = item.enabled
                                        && (active || (selected && state.active_key().is_none()));
                                    let ink = if !item.enabled {
                                        palette.sub
                                    } else if highlighted {
                                        palette.marked
                                    } else {
                                        palette.text
                                    };
                                    let mut button = egui::Button::new(
                                        egui::RichText::new(&title).color(color(ink)),
                                    )
                                    .frame(true)
                                    .selected(highlighted)
                                    .min_size(egui::vec2(ui.available_width(), 36.))
                                    .wrap();
                                    if highlighted {
                                        button = button.stroke(egui::Stroke::new(
                                            if strong { 2_f32 } else { 1_f32 },
                                            color(ink),
                                        ));
                                    }
                                    ui.add_enabled(item.enabled, button)
                                })
                                .inner;
                            // 只公開本輪可見且可用的真實列。尚待捲入時保留邏輯目標，不能預先確認。
                            let exposed = active
                                && item.enabled
                                && ui.is_rect_visible(row.rect)
                                && ui.clip_rect().contains(row.rect.center());
                            if exposed {
                                visible_target = Some(egui::accesskit::NodeId(row.id.value()));
                            }
                            ctx.accesskit_node_builder(row.id, |node| {
                                node.set_role(egui::accesskit::Role::ListBoxOption);
                                node.set_label(title);
                                node.set_selected(exposed);
                            });
                            let here = (state.stamp(), row.id, row.rect, ui.clip_rect());
                            let same = if pressed {
                                row.is_pointer_button_down_on()
                                    || (released && row.clicked() && row.contains_pointer())
                            } else {
                                held == Some(here)
                            };
                            if valid
                                && item.enabled
                                && same
                                && !released
                                && row.is_pointer_button_down_on()
                            {
                                keep = Some(here);
                            }
                            if valid
                                && item.enabled
                                && row.clicked()
                                && action.is_none()
                                && (!released || same)
                            {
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
    if matches!(action, Some(Action::Confirm)) && visible_target.is_none() {
        action = None;
    }
    if open
        && action.is_none()
        && let Some(press) = keep
    {
        ctx.data_mut(|d| d.insert_temp(press_id, Some(press)));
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
        node.set_has_popup(egui::accesskit::HasPopup::Listbox);
        node.clear_controls();
        node.clear_active_descendant();
        let expanded = open && list.is_some() && !composing;
        node.set_expanded(expanded);
        if expanded && let Some(list_id) = list {
            node.push_controlled(list_id);
            if let Some(target) = visible_target {
                node.set_active_descendant(target);
            }
        }
        node.set_description(summary);
    });
    if action.is_some() {
        ctx.request_repaint();
    }
    (
        response,
        action.map(|a| state.stamp().propose(a)),
        preediting,
    )
}
