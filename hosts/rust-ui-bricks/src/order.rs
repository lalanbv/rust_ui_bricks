//! 展廳與自動分欄共用的垂直重排清單。狀態屬於使用端，順序只在放下時更改。
use crate::{
    behavior::{Rect, SortableEngine},
    skin::*,
};
use egui::{Key, Modifiers, Sense, WidgetInfo, WidgetType};

/// <summary>清單點擊與順序變動分開回報。識別值不受重新排序影響。</summary>
#[derive(Default, Debug, PartialEq, Eq)]
pub struct OrderEvent {
    pub opened: Option<u64>,
    pub changed: bool,
}

impl Sheet<'_> {
    /// <summary>拖動時只顯示預覽順序，放開才提交。鍵盤用空白鍵取放，退出鍵取消。</summary>
    pub fn sortable<const N: usize>(
        &self,
        area: Box2,
        order: &mut SortableEngine<N>,
        mut draw: impl FnMut(u64, i32, bool) -> bool,
    ) -> OrderEvent {
        let mut result = OrderEvent::default();
        let (x, y, w, h) = area;
        if w < 52 || h < 24 || order.preview_slice().is_empty() {
            order.cancel();
            return result;
        }
        let ui = &self.ui;
        let enabled = ui.is_enabled()
            && ui.input(|i| i.focused)
            && ui.ctx().memory(|m| m.allows_interaction(ui.layer_id()));
        let key = ui.id().with((self.key, "order", x, y));
        // 預覽會改變項目所在列，拖曳捕捉與鍵盤焦點必須跟隨資料識別，不能跟隨列序。
        if let Some(id) = order.active_id() {
            let focused = ui.memory(|m| m.has_focus(key.with(id)));
            if !enabled || !focused || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                order.cancel();
            } else {
                for (arrow, delta) in [(Key::ArrowUp, -1), (Key::ArrowDown, 1)] {
                    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, arrow)) {
                        // 首次取得焦點的下一幀，宿主可能已排入方向巡覽。已用於重排的按鍵不再移走焦點。
                        ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                        order.keyboard_step(delta);
                    }
                }
            }
        }
        let mut hovered = None;
        for (index, &id) in order.preview_slice().iter().enumerate() {
            let cy = y + index as i32 * (h + 10) + h / 2;
            let grip = x + w - 29;
            let b = (grip - 26, cy - (h.min(52) / 2), 51, h.min(52));
            let r = ui
                .interact(self.rect(b), key.with(id), Sense::click_and_drag())
                .on_hover_cursor(egui::CursorIcon::Grab);
            r.widget_info(|| {
                WidgetInfo::labeled(
                    WidgetType::Button,
                    ui.is_enabled(),
                    format!("調整第 {} 項順序，空白鍵取放，上下鍵移動", index + 1),
                )
            });
            if r.has_focus() && order.active_id() == Some(id) {
                ui.memory_mut(|m| {
                    m.set_focus_lock_filter(
                        r.id,
                        egui::EventFilter {
                            vertical_arrows: true,
                            ..Default::default()
                        },
                    )
                });
            }
            if enabled && (r.clicked() || r.drag_started() || r.dragged() || r.drag_stopped()) {
                hovered = Some((id, cy, r));
            }
        }
        if let Some((id, cy, r)) = hovered {
            if r.clicked() {
                r.request_focus();
                if order.active_id() == Some(id) {
                    result.changed = order.drop_commit().unwrap_or(false);
                } else {
                    order.cancel();
                    let _ = order.keyboard_pickup(id);
                }
            }
            if r.drag_started() {
                r.request_focus();
                order.cancel();
                let start = ui
                    .input(|i| i.pointer.press_origin())
                    .map_or(cy, |p| ((p.y - self.origin.y) / self.zoom).round() as i32);
                let _ = order.pointer_arm(id, true, x + w - 29, start, 2);
            }
            if (r.dragged() || r.drag_stopped())
                && let Some(pos) = r.interact_pointer_pos()
            {
                let rects: [Rect; N] = std::array::from_fn(|i| Rect {
                    x,
                    y: y + i as i32 * (h + 10),
                    width: w,
                    height: h,
                });
                order.pointer_move(
                    x + w - 29,
                    ((pos.y - self.origin.y) / self.zoom).round() as i32,
                    &rects,
                );
            }
            if r.drag_stopped() {
                result.changed = order.drop_commit().unwrap_or(false);
            }
        }
        // 整幀使用同一份預覽，避免指標跨越多列時把一項重畫兩次。
        for (index, &id) in order.preview_slice().iter().enumerate() {
            let cy = y + index as i32 * (h + 10) + h / 2;
            let active = order.active_id() == Some(id);
            let focused = ui.memory(|m| m.has_focus(key.with(id)));
            self.tile(
                (x, cy - h / 2, w, h),
                15,
                self.t.faint,
                if active || focused {
                    self.t.blue
                } else {
                    self.t.line
                },
            );
            if draw(id, cy, active) {
                result.opened = Some(id);
            }
            for dx in [w - 31, w - 27] {
                for dy in [-4, 0, 4] {
                    self.dot(
                        x + dx,
                        cy + dy,
                        0.8,
                        if active { self.t.blue } else { self.t.edge },
                    );
                }
            }
        }
        result
    }
}
