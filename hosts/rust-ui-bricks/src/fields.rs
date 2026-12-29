//! 表單輸入使用與工作區相同的編輯器與色盤，欄位值由應用持有。
use crate::{Checked, View, behavior::TagInputEngine, controls::Composition};
use egui::{Key, Modifiers, RichText, Stroke, TextEdit, vec2};
use std::hash::Hash;

impl View<'_> {
    /// <summary>單行即時搜尋。每個搜尋區持有一份組字狀態，只有正式文字會改變查詢及回報變更。</summary>
    pub fn search_input(
        &mut self,
        id: egui::Id,
        hint: &str,
        query: &mut String,
        composition: &mut Composition,
    ) -> egui::Response {
        use egui::accesskit::{Action, ActionData};
        use egui::text::{CCursor, CCursorRange};
        let ctx = self.ui.ctx().clone();
        let enabled =
            self.ui.is_enabled() && ctx.memory(|m| m.allows_interaction(self.ui.layer_id()));
        if !enabled {
            composition.cancel();
        }
        let composing = enabled && composition.begin(&ctx, &[(id, query)]);
        // 輔助技術送來的是整個欄位的新值。只接收本欄位的文字，避免轉成全域貼上或送到彈層內的焦點。
        let mut replacement = None;
        ctx.input_mut(|input| {
            let accept = enabled && input.focused && !composing;
            input.consume_accesskit_action_requests(id, |request| {
                if request.action != Action::SetValue {
                    return false;
                }
                if accept && let Some(ActionData::Value(text)) = &request.data {
                    replacement = Some(text.replace(['\r', '\n'], " "));
                }
                true
            });
        });
        let mut replaced = false;
        if let Some(text) = replacement
            && text != *query
        {
            *query = text;
            // 只移動游標，不丟棄使用者原本的撤銷記錄。位置以字元計算以支援中文。
            let mut state = TextEdit::load_state(&ctx, id).unwrap_or_default();
            state
                .cursor
                .set_char_range(Some(CCursorRange::one(CCursor::new(query.chars().count()))));
            state.store(&ctx, id);
            replaced = true;
        }
        let mut response = composition.edit(&ctx, id, query, |text| {
            self.input_response(id, hint, text, false)
        });
        composition.check_focus(&ctx);
        if replaced {
            response.mark_changed();
        }
        if enabled {
            ctx.accesskit_node_builder(id, |node| node.add_action(Action::SetValue));
        }
        response
    }
}

/// <summary>回饋借用當前已確認的原文。只在明確驗證或提交時要求通知，避免每個按鍵都插播。</summary>
#[derive(Clone, Copy, Default)]
pub struct FieldFeedback<'a> {
    pub required: bool,
    pub help: &'a str,
    pub warning: &'a str,
    pub error: &'a str,
    pub announce: bool,
}

impl std::fmt::Debug for FieldFeedback<'_> {
    /// <summary>診斷只記錄是否存在，不把可能含有個人資料的回饋文字輸出。</summary>
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FieldFeedback")
            .field("required", &self.required)
            .field("warning", &!self.warning.is_empty())
            .field("error", &!self.error.is_empty())
            .finish_non_exhaustive()
    }
}

/// <summary>固定上限的標籤編輯器。核心負責重複檢查和容量，顯示層保留原始大小寫。</summary>
pub struct TagEditor<const N: usize> {
    values: Vec<String>,
    engine: TagInputEngine<N>,
    draft: String,
    error: Option<&'static str>,
    composition: Composition,
}

impl<const N: usize> Default for TagEditor<N> {
    /// <summary>建立空清單，預設不允許重複。</summary>
    fn default() -> Self {
        Self {
            values: Vec::new(),
            engine: TagInputEngine::default(),
            draft: String::new(),
            error: None,
            composition: Composition::default(),
        }
    }
}
impl<const N: usize> TagEditor<N> {
    /// <summary>取得已確認的文字，未完成的輸入不會出現在結果中。</summary>
    pub fn values(&self) -> &[String] {
        &self.values
    }
    /// <summary>可供程式回填初始標籤。驗證失敗時不修改既有結果。</summary>
    pub fn add(&mut self, text: &str) -> Result<(), crate::tokens::BricksError> {
        self.engine.add_tag(text)?;
        self.values.push(text.trim().to_owned());
        self.error = None;
        Ok(())
    }
    /// <summary>只有成功移除才同步刪除顯示文字。</summary>
    pub fn remove(&mut self, index: usize) -> bool {
        if self.engine.remove_at(index).is_err() {
            return false;
        }
        self.values.remove(index);
        self.error = None;
        true
    }
}
/// <summary>核取與單選共用按下、停留和停用外觀。調整區域內的原生筆刷，保留宿主輸入與無障礙語義。</summary>
pub(crate) fn choice_skin(ui: &mut egui::Ui, t: crate::skin::Palette, selected: bool) {
    let styles = &mut ui.visuals_mut().widgets;
    for (style, interactive) in [
        (&mut styles.inactive, false),
        (&mut styles.hovered, true),
        (&mut styles.active, true),
        (&mut styles.open, true),
    ] {
        style.bg_fill = if selected {
            t.blue
        } else if interactive {
            t.chosen
        } else {
            t.paper
        };
        style.bg_stroke = Stroke::new(
            1.2_f32,
            if selected || interactive {
                t.blue
            } else {
                t.border
            },
        );
        style.fg_stroke = Stroke::new(1.8_f32, if selected { t.on } else { t.blue });
        style.corner_radius = t.cards.control_radius(5).into();
    }
}
impl View<'_> {
    /// <summary>沿用同一個編輯器與標題。使用這一幀實際建立的節點連結說明與回饋，未提供內容就不保留關聯。</summary>
    pub fn validated_input(
        &mut self,
        id: egui::Id,
        title: &str,
        hint: &str,
        value: &mut String,
        feedback: FieldFeedback<'_>,
    ) -> egui::Response {
        use egui::accesskit::{Live, NodeId, Role};
        let response = self.labeled_input(id, title, hint, value, !feedback.error.is_empty());
        let mut descriptions = Vec::new();
        for (prefix, message, color, notice) in [
            ("", feedback.help, self.t.dim, None),
            (
                "警告",
                feedback.warning,
                crate::feedback::tone_ink(self.t, crate::SemanticTone::Warning),
                Some((Role::Status, Live::Polite)),
            ),
            (
                "錯誤",
                feedback.error,
                self.t.danger,
                Some((Role::Alert, Live::Assertive)),
            ),
        ] {
            if message.is_empty() {
                continue;
            }
            let text = if prefix.is_empty() {
                message.to_owned()
            } else {
                format!("{prefix} · {message}")
            };
            let label = self
                .ui
                .add(egui::Label::new(RichText::new(&text).color(color).size(13.)).wrap());
            self.ui.ctx().accesskit_node_builder(label.id, |n| {
                if feedback.announce
                    && let Some((role, live)) = notice
                {
                    n.set_role(role);
                    n.set_live(live);
                    n.set_label(format!("{title} · {text}"));
                }
                descriptions.push(NodeId(label.id.value()));
            });
        }
        self.ui.ctx().accesskit_node_builder(response.id, |n| {
            n.set_label(title);
            if feedback.required {
                n.set_required();
            }
            if !descriptions.is_empty() {
                n.set_described_by(descriptions);
            }
        });
        response
    }

    /// <summary>多行輸入。行數決定初始高度，長度限制依 Unicode 字元數計算。</summary>
    pub fn textarea(
        &mut self,
        key: impl Hash,
        label: &str,
        value: &mut String,
        rows: u8,
        limit: usize,
    ) -> bool {
        let id = self.ui.make_persistent_id(("textarea", key));
        let editor = TextEdit::multiline(value)
            .desired_rows(usize::from(rows.max(1)))
            .char_limit(limit);
        let r = self.text_editor(id, label, editor, false);
        self.ui
            .ctx()
            .accesskit_node_builder(id, |n| n.set_label(label));
        r.changed()
    }
    /// <summary>預設以遮罩輸入。應用持有顯示偏好，切換顯示不視為文字變更。</summary>
    pub fn password(
        &mut self,
        key: impl Hash,
        label: &str,
        value: &mut String,
        revealed: &mut bool,
    ) -> bool {
        let id = self.ui.make_persistent_id(("password", key));
        // 必須在建立原生輸入框以前撤銷，避免失焦的第一幀仍有可見原文。
        let can_reveal = crate::controls::password_can_reveal(self.ui);
        *revealed &= can_reveal;
        let response = self.text_editor(
            id,
            label,
            TextEdit::singleline(value).password(!*revealed),
            false,
        );
        self.ui
            .ctx()
            .accesskit_node_builder(id, |n| n.set_label(label));
        if self
            .toolbar_button(
                if *revealed {
                    "隱藏密碼"
                } else {
                    "顯示密碼"
                },
                88.,
                false,
                can_reveal,
            )
            .clicked()
        {
            *revealed = !*revealed;
            self.ui.ctx().request_repaint();
        }
        response.changed()
    }
    /// <summary>部分選取時啟動即全選。清單可在下一輪依實際內容重新計算三態。</summary>
    pub fn checkbox(&mut self, label: &str, state: &mut Checked) -> bool {
        let t = self.t;
        let mut on = *state == Checked::On;
        let r = self
            .ui
            .scope(|ui| {
                choice_skin(ui, t, *state != Checked::Off);
                ui.spacing_mut().icon_width = 20.;
                ui.spacing_mut().icon_spacing = 9.;
                ui.add(
                    egui::Checkbox::new(&mut on, RichText::new(label).size(14.).color(t.text))
                        .indeterminate(*state == Checked::Mixed),
                )
            })
            .inner;
        if r.changed() {
            *state = if on { Checked::On } else { Checked::Off };
        }
        self.ui.ctx().accesskit_node_builder(r.id, |n| {
            use egui::accesskit::Toggled;
            n.set_label(label);
            n.set_toggled(match *state {
                Checked::On => Toggled::True,
                Checked::Off => Toggled::False,
                Checked::Mixed => Toggled::Mixed,
            });
        });
        r.changed()
    }
    /// <summary>可複選的篩選膠囊。每顆獨立反映目前是否啟用。</summary>
    pub fn filter_chip(&mut self, label: &str, active: &mut bool) -> bool {
        let t = self.t;
        let appearance = self.control_appearance();
        let text = RichText::new(label)
            .size(13. * appearance.scale)
            .color(if *active { t.marked } else { t.text });
        // 兩態預留同樣的前緣空間，勾選時其他條件不會突然跳到下一列。
        let r = self
            .ui
            .scope(|ui| {
                ui.spacing_mut().button_padding.x = 18.;
                ui.add(
                    egui::Button::new(text)
                        .wrap()
                        .min_size(vec2(62., 32.))
                        .corner_radius(t.cards.control_radius(16))
                        .fill(if *active { t.chosen } else { t.paper })
                        .stroke(Stroke::new(1_f32, if *active { t.blue } else { t.border })),
                )
            })
            .inner;
        if *active {
            let x = if appearance.rtl {
                r.rect.right() - 11.
            } else {
                r.rect.left() + 11.
            };
            let center = egui::pos2(x, r.rect.center().y);
            let stroke = Stroke::new(1.7_f32, t.marked);
            let joint = center + vec2(-1., 3.);
            self.ui
                .painter()
                .line_segment([center - vec2(4., 0.), joint], stroke);
            self.ui
                .painter()
                .line_segment([joint, center + vec2(4., -3.)], stroke);
        }
        if r.has_focus() {
            self.ui.painter().rect_stroke(
                r.rect.expand(2.),
                t.cards.control_radius(18),
                Stroke::new(2_f32, t.blue),
                egui::StrokeKind::Outside,
            );
        }
        if r.clicked() {
            *active = !*active;
        }
        self.ui.ctx().accesskit_node_builder(r.id, |n| {
            n.set_label(label);
            n.set_toggled((*active).into());
        });
        r.clicked()
    }
    /// <summary>顯示可移除標籤，啟動時回傳移除請求，不直接刪除應用資料。</summary>
    pub fn tag(&mut self, label: &str) -> bool {
        let t = self.t;
        let r = self.ui.add(
            egui::Button::new(
                RichText::new(format!(" {label}   × "))
                    .size(13.)
                    .color(t.marked),
            )
            .min_size(vec2(0., 30.))
            .wrap()
            .corner_radius(t.cards.control_radius(11))
            .fill(t.chosen)
            .stroke(Stroke::NONE),
        );
        if r.has_focus() || r.hovered() {
            self.ui.painter().rect_stroke(
                r.rect,
                t.cards.control_radius(11),
                Stroke::new(1.5_f32, t.blue),
                egui::StrokeKind::Inside,
            );
        }
        self.ui
            .ctx()
            .accesskit_node_builder(r.id, |n| n.set_label(format!("移除 {label}")));
        r.clicked()
    }
    /// <summary>回傳已確認的標籤是否有改變。退格只在原本已空白時刪除最後一項。</summary>
    pub fn tag_input<const N: usize>(
        &mut self,
        key: impl Hash,
        label: &str,
        state: &mut TagEditor<N>,
    ) -> bool {
        let id = self.ui.make_persistent_id(("tag-input", key));
        let mut remove = None;
        if !state.values.is_empty() {
            self.toolbar(|bar| {
                for (i, text) in state.values.iter().enumerate() {
                    if bar.tag(text) {
                        remove = Some(i);
                    }
                }
            });
        }
        let ctx = self.ui.ctx().clone();
        let composing = state.composition.begin(&ctx, &[(id, &state.draft)]);
        let focused = ctx.memory(|m| m.has_focus(id)) && self.ui.is_enabled();
        // 確認候選的同一幀不能再新增標籤，也不可吞掉其他欄位的按鍵。
        let submit =
            focused && !composing && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let pop = focused
            && !composing
            && state.draft.is_empty()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace));
        let r = state.composition.edit(&ctx, id, &mut state.draft, |text| {
            self.input_response(id, label, text, state.error.is_some())
        });
        state.composition.check_focus(&ctx);
        ctx.accesskit_node_builder(id, |n| n.set_label(label));
        if r.changed() {
            state.error = None;
        }
        let mut changed = remove.is_some_and(|i| state.remove(i));
        if pop && state.engine.backspace_on_empty() {
            state.values.pop();
            state.error = None;
            changed = true;
        }
        let clicked = self
            .toolbar_button(
                "加入標籤",
                88.,
                false,
                !state.draft.trim().is_empty() && !composing,
            )
            .clicked();
        if submit || clicked {
            let text = std::mem::take(&mut state.draft);
            if let Err(error) = state.add(&text) {
                state.draft = text;
                state.error = Some(match error.code {
                    "tag_input.duplicate" => "已有相同標籤",
                    "tag_input.capacity_full" => "已達標籤數量上限",
                    _ => "請輸入標籤文字",
                });
            } else {
                changed = true;
            }
            r.request_focus();
        }
        if let Some(error) = state.error {
            self.note(error);
        }
        if changed {
            ctx.request_repaint();
        }
        changed
    }
}
