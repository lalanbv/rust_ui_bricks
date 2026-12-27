//! 應用回饋與資料展示。顏色全部來自目前卡片色盤，標題及文字可隨欄寬換行。
use crate::{
    SemanticTone, View,
    components::{AvatarSpec, CalloutSpec, ResultSpec, SkeletonSpec, TimelineSpec},
    skin::*,
};
use egui::{Align2, RichText, Sense, Stroke, vec2};

/// <summary>文字含義仍由標題提供，不用顏色作為唯一的狀態指示。</summary>
pub(crate) fn tone_ink(t: Palette, tone: SemanticTone) -> Ink {
    match tone {
        SemanticTone::Accent | SemanticTone::Info => t.marked,
        SemanticTone::Success => t.ok,
        SemanticTone::Danger => t.danger,
        SemanticTone::Neutral => t.dim,
        SemanticTone::Warning => {
            if t.paper.r() > 128 {
                hex(0x965000)
            } else {
                hex(0xffcd85)
            }
        }
    }
}
impl View<'_> {
    /// <summary>使用字母或姓名建立頭像。長名稱自動截短，完整名稱和狀態保留給輔助節點。</summary>
    pub fn avatar(&mut self, spec: AvatarSpec<'_>) {
        let t = self.t;
        let ink = tone_ink(t, spec.tone);
        let (rect, r) = self.ui.allocate_exact_size(vec2(48., 48.), Sense::hover());
        let p = self.ui.painter();
        let text: String = spec.initials.trim().chars().take(2).collect();
        p.circle(
            rect.center(),
            23.,
            mix(t.paper, ink, 0.11),
            Stroke::new(1_f32, mix(t.paper, ink, 0.21)),
        );
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            if text.is_empty() { "?" } else { &text },
            sized(self.ui, 16., true),
            ink,
        );
        p.circle(
            rect.right_bottom() - vec2(7., 7.),
            6.,
            if spec.online { t.ok } else { t.edge },
            Stroke::new(2_f32, t.paper),
        );
        self.ui.ctx().accesskit_node_builder(r.id, |n| {
            n.set_role(egui::accesskit::Role::Image);
            n.set_label(format!(
                "{} · {}",
                spec.initials,
                if spec.online { "線上" } else { "離線" }
            ));
        });
    }
    /// <summary>載入中保留文字骨架。僅在骨架可見且未要求減少動效時排程重繪。</summary>
    pub fn skeleton(&mut self, spec: SkeletonSpec) {
        if !spec.loading {
            return;
        }
        let (rect, r) = self
            .ui
            .allocate_exact_size(vec2(self.ui.available_width(), 62.), Sense::hover());
        self.ui.ctx().accesskit_node_builder(r.id, |n| {
            n.set_role(egui::accesskit::Role::Status);
            n.set_label("載入中");
            n.set_busy();
        });
        if !self.ui.is_rect_visible(rect) {
            return;
        }
        let phase = if spec.reduced_motion {
            0.
        } else {
            self.ui
                .ctx()
                .request_repaint_after(std::time::Duration::from_millis(40));
            self.ui.input(|i| ((i.time * 4.).sin() * 0.5 + 0.5) as f32)
        };
        let fill = mix(self.t.neutral, self.t.border, phase * 0.55);
        for (i, ratio) in [0.55, 1., 0.78].iter().enumerate() {
            let b = egui::Rect::from_min_size(
                rect.min + vec2(0., 3. + i as f32 * 21.),
                vec2(rect.width() * ratio, 13.),
            );
            self.ui
                .painter()
                .rect_filled(b, self.t.cards.control_radius(7), fill);
        }
    }
    /// <summary>時間軸保留資料原序。反向只影響繪製，連接線高度依換行後的實際文字計算。</summary>
    pub fn timeline(&mut self, spec: TimelineSpec<'_>) {
        let t = self.t;
        let mut last = None;
        self.ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 11.;
            for pos in 0..spec.items.len() {
                let item = spec.items[if spec.reverse {
                    spec.items.len() - pos - 1
                } else {
                    pos
                }];
                let point = ui.next_widget_position() + vec2(7., 9.);
                let ink = tone_ink(t, item.tone);
                if let Some(previous) = last {
                    ui.painter().line_segment(
                        [previous + vec2(0., 7.), point - vec2(0., 7.)],
                        Stroke::new(2_f32, t.line),
                    );
                }
                ui.painter()
                    .circle(point, 5., ink, Stroke::new(2_f32, mix(t.paper, ink, 0.2)));
                ui.horizontal_top(|ui| {
                    ui.add_space(12.);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.;
                        ui.label(RichText::new(item.timestamp).size(12.).color(ink));
                        ui.label(
                            RichText::new(item.title)
                                .font(sized(ui, 14., true))
                                .color(t.text),
                        );
                        if let Some(detail) = item.detail {
                            ui.label(RichText::new(detail).size(13.).color(t.dim));
                        }
                    });
                });
                last = Some(point);
            }
        });
    }
    /// <summary>訊息橫幅，僅在可關閉且確實啟動關閉按鈕時回傳真值。</summary>
    pub fn callout(&mut self, spec: CalloutSpec<'_>) -> bool {
        let t = self.t;
        let ink = tone_ink(t, spec.tone);
        let w = (self.ui.available_width() - 30.).max(1.);
        let r = egui::Frame::NONE
            .inner_margin(14)
            .fill(mix(t.paper, ink, 0.06))
            .corner_radius(t.cards.control_radius(14))
            .stroke(Stroke::new(1_f32, mix(t.paper, ink, 0.24)))
            .show(self.ui, |ui| {
                ui.set_width(w);
                let mut close = false;
                ui.horizontal_top(|ui| {
                    let label = RichText::new(spec.title)
                        .font(sized(ui, 14., true))
                        .color(ink);
                    let width = if spec.dismissible {
                        (w - 46.).max(1.)
                    } else {
                        w
                    };
                    ui.allocate_ui(vec2(width, 20.), |ui| {
                        ui.label(label);
                    });
                    if spec.dismissible {
                        let r = ui.add(
                            egui::Button::new(RichText::new("×").size(18.).color(ink))
                                .fill(t.paper)
                                .min_size(vec2(26., 26.))
                                .corner_radius(t.cards.control_radius(8)),
                        );
                        ui.ctx().accesskit_node_builder(r.id, |n| {
                            n.set_label(format!("關閉 {}", spec.title))
                        });
                        close = r.clicked();
                    }
                });
                ui.label(RichText::new(spec.body).size(13.5).color(t.text));
                close
            });
        self.ui.ctx().accesskit_node_builder(r.response.id, |n| {
            n.set_role(if spec.tone == SemanticTone::Danger {
                egui::accesskit::Role::Alert
            } else {
                egui::accesskit::Role::Status
            });
            n.set_label(spec.title);
            n.set_description(spec.body);
        });
        r.inner
    }
    /// <summary>結果頁搭配圖示、標題、說明及可選主動作。點擊時由應用決定下一步。</summary>
    pub fn result(&mut self, spec: ResultSpec<'_>) -> bool {
        let t = self.t;
        let ink = tone_ink(t, spec.tone);
        self.ui
            .vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(54., 54.), Sense::hover());
                let center = rect.center();
                let p = ui.painter();
                p.circle_filled(center, 26., mix(t.paper, ink, 0.1));
                let line = Stroke::new(3_f32, ink);
                match spec.tone {
                    SemanticTone::Success => {
                        p.add(egui::Shape::line(
                            vec![
                                center + vec2(-11., 0.),
                                center + vec2(-3., 8.),
                                center + vec2(12., -9.),
                            ],
                            line,
                        ));
                    }
                    SemanticTone::Danger => {
                        for d in [-9., 9.] {
                            p.line_segment([center + vec2(d, -9.), center + vec2(-d, 9.)], line);
                        }
                    }
                    _ => {
                        p.line_segment([center - vec2(0., 10.), center + vec2(0., 3.)], line);
                        p.circle_filled(center + vec2(0., 10.), 2., ink);
                    }
                }
                ui.label(
                    RichText::new(spec.title)
                        .font(sized(ui, 18., true))
                        .color(t.text),
                );
                ui.label(RichText::new(spec.subtitle).size(13.5).color(t.dim));
                spec.primary_action.is_some_and(|label| {
                    let mut view = View {
                        ui,
                        t,
                        theme: self.theme,
                    };
                    view.toolbar_button(label, 125., true, true).clicked()
                })
            })
            .inner
    }
}
