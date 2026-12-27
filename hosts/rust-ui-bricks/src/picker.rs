//! 可搜尋與固定清單共用的單選面板。
use crate::{
    View,
    behavior::{ComboboxDecision, ComboboxEngine, ComboboxOption, ComboboxPhase},
    controls::Composition,
};
use egui::{Key, Modifiers, RichText, Stroke, vec2};
use std::hash::Hash;

/// <summary>已確認鍵、草稿與鍵盤高亮彼此分離。資料重新排序不會把高亮轉移到另一個選項。</summary>
pub struct Picker {
    model: ComboboxEngine,
    draft: String,
    active: Option<u64>,
    composition: Composition,
}
impl Picker {
    /// <summary>以應用提供的穩定資料鍵建立單選狀態。</summary>
    pub fn new(confirmed: u64) -> Self {
        Self {
            model: ComboboxEngine::new(confirmed),
            draft: String::new(),
            active: None,
            composition: Composition::default(),
        }
    }
    /// <summary>取回上次已確認的鍵。送出前請用 can_submit 核對目前資料與草稿。</summary>
    pub fn confirmed(&self) -> u64 {
        self.model.confirmed_id()
    }
    /// <summary>輸入中的查詢與已選取的文字分開保留。</summary>
    pub fn query(&self) -> &str {
        &self.draft
    }
    /// <summary>面板目前是否開啟。</summary>
    pub fn is_open(&self) -> bool {
        self.model.phase() == ComboboxPhase::Open
    }
    /// <summary>資料被移除、鍵重複、停用或尚未完成組字與選取時不可送出。</summary>
    pub fn can_submit(&self, options: &[ComboboxOption<'_>]) -> bool {
        self.model.can_submit()
            && unique(options)
            && options
                .iter()
                .any(|item| item.id == self.confirmed() && item.enabled)
    }
    /// <summary>還原已確認的值，保留原本資料鍵。</summary>
    pub fn restore(&mut self) {
        self.model = ComboboxEngine::new(self.confirmed());
        self.draft.clear();
        self.active = None;
        self.composition = Composition::default();
    }
}
/// <summary>顯示和送出採用同一套識別驗證，避免送出重複鍵清單中的舊值。</summary>
fn unique(options: &[ComboboxOption<'_>]) -> bool {
    let mut keys = std::collections::HashSet::with_capacity(options.len());
    options.iter().all(|o| keys.insert(o.id))
}
/// <summary>同名資料以次要資訊區分，沒有說明時不保留多餘的分隔符號。</summary>
fn title(item: &ComboboxOption<'_>) -> String {
    if item.secondary.is_empty() {
        item.label.into()
    } else {
        format!("{} · {}", item.label, item.secondary)
    }
}
impl View<'_> {
    /// <summary>繪製受控搜尋單選。回傳帶來源版次的輸入和組字狀態，應用決定核准、拒絕或延後。</summary>
    pub fn combobox_editor(
        &mut self,
        label_text: &str,
        placeholder: &str,
        model: &bricks_components::ControlledCombobox<'_, String>,
    ) -> (
        egui::Response,
        Option<bricks_components::Proposal<bricks_components::ComboboxAction<String>>>,
        bool,
    ) {
        self.combobox_editor_contrast(label_text, placeholder, model, false)
    }
    /// <summary>在應用啟用高對比或強制色時，同時加深候選面板的邊界與高亮。</summary>
    pub fn combobox_editor_contrast(
        &mut self,
        label_text: &str,
        placeholder: &str,
        model: &bricks_components::ControlledCombobox<'_, String>,
        strong: bool,
    ) -> (
        egui::Response,
        Option<bricks_components::Proposal<bricks_components::ComboboxAction<String>>>,
        bool,
    ) {
        let t = self.t;
        let local = &mut *self.theme;
        let summary = model.summary().as_ref().map(title);
        let label = summary.as_deref().unwrap_or(placeholder);
        bricks_egui::combobox_with_palette(
            self.ui,
            bricks_egui::ComboboxPalette {
                colors: &t.semantic(),
                radius: t.cards.control_radius(13),
                strong,
            },
            label_text,
            label,
            model.field(),
            model.rows(),
            |ui, id, title, hint, text| {
                // 和主搜尋同用已發布的色盤、密度及焦點線，避免自訂材質在展開篩選時退回框架預設。
                let mut field = View {
                    ui,
                    theme: local,
                    t,
                };
                field.labeled_input(id, title, hint, text, false)
            },
        )
    }
    /// <summary>非搜尋單選，點擊或使用上下鍵開啟，僅回傳正式確認的選項鍵。</summary>
    pub fn select(
        &mut self,
        key: impl Hash,
        label: &str,
        picker: &mut Picker,
        options: &[ComboboxOption<'_>],
    ) -> Option<u64> {
        self.pick(key, label, picker, options, false)
    }
    /// <summary>可搜尋單選。輸入及方向鍵只操作候選，確認鍵或點選才更動已確認值。</summary>
    pub fn combobox(
        &mut self,
        key: impl Hash,
        label: &str,
        picker: &mut Picker,
        options: &[ComboboxOption<'_>],
    ) -> Option<u64> {
        self.pick(key, label, picker, options, true)
    }
    /// <summary>控制項焦點留在輸入框，彈層用不同的識別管理捲動與選項。</summary>
    fn pick(
        &mut self,
        key: impl Hash,
        label: &str,
        picker: &mut Picker,
        options: &[ComboboxOption<'_>],
        search: bool,
    ) -> Option<u64> {
        let t = self.t;
        let ctx = self.ui.ctx().clone();
        let id = self.ui.make_persistent_id(("picker", key));
        let current = options
            .iter()
            .find(|o| o.id == picker.confirmed())
            .map(title)
            .unwrap_or_else(|| label.into());
        let composing = search && picker.composition.begin(&ctx, &[(id, &picker.draft)]);
        picker.model.set_composing(composing);
        let mut nav = None;
        let mut accept = false;
        let mut cancel = false;
        let enabled = self.ui.is_enabled();
        let handle =
            |id: egui::Id, nav: &mut Option<bool>, accept: &mut bool, cancel: &mut bool| {
                if !composing && enabled && ctx.memory(|m| m.has_focus(id)) {
                    ctx.input_mut(|i| {
                        let mut key = |k| i.consume_key(Modifiers::NONE, k);
                        if key(Key::ArrowDown) {
                            *nav = Some(true);
                        } else if key(Key::ArrowUp) {
                            *nav = Some(false);
                        }
                        *accept = key(Key::Enter);
                        *cancel = key(Key::Escape);
                    });
                }
            };
        let r = if search {
            handle(id, &mut nav, &mut accept, &mut cancel);
            let unresolved = picker.model.is_unresolved() && !picker.is_open();
            let hint = if picker.model.is_unresolved() {
                label
            } else {
                &current
            };
            let before = picker.draft.clone();
            let response = picker
                .composition
                .edit(&ctx, id, &mut picker.draft, |text| {
                    self.input_response(id, hint, text, unresolved)
                });
            picker.composition.check_focus(&ctx);
            if before != picker.draft {
                picker.model.set_composing(false);
                picker.model.on_edit();
            } else if response.clicked() && !picker.is_open() && !composing {
                picker.model.open();
            }
            response
        } else {
            let response = self
                .ui
                .push_id(id, |ui| {
                    handle(ui.next_auto_id(), &mut nav, &mut accept, &mut cancel);
                    ui.spacing_mut().button_padding.x = 12.;
                    let width = ui.available_width();
                    let font = crate::skin::sized(ui, 14., false);
                    let mut job =
                        egui::text::LayoutJob::simple_singleline(current.clone(), font, t.text);
                    job.wrap = egui::text::TextWrapping::truncate_at_width((width - 48.).max(1.));
                    let text = ui.painter().layout_job(job);
                    let response = ui.add(
                        egui::Button::new("")
                            .min_size(vec2(width, 44.))
                            .fill(t.faint)
                            .corner_radius(t.cards.control_radius(12))
                            .stroke(Stroke::new(
                                1_f32,
                                if picker.is_open() { t.blue } else { t.border },
                            )),
                    );
                    let b = response.rect;
                    ui.painter().galley(
                        b.left_center() + vec2(12., -text.size().y * 0.5),
                        text,
                        t.text,
                    );
                    // 箭頭保留獨立空間，避開字型缺少下拉符號時的方框。
                    let c = b.right_center() - vec2(19., 0.);
                    let dy = if picker.is_open() { -2.5 } else { 2.5 };
                    let edge = if response.has_focus() || response.hovered() {
                        t.blue
                    } else {
                        t.dim
                    };
                    ui.painter().add(egui::Shape::line(
                        vec![c + vec2(-5., -dy), c + vec2(0., dy), c + vec2(5., -dy)],
                        Stroke::new(1.6_f32, edge),
                    ));
                    response
                })
                .inner;
            if response.clicked() {
                response.request_focus();
                if picker.is_open() {
                    picker.model.blur();
                } else {
                    picker.model.open();
                }
            }
            response
        };
        // 宿主先於控制項處理退出鍵，首幀尚未鎖定焦點時也必須還原原選項。
        let pending = picker.is_open() || picker.model.is_unresolved();
        if pending
            && r.enabled()
            && !composing
            && r.lost_focus()
            && ctx.memory(|m| m.focused().is_none())
        {
            cancel |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        }
        if cancel {
            picker.model.escape();
            picker.draft.clear();
            r.request_focus();
        }
        let query = picker.draft.trim().to_lowercase();
        let repeated = !unique(options);
        let entries: Vec<_> = options
            .iter()
            .copied()
            .filter(|o| {
                !repeated
                    && (query.is_empty()
                        || o.label.to_lowercase().contains(&query)
                        || o.secondary.to_lowercase().contains(&query))
            })
            .collect();
        // 舊的活動索引只在仍然指向原本的可選資料時有效。清單刷新後不可誤選新資料。
        if let Some(i) = picker.model.active_index()
            && entries.get(i).filter(|o| o.enabled).map(|o| o.id) != picker.active
        {
            picker.model.blur();
            picker.model.open();
        }
        if let Some(forward) = nav {
            picker.model.move_active(&entries, forward);
        }
        let mut decision = ComboboxDecision::Ignored;
        if accept {
            if picker.is_open() {
                decision = picker.model.confirm_active(&entries);
            } else {
                picker.model.open();
            }
        }
        let mut open = picker.is_open() && r.enabled();
        if open {
            // 搜尋欄的原生回應只含可編輯區，面板需對齊完整欄位（含內距與邊線）。
            let anchor = if search { r.rect.expand(12.) } else { r.rect };
            let width = anchor.width().max(32.);
            let frame = egui::Frame::popup(self.ui.style())
                .inner_margin(7)
                .fill(t.paper)
                .stroke(Stroke::new(1_f32, t.line))
                .corner_radius(t.cards.control_radius(13));
            egui::Popup::from_response(&r)
                .anchor(anchor)
                .open_bool(&mut open)
                .frame(frame)
                .width(width)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    ui.set_width((width - 14.).max(12.));
                    ui.spacing_mut().item_spacing = vec2(4., 4.);
                    if entries.is_empty() {
                        ui.label(if repeated {
                            "選項識別重複"
                        } else {
                            "沒有符合的選項"
                        });
                    }
                    egui::ScrollArea::vertical()
                        .animated(false)
                        .max_height(196.)
                        .show(ui, |ui| {
                            for (i, item) in entries.iter().enumerate() {
                                let selected = picker.confirmed() == item.id;
                                let active = picker.model.active_index() == Some(i);
                                let name = title(item);
                                let button =
                                    egui::Button::new(
                                        RichText::new(&name).size(14.).color(
                                            if active || selected { t.marked } else { t.text },
                                        ),
                                    )
                                    .min_size(vec2(ui.available_width(), 34.))
                                    .wrap()
                                    .fill(if active || selected {
                                        t.chosen
                                    } else {
                                        t.paper
                                    })
                                    .corner_radius(t.cards.control_radius(9))
                                    .stroke(if active {
                                        Stroke::new(1_f32, t.blue)
                                    } else {
                                        Stroke::NONE
                                    });
                                let row = ui
                                    .push_id(item.id, |ui| ui.add_enabled(item.enabled, button))
                                    .inner;
                                ctx.accesskit_node_builder(row.id, |n| {
                                    n.set_label(name);
                                    n.set_role(egui::accesskit::Role::ListBoxOption);
                                    n.set_selected(selected);
                                });
                                if active && nav.is_some() {
                                    row.scroll_to_me(None);
                                }
                                if row.clicked() {
                                    decision = picker.model.select_index(&entries, i);
                                }
                            }
                        });
                });
            if !open
                || !ctx.input(|i| i.focused || i.pointer.any_down())
                || ctx.input(|i| i.key_pressed(Key::Tab))
            {
                picker.model.blur();
            }
        } else if !r.enabled() {
            picker.model.blur();
        }
        if r.has_focus() {
            ctx.memory_mut(|m| {
                m.set_focus_lock_filter(
                    r.id,
                    egui::EventFilter {
                        horizontal_arrows: search,
                        vertical_arrows: true,
                        escape: picker.is_open() || picker.model.is_unresolved(),
                        ..Default::default()
                    },
                )
            });
        }
        picker.active = picker
            .model
            .active_index()
            .and_then(|i| entries.get(i))
            .map(|o| o.id);
        ctx.accesskit_node_builder(r.id, |n| {
            n.set_label(label);
            n.set_role(if search {
                egui::accesskit::Role::EditableComboBox
            } else {
                egui::accesskit::Role::ComboBox
            });
            n.set_expanded(picker.is_open());
            if !search {
                n.set_value(current.clone());
            }
            n.set_description(current);
        });
        if let ComboboxDecision::Accepted { option_id } = decision {
            picker.draft.clear();
            r.request_focus();
            ctx.request_repaint();
            return Some(option_id);
        }
        None
    }
}
