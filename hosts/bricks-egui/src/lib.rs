//! egui 原生元件。穩定掛載持有編輯器身分，區域主題只套到子介面。
pub use bricks_components as components;
#[cfg(any(feature = "range_slider", feature = "rate"))]
mod scale;
#[cfg(feature = "range_slider")]
pub use scale::range_slider;
#[cfg(feature = "rate")]
pub use scale::rate;
#[cfg(feature = "full")]
pub use scale::scale_with_palette;
#[cfg(any(feature = "segmented_control", feature = "number_stepper"))]
mod adjust;
#[cfg(feature = "full")]
pub use adjust::adjust_with_palette;
#[cfg(feature = "number_stepper")]
pub use adjust::number_stepper;
#[cfg(feature = "segmented_control")]
pub use adjust::segmented_control;
#[cfg(any(feature = "date_picker", feature = "date_range_picker"))]
mod calendar;
#[cfg(feature = "full")]
pub use calendar::calendar_with_palette;
#[cfg(feature = "date_picker")]
pub use calendar::date_picker;
#[cfg(feature = "date_range_picker")]
pub use calendar::date_range_picker;
#[cfg(feature = "otp_input")]
mod otp;
#[cfg(feature = "full")]
pub use otp::otp_events;
#[cfg(feature = "otp_input")]
pub use otp::otp_input;
#[cfg(any(
    feature = "checkbox",
    feature = "radio_group",
    feature = "slider",
    feature = "select",
    feature = "combobox",
    feature = "text_field",
    feature = "textarea",
    feature = "password"
))]
mod form;
pub use egui;
#[cfg(any(
    feature = "checkbox",
    feature = "radio_group",
    feature = "slider",
    feature = "select",
    feature = "combobox",
    feature = "text_field",
    feature = "textarea",
    feature = "password"
))]
pub use form::*;
#[cfg(any(feature = "button", feature = "switch", feature = "badge"))]
mod portable;
use bricks_tokens::Color;
#[cfg(feature = "button")]
use components::style::AssembledButtonStyle;
use egui::Color32;
#[cfg(any(feature = "button", feature = "switch"))]
use egui::{Response, Stroke, Ui};
#[cfg(any(feature = "button", feature = "switch", feature = "badge"))]
pub use portable::*;
#[cfg(feature = "combobox")]
mod composition;
#[cfg(feature = "full")]
mod number_stepper;
#[cfg(feature = "full")]
pub use composition::Composition;
#[cfg(feature = "full")]
mod tooltip;
#[cfg(feature = "full")]
use bricks_adapters::{UniversalFrameTokens, egui::EguiAdapter};
#[cfg(feature = "full")]
use bricks_components::{ButtonSize, ButtonSpec};
#[cfg(feature = "full")]
use bricks_resolve::{ComponentVariant, PublishedTheme, StyleQuery};
#[cfg(feature = "full")]
use bricks_tokens::{MountId, ScopeId, ThemeMode};
#[cfg(feature = "full")]
use egui::{Context, Frame, Id, UiBuilder, Visuals};

/// <summary>以直通透明度輸入，交由繪製引擎預乘一次。</summary>
pub fn color(c: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// <summary>帶有穩定識別的子介面只有在建立後才回報寬度。先量測文字和裝飾尺寸，剩餘空間不足就從下一行開始。</summary>
#[cfg(any(feature = "button", feature = "switch"))]
fn fit_control(ui: &mut Ui, label: &str, extra: f32) {
    if !ui.layout().main_wrap || !ui.layout().main_dir.is_horizontal() {
        return;
    }
    let width = ui.available_size_before_wrap().x;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let natural = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, ui.visuals().text_color())
        .size()
        .x
        + extra;
    if width < ui.max_rect().width() - 1. && natural + 1. > width {
        ui.end_row();
    }
}

/// <summary>一個宿主視窗的單輪樣式，分離的對話框沿用來源作用域。</summary>
#[derive(Debug)]
#[cfg(feature = "full")]
pub struct BricksUi<'a> {
    publication: &'a PublishedTheme,
    namespace: Id,
    scope: Option<ScopeId>,
    pub tokens: UniversalFrameTokens,
}

#[cfg(feature = "full")]
impl<'a> BricksUi<'a> {
    /// <summary>視窗與掛載識別共同定址，換色不進入識別。</summary>
    pub fn new(publication: &'a PublishedTheme, namespace: Id, scope: Option<ScopeId>) -> Self {
        let mut query = StyleQuery::button(ComponentVariant::Primary);
        query.scope = scope;
        Self {
            publication,
            namespace,
            scope,
            tokens: EguiAdapter::<1>::new().project_universal(publication, query),
        }
    }

    /// <summary>局部安裝明暗、色盤、字級與互動尺寸，離開閉包自動還原。</summary>
    pub fn show<R>(&self, ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
        ui.scope(|ui| {
            let t = &self.tokens;
            let mut visuals = match self.publication.appearance.mode {
                ThemeMode::Dark => Visuals::dark(),
                ThemeMode::Light => Visuals::light(),
            };
            visuals.widgets.noninteractive.fg_stroke.color = color(t.surface.text);
            visuals.panel_fill = color(t.surface.canvas_background);
            visuals.window_fill = color(t.surface.surface_background);
            visuals.extreme_bg_color = color(t.field.background);
            visuals.selection.bg_fill = color(t.control.selected_tint);
            visuals.selection.stroke = Stroke::new(1_f32, color(t.control.selected_foreground));
            let style = ui.style_mut();
            style.visuals = visuals;
            style.animation_time = f32::from(t.motion_standard_ms) / 1000.;
            style.spacing.item_spacing = egui::vec2(10., 10.);
            style.spacing.button_padding = egui::vec2(14., 7.);
            for (role, font) in &mut style.text_styles {
                font.size = match role {
                    egui::TextStyle::Heading => f32::from(t.title_text.base.size_px) + 6.,
                    _ => f32::from(t.body_text.base.size_px),
                };
            }
            body(ui)
        })
        .inner
    }

    /// <summary>命令、明細與確認面板共用宿主按鈕和搜尋欄的外觀。離開面板時還原外層樣式。</summary>
    pub fn dialog<R>(&self, ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
        self.show(ui, |ui| {
            let t = &self.tokens;
            let v = ui.visuals_mut();
            let current = color(t.control.selected_foreground);
            let radius = (t.overlay.radius_px as f32 * 0.55).into();
            // 使用與單選項相同的前景與底色，深色品牌的反白按鈕也維持可辨識。
            for (w, active) in [
                (&mut v.widgets.inactive, false),
                (&mut v.widgets.hovered, true),
                (&mut v.widgets.active, true),
            ] {
                let fill = if active {
                    color(t.control.selected_tint)
                } else {
                    color(t.field.background)
                };
                w.bg_fill = fill;
                w.weak_bg_fill = fill;
                w.bg_stroke = Stroke::new(
                    1_f32,
                    if active {
                        current
                    } else {
                        color(t.overlay.border)
                    },
                );
                w.fg_stroke = Stroke::new(
                    1_f32,
                    if active {
                        current
                    } else {
                        color(t.surface.text)
                    },
                );
                w.corner_radius = radius;
            }
            v.hyperlink_color = current;
            ui.spacing_mut().item_spacing = egui::vec2(8., 8.);
            body(ui)
        })
    }

    /// <summary>面板內的主要操作沿用已發布的品牌按鈕色與焦點環，保留原生操作和尺寸。</summary>
    pub fn dialog_action(&self, ui: &mut Ui, label: &str) -> Response {
        fit_control(ui, label, 2. * ui.spacing().button_padding.x);
        let mut query = StyleQuery::button(ComponentVariant::Primary);
        query.scope = self.scope;
        query.disabled = !ui.is_enabled();
        query.focus_visible = true;
        let normal = self.publication.query_button(query);
        let response = ui
            .scope(|ui| {
                let w = &mut ui.visuals_mut().widgets;
                set_button(&mut w.inactive, normal);
                set_button(
                    &mut w.hovered,
                    self.publication.query_button(StyleQuery {
                        hovered: true,
                        ..query
                    }),
                );
                set_button(
                    &mut w.active,
                    self.publication.query_button(StyleQuery {
                        pressed: true,
                        ..query
                    }),
                );
                ui.button(label)
            })
            .inner;
        ring(ui, &response, normal.focus_ring, normal.radius_px);
        response
    }

    /// <summary>按鈕各互動狀態分開映射，保留宿主點擊、鍵盤與輔助技術入口。</summary>
    pub fn button(&self, ui: &mut Ui, spec: ButtonSpec<'_>) -> Response {
        let mut q = StyleQuery::button(spec.variant);
        q.scope = spec.scope.or(self.scope);
        q.disabled = spec.disabled || !ui.is_enabled();
        q.busy = spec.busy;
        q.focus_visible = true;
        let idle = self.publication.query_button(q);
        let hover = self
            .publication
            .query_button(StyleQuery { hovered: true, ..q });
        let press = self
            .publication
            .query_button(StyleQuery { pressed: true, ..q });
        let height = (f32::from(idle.min_height_px)
            + match spec.size {
                ButtonSize::Sm => -6.,
                ButtonSize::Md => 0.,
                ButtonSize::Lg => 8.,
            })
        .max(28.);
        fit_control(ui, spec.label, 2. * ui.spacing().button_padding.x);
        let id = self.namespace.with(("button", spec.mount));
        let response = ui
            .scope_builder(UiBuilder::new().id(id), |ui| {
                let w = &mut ui.visuals_mut().widgets;
                set_button(&mut w.inactive, idle);
                set_button(&mut w.hovered, hover);
                set_button(&mut w.active, press);
                set_button(&mut w.noninteractive, idle);
                ui.style_mut().visuals.disabled_alpha = 1.;
                let button = egui::Button::new(spec.label).min_size(egui::vec2(0., height));
                ui.add_enabled(!spec.disabled && !spec.busy, button)
            })
            .inner;
        ring(ui, &response, idle.focus_ring, idle.radius_px);
        if let Some(hint) = spec.shortcut_hint {
            return response.on_hover_text(hint);
        }
        response
    }

    /// <summary>由同一命名空間推導輸入焦點和組字擁有者，避免主題切換改變欄位身分。</summary>
    pub fn field_id(&self, mount: MountId) -> Id {
        self.namespace.with(("field", mount))
    }

    /// <summary>由呼叫端保存文字，宿主按掛載保存游標、選取及組字狀態。</summary>
    pub fn field(
        &self,
        ui: &mut Ui,
        mount: MountId,
        label: &str,
        text: &mut String,
        invalid: bool,
    ) -> Response {
        let id = self.field_id(mount);
        let label = ui.label(egui::RichText::new(label).strong());
        let field = self.publication.query_field(StyleQuery {
            scope: self.scope,
            invalid,
            focus_visible: true,
            disabled: !ui.is_enabled(),
            ..StyleQuery::text_field()
        });
        let response = ui
            .scope(|ui| {
                let v = ui.visuals_mut();
                v.extreme_bg_color = color(field.background);
                for w in [
                    &mut v.widgets.inactive,
                    &mut v.widgets.hovered,
                    &mut v.widgets.active,
                ] {
                    w.bg_stroke = Stroke::new(1_f32, color(field.border));
                    w.corner_radius = (field.radius_px as f32).into();
                }
                ui.add_sized(
                    [ui.available_width(), field.min_height_px as f32],
                    egui::TextEdit::singleline(text)
                        .id(id)
                        .text_color(color(field.foreground))
                        .margin(egui::Margin::symmetric(10, 8)),
                )
            })
            .inner
            .labelled_by(label.id);
        if invalid {
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_invalid(egui::accesskit::Invalid::True);
            });
        }
        ring(ui, &response, field.focus_ring, field.radius_px);
        response
    }

    /// <summary>由宿主阻斷背景，離場只回傳一次選擇，由呼叫端在回合末處理。</summary>
    pub fn confirm(
        &self,
        ctx: &Context,
        generation: Id,
        title: &str,
        message: &str,
        accept: &str,
    ) -> Option<bool> {
        let o = self.tokens.overlay;
        let id = self.namespace.with(generation);
        let frame = Frame::new()
            .fill(color(o.panel_background))
            .stroke(Stroke::new(1_f32, color(o.border)))
            .corner_radius(o.radius_px as f32)
            .inner_margin(o.pad_px as f32);
        // 合成可能跨越好幾幀。合成終止的同一批按鍵仍交由輸入法處理。
        // 每個工作台只留一份合成識別，重開時不繼承上一個對話框的組字。
        let ime = self.namespace.with("confirm-ime");
        let mut composing = ctx.data(|data| data.get_temp::<Id>(ime) == Some(id));
        let mut guarded = composing;
        ctx.input(|input| {
            for event in &input.events {
                if let egui::Event::Ime(event) = event {
                    composing =
                        matches!(event, egui::ImeEvent::Enabled | egui::ImeEvent::Preedit(_));
                    guarded = true;
                }
            }
        });
        ctx.data_mut(|data| {
            if composing {
                data.insert_temp(ime, id);
            } else {
                data.remove::<Id>(ime);
            }
        });
        // 按住開啟按鈕的按鍵不代表再次作答。合成中只抑制鍵盤操作，仍允許指標取消。
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                !matches!(
                    event,
                    egui::Event::Key {
                        key: egui::Key::Enter | egui::Key::Space | egui::Key::Escape | egui::Key::Tab,
                        pressed: true, repeat, ..
                    } if guarded || *repeat
                )
            })
        });
        let modal = egui::Modal::new(id)
            .frame(frame)
            .backdrop_color(color(o.backdrop))
            .show(ctx, |ui| {
                self.dialog(ui, |ui| {
                    ui.set_width((ctx.content_rect().width() - 64.).clamp(160., 360.));
                    ui.ctx().accesskit_node_builder(ui.id(), |node| {
                        node.set_role(egui::accesskit::Role::Dialog);
                        node.set_modal();
                        node.set_label(title);
                        node.set_description(message);
                    });
                    ui.heading(title);
                    ui.label(message);
                    ui.horizontal(|ui| {
                        let cancel = ui.button("取消");
                        let ok = self.dialog_action(ui, accept);
                        // 對話框只有兩個焦點，正反向都切換至另一個。攔下宿主預設的跨層巡覽。
                        let step = ctx.input_mut(|input| {
                            input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab)
                                || input.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
                        });
                        let focus = if step && !guarded {
                            if cancel.has_focus() { &ok } else { &cancel }
                        } else if ok.has_focus() {
                            &ok
                        } else {
                            &cancel
                        };
                        if !focus.has_focus() {
                            focus.request_focus();
                        }
                        ctx.memory_mut(|m| {
                            m.set_focus_lock_filter(
                                focus.id,
                                egui::EventFilter {
                                    tab: true,
                                    escape: true,
                                    ..Default::default()
                                },
                            )
                        });
                        if cancel.clicked() {
                            Some(false)
                        } else if ok.clicked() {
                            Some(true)
                        } else {
                            None
                        }
                    })
                    .inner
                })
            });
        modal
            .inner
            .or_else(|| modal.should_close().then_some(false))
    }
}

/// <summary>正常、懸停及按壓分別使用主題解析結果。</summary>
#[cfg(feature = "button")]
fn set_button(slot: &mut egui::style::WidgetVisuals, style: AssembledButtonStyle) {
    slot.weak_bg_fill = color(style.background);
    slot.bg_fill = color(style.background);
    slot.fg_stroke = Stroke::new(1_f32, color(style.foreground));
    slot.bg_stroke = style
        .border
        .map_or(Stroke::NONE, |c| Stroke::new(1_f32, color(c)));
    slot.corner_radius = (style.radius_px as f32).into();
}

/// <summary>焦點外框獨立於錯誤與按壓邊框。</summary>
#[cfg(any(feature = "button", feature = "switch"))]
fn ring(ui: &Ui, response: &Response, focus: Option<Color>, radius: u16) {
    if response.has_focus()
        && let Some(c) = focus
    {
        ui.painter().rect_stroke(
            response.rect.expand(2.),
            radius as f32 + 2.,
            Stroke::new(2_f32, color(c)),
            egui::StrokeKind::Outside,
        );
    }
}

#[cfg(feature = "full")]
impl BricksUi<'_> {
    /// <summary>回到同一個元件的識別，不把繪製順序和文字當成身分。</summary>
    pub fn choice_id(&self, mount: MountId) -> Id {
        self.namespace.with(("choice", mount))
    }

    /// <summary>以固定掛載產生受控的三態核取方塊、單選及開關。下一輪的正式狀態只讀模型。</summary>
    pub fn choice(&self, ui: &mut Ui, spec: bricks_components::ChoiceSpec<'_>) -> Response {
        self.draw_choice(ui, spec, false)
    }

    /// <summary>分段項沿用群組單選的焦點與角色，選取時凸顯整段底色及底線。</summary>
    pub fn segment(&self, ui: &mut Ui, spec: bricks_components::ChoiceSpec<'_>) -> Response {
        self.draw_choice(ui, spec, true)
    }

    /// <summary>以同一個識別和鍵盤導覽規則繪製兩種單選外觀。</summary>
    fn draw_choice(
        &self,
        ui: &mut Ui,
        spec: bricks_components::ChoiceSpec<'_>,
        segment: bool,
    ) -> Response {
        use bricks_components::{Checked, ChoiceKind};
        let extra = match spec.kind {
            ChoiceKind::Radio { .. } => 32.,
            ChoiceKind::Switch => 48.,
            ChoiceKind::Checkbox => {
                ui.spacing().icon_width
                    + ui.spacing().icon_spacing
                    + 2. * ui.spacing().button_padding.x
            }
        };
        fit_control(ui, spec.label, extra);
        let id = self.choice_id(spec.mount);
        ui.scope_builder(UiBuilder::new().id(id), |ui| {
            if spec.disabled {
                ui.disable();
            }
            ui.spacing_mut().interact_size.y = 34.;
            let mut selected = spec.checked();
            match spec.kind {
                ChoiceKind::Checkbox => ui.add(
                    egui::Checkbox::new(&mut selected, spec.label)
                        .indeterminate(spec.state == Checked::Mixed),
                ),
                ChoiceKind::Radio { .. } => {
                    // 每組只有已選項參與 Tab 導覽。其他項仍接收指標，選取後由宿主轉移焦點。
                    let mut sense = egui::Sense::click();
                    // 明確要求焦點（包括輔助輸入）優先於循序導覽，允許空白鍵選取該項。
                    if !selected && !ui.memory(|m| m.has_focus(ui.next_auto_id())) {
                        sense.remove(egui::Sense::focusable_noninteractive());
                    }
                    let font = egui::TextStyle::Button.resolve(ui.style());
                    let ink = ui.visuals().text_color();
                    let galley = ui.painter().layout_no_wrap(spec.label.into(), font, ink);
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(galley.size().x + 32., 34_f32.max(galley.size().y)),
                        sense,
                    );
                    let center = egui::pos2(rect.left() + 12., rect.center().y);
                    let style = self.publication.query_control(
                        self.scope,
                        selected,
                        !response.enabled(),
                        response.has_focus(),
                    );
                    let stroke = if selected || response.hovered() {
                        style.active_fill
                    } else {
                        self.tokens.surface.subtext
                    };
                    if segment {
                        let s = self.tokens.surface;
                        let (bg, fg) = if selected {
                            (style.selected_tint, style.selected_foreground)
                        } else {
                            (s.canvas_background, s.text)
                        };
                        ui.painter().rect_filled(rect, 6., color(bg));
                        if selected || response.hovered() {
                            ui.painter().hline(
                                rect.x_range().shrink(6.),
                                rect.bottom() - 2.,
                                Stroke::new(2_f32, color(style.active_fill)),
                            );
                        }
                        let origin = rect.center() - galley.size() / 2.;
                        ui.painter()
                            .galley_with_override_text_color(origin, galley, color(fg));
                    } else {
                        ui.painter()
                            .circle_stroke(center, 9., Stroke::new(2_f32, color(stroke)));
                        if selected {
                            ui.painter()
                                .circle_filled(center, 5., color(style.active_fill));
                        }
                        ui.painter().galley(
                            egui::pos2(rect.left() + 30., rect.center().y - galley.size().y / 2.),
                            galley,
                            ink,
                        );
                    }
                    ring(ui, &response, Some(style.active_fill), 6);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::RadioButton,
                            response.enabled(),
                            selected,
                            spec.label,
                        )
                    });
                    if response.has_focus() {
                        ui.memory_mut(|m| {
                            m.set_focus_lock_filter(
                                response.id,
                                egui::EventFilter {
                                    horizontal_arrows: true,
                                    vertical_arrows: true,
                                    ..Default::default()
                                },
                            );
                        });
                    }
                    response
                }
                ChoiceKind::Switch => {
                    // 保留框架的鍵盤、焦點和無障礙勾選狀態，使用獨立的滑軌繪製兩個位置。
                    let font = egui::TextStyle::Button.resolve(ui.style());
                    let ink = ui.visuals().text_color();
                    let galley = ui.painter().layout_no_wrap(spec.label.into(), font, ink);
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(galley.size().x + 48., 34_f32.max(galley.size().y)),
                        egui::Sense::click(),
                    );
                    let track = egui::Rect::from_center_size(
                        egui::pos2(rect.left() + 19., rect.center().y),
                        egui::vec2(38., 24.),
                    );
                    ui.painter().galley(
                        egui::pos2(rect.left() + 48., rect.center().y - galley.size().y / 2.),
                        galley,
                        ink,
                    );
                    let style = self.publication.query_control(
                        self.scope,
                        selected,
                        spec.disabled,
                        response.has_focus(),
                    );
                    let ink = if selected {
                        style.active_fill
                    } else {
                        self.tokens.surface.subtext
                    };
                    ui.painter().rect_filled(track, 12., color(ink));
                    let knob_x = if selected {
                        track.right() - 12.
                    } else {
                        track.left() + 12.
                    };
                    ui.painter().circle_filled(
                        egui::pos2(knob_x, track.center().y),
                        9.,
                        Color32::WHITE,
                    );
                    if response.has_focus() {
                        ui.painter().rect_stroke(
                            rect.expand(2.),
                            6.,
                            Stroke::new(2_f32, color(style.active_fill)),
                            egui::StrokeKind::Outside,
                        );
                    }
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Checkbox,
                            response.enabled(),
                            selected,
                            spec.label,
                        )
                    });
                    // 保留正式勾選值，用開關角色讓輔助技術區別於清單核取方塊。
                    ui.ctx().accesskit_node_builder(response.id, |node| {
                        node.set_role(egui::accesskit::Role::Switch);
                    });
                    response
                }
            }
        })
        .inner
    }
}

#[cfg(feature = "full")]
impl BricksUi<'_> {
    /// <summary>數字徽章、可操作列的進度與空態使用同一份快照，數量文字不依賴顏色。</summary>
    pub fn record_summary(&self, ui: &mut Ui, summary: bricks_components::RecordSummary) {
        let badge = self.tokens.badge(summary.badge.tone);
        ui.horizontal_wrapped(|ui| {
            Frame::new()
                .fill(color(badge.background))
                .corner_radius(10_f32)
                .inner_margin(egui::Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    ui.colored_label(color(badge.foreground), summary.badge_text());
                });
            let label = summary.page_text();
            fit_control(ui, &label, 0.);
            ui.label(label);
        });
        if let Some(p) = summary.progress {
            // 預設圓頭在 0% 也會畫一個進度點。空值保留完整底軌與輔助語意，避免誤解為已選取。
            let fill = if p.percent == 0 {
                Color32::TRANSPARENT
            } else {
                color(self.tokens.badge(p.tone).foreground)
            };
            let progress = ui
                .scope(|ui| {
                    ui.visuals_mut().extreme_bg_color = color(self.tokens.badge(p.tone).background);
                    ui.add(
                        egui::ProgressBar::new(f32::from(p.percent) / 100.)
                            .fill(fill)
                            .desired_height(6.),
                    )
                })
                .inner;
            ui.ctx().accesskit_node_builder(progress.id, |node| {
                node.set_label(p.label);
                node.set_value(summary.page_text());
            });
        }
        if let Some(empty) = summary.empty {
            ui.strong(empty.title);
            ui.label(empty.description);
        }
    }
}

#[cfg(feature = "full")]
mod table;
#[cfg(feature = "full")]
pub use table::TableColumn;

#[cfg(feature = "full")]
impl BricksUi<'_> {
    /// <summary>穩定掛載的條件按鈕，螢幕閱讀器讀取原標題和獨立的按下值。</summary>
    pub fn filter_chip(
        &self,
        ui: &mut Ui,
        chip: bricks_components::FilterChipSpec<'_>,
        enabled: bool,
    ) -> Response {
        let label = if chip.pressed {
            format!("✓ {}", chip.label)
        } else {
            chip.label.into()
        };
        fit_control(ui, &label, 2. * ui.spacing().button_padding.x);
        let response = ui
            .scope_builder(UiBuilder::new().id(self.choice_id(chip.mount)), |ui| {
                ui.add_enabled(
                    enabled,
                    egui::Button::selectable(chip.pressed, label)
                        .corner_radius(18.)
                        .min_size(egui::vec2(0., 36.)),
                )
            })
            .inner;
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(egui::accesskit::Role::Button);
            node.set_label(chip.label);
            node.set_toggled(chip.pressed.into());
        });
        ring(ui, &response, Some(self.tokens.control.active_fill), 18);
        response
    }

    /// <summary>展開狀態以布林值交付，與標題中的動詞同步。</summary>
    pub fn accordion_button(
        &self,
        ui: &mut Ui,
        button: ButtonSpec<'_>,
        panel: bricks_components::AccordionSpec<'_>,
    ) -> Response {
        let response = self.button(ui, button);
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_expanded(panel.expanded);
        });
        response
    }

    const STAT_WIDTH: f32 = 154.;

    /// <summary>主要值和比較基準同時呈現，控制卡片寬度以在窄視窗自動換行。</summary>
    pub fn stat_card(&self, ui: &mut Ui, spec: bricks_components::StatCardSpec<'_>) {
        let t = self.tokens.badge(spec.tone);
        Frame::new()
            .fill(color(t.background))
            .inner_margin(10)
            .corner_radius(10.)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width((Self::STAT_WIDTH - 20.).min(ui.available_width()));
                    let ink = color(t.foreground);
                    ui.colored_label(ink, spec.label);
                    ui.label(
                        egui::RichText::new(spec.value)
                            .size(22.)
                            .strong()
                            .color(ink),
                    );
                    ui.colored_label(ink, spec.trend);
                });
            });
    }

    /// <summary>收合僅隱藏統計，不隱藏關乎匯出範圍的提醒。</summary>
    pub fn filter_details(
        &self,
        ui: &mut Ui,
        counts: bricks_components::RecordScope,
        expanded: bool,
    ) {
        if expanded {
            // Frame 的實際寬度要到繪製後才會確定，先按含內距的卡寬預算決定斷行。
            let width = ui.available_width();
            let gap = ui.spacing().item_spacing.x;
            let columns = if width >= 3. * Self::STAT_WIDTH + 2. * gap {
                3
            } else if width >= 2. * Self::STAT_WIDTH + gap {
                2
            } else {
                1
            };
            for row in counts.cards().chunks(columns) {
                ui.horizontal(|ui| {
                    for item in row {
                        self.stat_card(ui, item.spec());
                    }
                });
            }
        }
        if let Some(warning) = counts.warning() {
            let t = self.tokens.badge(warning.tone);
            Frame::new()
                .fill(color(t.background))
                .corner_radius(8.)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.colored_label(color(t.foreground), counts.warning_title(warning.title));
                    ui.colored_label(color(t.foreground), warning.body);
                });
        }
    }
}
