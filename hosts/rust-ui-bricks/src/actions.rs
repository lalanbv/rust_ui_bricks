//! 共用核心規格的動作元件。導航與外部連結的實際目的地由應用決定。
use crate::{
    View,
    behavior::Orientation,
    components::{ButtonGroupSpec, KbdSpec, LinkSpec},
    skin::sized,
};
use egui::{CornerRadius, RichText, Stroke, vec2};
use std::hash::Hash;

impl View<'_> {
    /// <summary>以原生連結語義回報按下事件。外部標記只供識別，元件本身不開啟網址。</summary>
    pub fn link(&mut self, spec: LinkSpec<'_>) -> bool {
        let label = if spec.external {
            format!("{} ↗", spec.label)
        } else {
            spec.label.into()
        };
        let mut text = RichText::new(label)
            .font(sized(self.ui, 14., true))
            .color(self.t.blue);
        if spec.underline_always {
            text = text.underline();
        }
        let r = self.ui.add_enabled(!spec.disabled, egui::Link::new(text));
        self.ui.ctx().accesskit_node_builder(r.id, |n| {
            n.set_label(spec.label);
            n.set_role(egui::accesskit::Role::Link);
            if spec.external {
                n.set_description("外部連結");
            }
        });
        r.clicked()
    }
    /// <summary>游標說明與命令列可共用的按鍵提示。只顯示快捷鍵，不攔截應用事件。</summary>
    pub fn kbd(&mut self, spec: KbdSpec<'_>) {
        if spec.keys.is_empty() {
            return;
        }
        let t = self.t;
        self.ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4., 4.);
            for (i, key) in spec.keys.iter().enumerate() {
                if i > 0 {
                    ui.label(RichText::new("+").color(t.dim).size(12.));
                }
                egui::Frame::NONE
                    .corner_radius(t.cards.control_radius(6))
                    .stroke(Stroke::new(1_f32, t.border))
                    .fill(t.faint)
                    .inner_margin(egui::Margin::symmetric(7, 4))
                    .show(ui, |ui| {
                        ui.label(RichText::new(*key).color(t.text).size(12.5).strong());
                    });
            }
        });
    }
    /// <summary>共用邊線的等寬動作。文字超過可用欄寬時整組直排，保留原來順序與按鍵識別。</summary>
    pub fn button_group(&mut self, key: impl Hash, spec: ButtonGroupSpec<'_>) -> Option<usize> {
        let n = spec.labels.len();
        if n == 0 {
            return None;
        }
        let t = self.t;
        let font = sized(self.ui, 13.5, true);
        let width = self.ui.available_width().max(1.);
        let gap = if spec.attached { 0. } else { 6. };
        let cell = (width + gap) / (n as f32) - gap;
        let vertical = spec.orientation == Orientation::Vertical
            || spec.labels.iter().any(|s| {
                self.ui
                    .painter()
                    .layout_no_wrap((*s).into(), font.clone(), t.text)
                    .size()
                    .x
                    + 24.
                    > cell
            });
        let mut clicked = None;
        self.ui.push_id(key, |ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            let layout = if vertical {
                egui::Layout::top_down(egui::Align::Min)
            } else {
                egui::Layout::left_to_right(egui::Align::Center)
            };
            // 水平群組只分配單列高度，避免在捲動頁裡用整頁的剩餘高度置中。
            ui.allocate_ui_with_layout(vec2(width, 36.), layout, |ui| {
                for (i, label) in spec.labels.iter().enumerate() {
                    let selected = spec.active_index == Some(i);
                    let mut radius = CornerRadius::same(t.cards.control_radius(12));
                    if spec.attached {
                        if i > 0 {
                            radius.nw = 0;
                            if vertical {
                                radius.ne = 0;
                            } else {
                                radius.sw = 0;
                            }
                        }
                        if i + 1 < n {
                            radius.se = 0;
                            if vertical {
                                radius.sw = 0;
                            } else {
                                radius.ne = 0;
                            }
                        }
                    }
                    let text = RichText::new(*label).font(font.clone()).color(if selected {
                        t.on
                    } else {
                        t.text
                    });
                    let button = egui::Button::new(text)
                        .wrap()
                        .corner_radius(radius)
                        .fill(if selected { t.blue } else { t.faint })
                        .stroke(Stroke::new(1_f32, if selected { t.blue } else { t.line }));
                    let r = ui.add_sized(vec2(if vertical { width } else { cell }, 36.), button);
                    ui.ctx().accesskit_node_builder(r.id, |node| {
                        node.set_label(*label);
                        if spec.active_index.is_some() {
                            node.set_selected(selected);
                        }
                    });
                    if r.clicked() {
                        clicked = Some(i);
                    }
                }
            });
        });
        clicked
    }
}
