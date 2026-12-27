//! 直接嵌入已有的 egui 介面。焦點與事件由父介面管理，元件不安裝全域樣式。
#[cfg(any(feature = "switch", feature = "badge"))]
use super::color;
#[cfg(any(feature = "button", feature = "badge"))]
use bricks_components::Component;
use bricks_components::{Interaction, style::Styles};
use egui::{Response, Ui};

/// <summary>只在子介面覆寫按鈕狀態。鍵盤、指標和輔助技術共用同一啟動資格。</summary>
#[cfg(feature = "button")]
pub fn button(
    ui: &mut Ui,
    styles: Styles<'_>,
    spec: bricks_components::ButtonSpec<'_>,
) -> Response {
    use super::{fit_control, ring, set_button};
    let state = Interaction {
        disabled: !ui.is_enabled(),
        focus_visible: true,
        ..Default::default()
    };
    let idle = spec.style(styles, state);
    fit_control(ui, spec.label, 2. * ui.spacing().button_padding.x);
    let response = ui
        .push_id(("bricks.button", spec.mount), |ui| {
            let w = &mut ui.visuals_mut().widgets;
            set_button(&mut w.inactive, idle);
            set_button(
                &mut w.hovered,
                spec.style(
                    styles,
                    Interaction {
                        hovered: true,
                        ..state
                    },
                ),
            );
            set_button(
                &mut w.active,
                spec.style(
                    styles,
                    Interaction {
                        pressed: true,
                        ..state
                    },
                ),
            );
            set_button(&mut w.noninteractive, idle);
            ui.visuals_mut().disabled_alpha = 1.;
            let button = egui::Button::new(spec.label)
                .min_size(egui::vec2(0., f32::from(idle.min_height_px)));
            ui.add_enabled(spec.activation().is_some(), button)
        })
        .inner;
    ring(ui, &response, idle.focus_ring, idle.radius_px);
    if let Some(hint) = spec.shortcut_hint {
        return response.on_hover_text(hint);
    }
    response
}

/// <summary>沿用宿主焦點和鍵盤輸入。只交付這次點擊的目標值，不在繪製中改動應用資料。</summary>
#[cfg(feature = "switch")]
pub fn switch(
    ui: &mut Ui,
    styles: Styles<'_>,
    spec: bricks_components::SwitchSpec<'_>,
) -> (Response, Option<bricks_components::ChoiceChange>) {
    use egui::{Stroke, StrokeKind, pos2, vec2};
    super::fit_control(ui, spec.label, 48.);
    let plan = spec.plan(
        styles,
        Interaction {
            disabled: !ui.is_enabled(),
            focus_visible: true,
            ..Default::default()
        },
    );
    let response = ui
        .push_id(("bricks.switch", spec.mount), |ui| {
            if plan.change.is_none() {
                ui.disable();
            }
            let font = egui::TextStyle::Button.resolve(ui.style());
            let ink = color(plan.label);
            let text = ui.painter().layout_no_wrap(spec.label.into(), font, ink);
            let size = vec2(
                text.size().x + 48.,
                text.size().y.max(f32::from(plan.min_height_px)),
            );
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
            if ui.is_rect_visible(rect) {
                let rtl = styles.appearance.direction.is_rtl();
                let x = if rtl {
                    rect.right() - 19.
                } else {
                    rect.left() + 19.
                };
                let center = pos2(x, rect.center().y);
                let track = egui::Rect::from_center_size(center, vec2(38., 24.));
                ui.painter().rect(
                    track,
                    12.,
                    color(plan.track),
                    Stroke::new(1_f32, color(plan.edge)),
                    StrokeKind::Inside,
                );
                let thumb = center + vec2(if spec.checked != rtl { 7. } else { -7. }, 0.);
                ui.painter().circle_filled(thumb, 9., color(plan.thumb));
                let origin = pos2(
                    rect.left() + if rtl { 0. } else { 48. },
                    center.y - text.size().y * 0.5,
                );
                ui.painter().galley(origin, text, ink);
                super::ring(ui, &response, plan.focus, 6);
            }
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Checkbox,
                    response.enabled(),
                    spec.checked,
                    spec.label,
                )
            });
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_role(egui::accesskit::Role::Switch)
            });
            response
        })
        .inner;
    let change = if response.clicked() {
        plan.change
    } else {
        None
    };
    (response, change)
}

/// <summary>可讀文字徽章與純圓點共用語義色。圓點以完整名稱供輔助技術與提示閱讀。</summary>
#[cfg(feature = "badge")]
pub fn badge(ui: &mut Ui, styles: Styles<'_>, spec: bricks_components::BadgeSpec<'_>) -> Response {
    let paint = spec.style(styles, Interaction::default());
    let ink = color(paint.foreground);
    if spec.dot_only {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(12., 12.), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 5., ink);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, true, spec.to_string())
        });
        return response.on_hover_ui(|ui| {
            ui.label(spec.to_string());
        });
    }
    egui::Frame::NONE
        .fill(color(paint.background))
        .stroke(egui::Stroke::new(1_f32, color(paint.border)))
        .corner_radius(f32::from(paint.radius_px))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(spec.to_string()).color(ink))
        })
        .inner
}
