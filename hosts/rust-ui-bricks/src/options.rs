//! 可選色樣的受控選項。完整標籤和穩定識別不隨換欄或篩選改變。
use crate::{View, skin::*};
use egui::{Id, Response, Sense, Stroke, StrokeKind, WidgetInfo, WidgetType, vec2};
use std::hash::Hash;

/// <summary>以業務鍵識別一個選項。可單獨標記色樣、已選或停用狀態。</summary>
#[derive(Clone, Copy)]
pub struct OptionTile<'a> {
    key: Id,
    label: &'a str,
    group: Option<&'a str>,
    swatch: Option<Ink>,
    selected: bool,
    disabled: bool,
}
impl<'a> OptionTile<'a> {
    /// <summary>為同一組內的每個選項指定不同且穩定的鍵。</summary>
    pub fn new(key: impl Hash, label: &'a str, selected: bool) -> Self {
        Self {
            key: Id::new(key),
            label,
            group: None,
            swatch: None,
            selected,
            disabled: false,
        }
    }
    /// <summary>讓輔助節點宣告分組與項目全名。視覺標籤仍只顯示項目本身。</summary>
    pub fn group(mut self, label: &'a str) -> Self {
        self.group = Some(label);
        self
    }
    /// <summary>加入實際使用的品牌色。</summary>
    pub fn swatch(mut self, color: Ink) -> Self {
        self.swatch = Some(color);
        self
    }
    /// <summary>停用後保留內容，不能透過滑鼠、鍵盤或輔助節點執行。</summary>
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl View<'_> {
    /// <summary>自動折行的選項網格。每列最多指定欄數，已選值由應用持有。空集合不佔空間。</summary>
    pub fn option_grid(
        &mut self,
        id: impl Hash,
        items: &[OptionTile<'_>],
        max_columns: usize,
    ) -> Option<usize> {
        if items.is_empty() {
            return None;
        }
        let group = self.ui.make_persistent_id(id);
        let t = self.t;
        let font = sized(self.ui, 13., true);
        let mut min = 58_f32;
        for item in items {
            let label = self
                .ui
                .painter()
                .layout_no_wrap(item.label.into(), font.clone(), t.text);
            min = min.max(label.size().x + if item.swatch.is_some() { 41. } else { 22. });
        }
        let gap = t.cards.spacing().y * 0.5 + 1.;
        let width = self.ui.available_width();
        let cols = (((width + gap) / (min + gap)).floor() as usize)
            .clamp(1, max_columns.max(1).min(items.len()));
        let step = (width + gap) / cols as f32;
        let rows = items.len().div_ceil(cols);
        let height = 34.;
        let (_, area) = self
            .ui
            .allocate_space(vec2(width, rows as f32 * (height + gap) - gap));
        let mut result = None;
        for (i, item) in items.iter().enumerate() {
            let offset = vec2(
                ((i % cols) as f32 * step).round(),
                (i / cols) as f32 * (height + gap),
            );
            let pos = area.min + offset;
            let end = area.left() + (((i % cols + 1) as f32) * step).round() - gap;
            let rect = egui::Rect::from_min_max(pos, egui::pos2(end, pos.y + height));
            let key = group.with(item.key);
            let mut slot = self
                .ui
                .new_child(egui::UiBuilder::new().id_salt(key).max_rect(rect));
            if item.disabled {
                slot.disable();
            }
            let r = slot.interact(rect, key, Sense::click());
            r.widget_info(|| {
                WidgetInfo::selected(
                    WidgetType::SelectableLabel,
                    r.enabled(),
                    item.selected,
                    item.group.map_or_else(
                        || item.label.to_owned(),
                        |group| format!("{group} · {}", item.label),
                    ),
                )
            });
            if r.clicked() && r.enabled() {
                r.request_focus();
                result = Some(i);
            }
            let (fill, edge, ink) = if !r.enabled() {
                (t.neutral, t.neutral, t.dim)
            } else if item.selected {
                (t.chosen, t.blue, t.marked)
            } else if r.hovered() {
                (t.faint, t.blue, t.blue)
            } else {
                (t.paper, t.border, t.text)
            };
            slot.painter().rect(
                rect,
                t.cards.control_radius(11),
                fill,
                Stroke::new(1_f32, edge),
                StrokeKind::Inside,
            );
            if r.has_focus() {
                slot.painter().rect_stroke(
                    rect.expand(2.),
                    t.cards.control_radius(11) + 2,
                    Stroke::new(1.5_f32, t.blue),
                    StrokeKind::Outside,
                );
            }
            let s = Sheet {
                ui: &mut slot,
                origin: pos,
                t,
                zoom: 1.,
                key: "option",
            };
            let w = rect.width().floor() as i32;
            if let Some(color) = item.swatch {
                s.dot(16, 17, 6., color);
                if item.selected {
                    s.ring(16, 17, 8.5, 1.25, t.blue);
                }
                s.leading((30, 0, w - 36, 34), item.label, 13., true, ink);
            } else {
                s.fitted((6, 0, w - 12, 34), item.label, 13., true, ink);
            }
        }
        result
    }
    /// <summary>帶圖示的區段小標題，和導覽列採用同一組圖示。</summary>
    pub fn section(&mut self, icon: crate::Icon, label: &str) {
        // 先用實際字型和可用欄寬量測。排序摘要、已選條件及大字模式都可自然增高。
        let font = sized(self.ui, 16.5 * self.control_appearance().scale, true);
        let width = (self.ui.available_width().floor() - 37.).max(1.);
        let ink = self.t.text;
        let mut text = self
            .ui
            .painter()
            .layout(label.to_owned(), font.clone(), ink, width);
        // 摘要過長時優先保留完整的日期、時段和人數，避免把「3 人」的單位擠到下一行。
        if text.rows.len() > 1
            && let Some((title, details)) = label.split_once(" · ")
        {
            text = self
                .ui
                .painter()
                .layout(format!("{title}\n{details}"), font, ink, width);
        }
        let height = text.size().y.max(30.);
        self.block("section", 0., height, |s, _| {
            s.tile(
                (0, 1, 28, 28),
                s.t.cards.control_radius(8),
                s.t.chosen,
                CLEAR,
            );
            icon.draw(s, 14, 15, s.t.marked);
            let y = (height - text.size().y) * 0.5;
            s.ui.painter().galley(s.origin + vec2(37., y), text, ink);
        });
    }
    /// <summary>工具列中的標題、狀態點與可選返回操作。預留右側按鈕空間，窄版讓狀態文字排到次行。</summary>
    pub fn page_title(
        &mut self,
        width: f32,
        title: &str,
        status: &str,
        dirty: bool,
        embedded: bool,
    ) -> bool {
        let w = width.min(self.ui.available_width()).max(1.);
        let (rect, _) = self.ui.allocate_exact_size(vec2(w, 36.), Sense::hover());
        let t = self.t;
        let s = &Sheet {
            ui: self.ui,
            origin: rect.min,
            t,
            zoom: 1.,
            key: "page-header",
        };
        let w = w.floor() as i32;
        if embedded {
            s.tile((0, 3, 30, 30), t.cards.control_radius(9), t.chosen, CLEAR);
            s.path(&[(18, 11), (11, 18), (18, 25)], 1.9, t.marked);
        } else {
            crate::Icon::Layers.draw(s, 14, 18, t.blue);
        }
        // 工具列中只分配標題本身的寬度，保留其餘空間給主頁動作。
        let end = (46 + title.chars().count() as i32 * 20)
            .clamp(126, 236)
            .min(w);
        // 兩個欄位放不下時，把狀態移到標題下方，不能只留下帳戶名稱後的分隔符。
        let status_width =
            s.ui.painter()
                .layout_no_wrap(status.to_owned(), sized(s.ui, 12., false), t.dim)
                .size()
                .x
                .ceil() as i32;
        let stacked = !status.is_empty() && w < end + 20 + status_width;
        let dot = if dirty { t.blue } else { t.ok };
        if stacked {
            s.leading((36, 0, (w - 36).max(1), 20), title, 16., true, t.text);
            s.dot(40, 28, 2.5, dot);
            s.leading((48, 20, (w - 48).max(1), 16), status, 12., false, t.dim);
            // 自訂工作區名稱長於第二行時，指標也能查閱完整名稱。
            if status_width > w - 48 {
                s.ui.interact(rect, s.ui.id().with("page-status"), Sense::hover())
                    .on_hover_text(status);
            }
        } else {
            s.leading((36, 0, (end - 33).max(1), 36), title, 19., true, t.text);
            if !status.is_empty() {
                s.dot(end + 9, 18, 3., dot);
                s.leading((end + 18, 0, w - end - 18, 36), status, 12., false, t.dim);
            }
        }
        embedded && s.click((0, 0, end, 36), "返回上一頁")
    }
    /// <summary>以確切寬度配置工具列動作。保留原生按鈕語義及可復焦的回應。</summary>
    pub fn toolbar_button(
        &mut self,
        label: &str,
        width: f32,
        primary: bool,
        enabled: bool,
    ) -> Response {
        let t = self.t;
        let color = if !enabled {
            t.dim
        } else if primary {
            t.on
        } else {
            t.text
        };
        let font = sized(self.ui, 13., true);
        let button = egui::Button::new(egui::RichText::new(label).font(font).color(color))
            .min_size(vec2(width, 34.))
            .corner_radius(t.cards.control_radius(12))
            .fill(if !enabled {
                t.neutral
            } else if primary {
                t.blue
            } else {
                t.paper
            })
            .stroke(Stroke::new(
                1_f32,
                if !enabled {
                    t.line
                } else if primary {
                    t.blue
                } else {
                    t.border
                },
            ));
        let response = self.ui.add_enabled(enabled, |ui: &mut egui::Ui| {
            ui.add_sized(vec2(width, 34.), button)
        });
        // 原生按鈕指定底色後要自行補足懸停、按下和鍵盤焦點，保持按鈕尺寸不變。
        if response.enabled() && (response.hovered() || response.is_pointer_button_down_on()) {
            let opacity = if response.is_pointer_button_down_on() {
                0.16
            } else {
                0.07
            };
            self.ui.painter().rect_filled(
                response.rect,
                t.cards.control_radius(12),
                if primary { t.on } else { t.blue }.gamma_multiply(opacity),
            );
        }
        if response.has_focus() {
            self.ui.painter().rect_stroke(
                response.rect.expand(2.),
                t.cards.control_radius(12) + 2,
                Stroke::new(2_f32, t.focus_ink()),
                StrokeKind::Outside,
            );
        }
        response
    }
}

impl View<'_> {
    /// <summary>有分組名稱的單選按鈕。選取結果依陣列原始順序回傳，方向鍵循環並跳過停用項。</summary>
    pub fn radio_group<const N: usize>(
        &mut self,
        key: impl Hash,
        legend: &str,
        items: &[OptionTile<'_>; N],
    ) -> Option<usize> {
        use crate::behavior::{SegmentedEngine, SegmentedKey};
        use egui::{Key, Modifiers, RichText};
        let selected = items.iter().position(|o| o.selected);
        let mut engine = SegmentedEngine::<N>::new(N, selected.unwrap_or_default()).ok()?;
        for (i, item) in items.iter().enumerate() {
            if item.disabled {
                let _ = engine.set_disabled(i, true);
            }
        }
        self.label(legend);
        let mut chosen = None;
        let mut ids = Vec::with_capacity(N);
        let t = self.t;
        self.ui.push_id(key, |ui| {
            ui.spacing_mut().item_spacing = vec2(12., 8.);
            ui.spacing_mut().icon_width = 18.;
            ui.visuals_mut().selection.bg_fill = t.blue;
            ui.horizontal_wrapped(|ui| {
                for (index, item) in items.iter().enumerate() {
                    let r = ui
                        .push_id(item.key, |ui| {
                            crate::fields::choice_skin(ui, t, item.selected);
                            ui.add_enabled(
                                !item.disabled,
                                egui::RadioButton::new(
                                    item.selected,
                                    RichText::new(item.label).size(14.).color(if item.selected {
                                        t.marked
                                    } else {
                                        t.text
                                    }),
                                ),
                            )
                        })
                        .inner;
                    ids.push(r.id);
                    ui.ctx().accesskit_node_builder(r.id, |n| {
                        n.set_label(format!("{legend} · {}", item.label))
                    });
                    if r.clicked() {
                        chosen = Some(index);
                    }
                    if r.enabled() && r.has_focus() {
                        for (key, action) in [
                            (Key::ArrowRight, SegmentedKey::Next),
                            (Key::ArrowDown, SegmentedKey::Next),
                            (Key::ArrowLeft, SegmentedKey::Prev),
                            (Key::ArrowUp, SegmentedKey::Prev),
                            (Key::Home, SegmentedKey::Home),
                            (Key::End, SegmentedKey::End),
                        ] {
                            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                                let _ = engine.select(index);
                                chosen = Some(engine.handle_key(action));
                                break;
                            }
                        }
                    }
                }
            });
        });
        if let Some(i) = chosen {
            self.ui.memory_mut(|m| m.request_focus(ids[i]));
        }
        chosen.filter(|&i| Some(i) != selected)
    }
}
