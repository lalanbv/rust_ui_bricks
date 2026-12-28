//! 展廳與自動分欄共用的垂直重排清單。狀態屬於使用端，順序只在放下時更改。
use crate::{
    behavior::{
        CoordinateSpace, DragPoint, DropBounds, IndicatorGeometry, Rect, SortableEngine,
        SortablePhase, SortableSensor,
    },
    skin::*,
    tokens::{Direction, GeometryRevision},
};
use egui::{Event, Key, Modifiers, PointerButton, Sense, WidgetInfo, WidgetType};

/// <summary>行程和工作台共用原始輸入順序。Tab 只觀察不消耗，正常觸控放開後的 PointerGone 不算中斷。</summary>
pub(crate) fn drag_interrupted(ui: &egui::Ui, pointer: bool) -> bool {
    ui.input(|i| {
        let mut released = false;
        for event in &i.raw.events {
            match event {
                Event::Key {
                    key: Key::Tab | Key::Escape,
                    pressed: true,
                    ..
                }
                | Event::WindowFocused(false) => {
                    return true;
                }
                Event::Touch {
                    phase: egui::TouchPhase::Cancel,
                    ..
                } if pointer => {
                    return true;
                }
                Event::PointerGone if pointer && !released => {
                    return true;
                }
                Event::PointerButton {
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    released = true;
                }
                _ => {}
            }
        }
        false
    })
}

/// <summary>清單點擊與順序變動分開回報。識別值不受重新排序影響。</summary>
#[derive(Default, Debug, PartialEq, Eq)]
pub struct OrderEvent {
    pub opened: Option<u64>,
    pub changed: bool,
}

/// <summary>滑鼠移動不會抹掉鍵盤焦點。只在切換輸入方式時更新，同幀以最後一個有效動作為準。</summary>
fn keyboard_focus(ui: &egui::Ui, key: egui::Id) -> bool {
    let changed = ui.input(|i| {
        i.raw.events.iter().rev().find_map(|e| match e {
            Event::PointerButton { pressed: true, .. } | Event::WindowFocused(false) => Some(false),
            Event::Key { pressed: true, .. } | Event::AccessKitActionRequest(_) => Some(true),
            _ => None,
        })
    });
    let key = key.with("focus-visible");
    if let Some(visible) = changed {
        ui.data_mut(|d| d.insert_temp(key, visible));
        return visible;
    }
    ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false)
}

/// <summary>已解析的裝飾值只交給畫筆與游標。命中、排序與鍵盤均使用原本的列矩形。</summary>
struct RowPaint {
    radius: u8,
    shadow: u8,
    line: f32,
    cursor: egui::CursorIcon,
}

impl Sheet<'_> {
    /// <summary>拖動時只顯示預覽順序，放開才提交。鍵盤用空白鍵取放，退出鍵取消。</summary>
    pub fn sortable<const N: usize>(
        &self,
        area: Box2,
        order: &mut SortableEngine<N>,
        draw: impl FnMut(u64, i32, bool) -> bool,
    ) -> OrderEvent {
        self.paint_order(
            area,
            order,
            RowPaint {
                radius: 15,
                shadow: 0,
                line: 2.,
                cursor: egui::CursorIcon::Grab,
            },
            draw,
        )
    }

    /// <summary>沿用相同的原生重排控制項，套用已驗證的預覽圓角、陰影、游標與線寬。強制色時不畫陰影。</summary>
    #[cfg(feature = "settings")]
    pub fn sortable_decorated<const N: usize>(
        &self,
        area: Box2,
        order: &mut SortableEngine<N>,
        style: crate::DragDecoration,
        forced_colors: bool,
        draw: impl FnMut(u64, i32, bool) -> bool,
    ) -> OrderEvent {
        use crate::DragCursor;
        let cursor = match style.cursor() {
            DragCursor::Grab => egui::CursorIcon::Grab,
            DragCursor::Grabbing => egui::CursorIcon::Grabbing,
            DragCursor::Move => egui::CursorIcon::Move,
            DragCursor::Horizontal => egui::CursorIcon::ResizeHorizontal,
            DragCursor::Vertical => egui::CursorIcon::ResizeVertical,
        };
        self.paint_order(
            area,
            order,
            RowPaint {
                radius: style.radius() as u8,
                shadow: style.shadow(forced_colors) as u8,
                line: f32::from(style.line_width()),
                cursor,
            },
            draw,
        )
    }

    /// <summary>一般與自訂外觀共用同一個輸入迴圈，預覽不建立新的節點。</summary>
    fn paint_order<const N: usize>(
        &self,
        area: Box2,
        order: &mut SortableEngine<N>,
        paint: RowPaint,
        mut draw: impl FnMut(u64, i32, bool) -> bool,
    ) -> OrderEvent {
        let mut result = OrderEvent::default();
        let (x, y, w, h) = area;
        if w < 52 || h < 24 || order.preview_slice().is_empty() {
            order.cancel();
            return result;
        }
        let ui = &self.ui;
        let prior = order.active_id();
        let pointer = order.sensor() == Some(SortableSensor::Pointer);
        let interrupted = drag_interrupted(ui, pointer || order.sensor().is_none());
        if order.active_id().is_some() && interrupted {
            ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        }
        let enabled = ui.is_enabled()
            && !interrupted
            && ui.input(|i| i.focused)
            && ui.ctx().memory(|m| m.allows_interaction(ui.layer_id()));
        let key = ui.id().with((self.key, "order", x, y));
        let keyboard = keyboard_focus(ui, key);
        // 預覽會改變項目所在列，拖曳捕捉與鍵盤焦點必須跟隨資料識別，不能跟隨列序。
        if let Some(id) = order.active_id() {
            let focused = ui.memory(|m| m.has_focus(key.with(id)));
            if !enabled
                || !focused
                || (pointer
                    && ui.input(|i| !i.pointer.primary_down() && !i.pointer.primary_released()))
            {
                order.cancel();
            } else if !pointer {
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
                .on_hover_cursor(paint.cursor);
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
                            escape: true,
                            ..Default::default()
                        },
                    )
                });
            }
            if enabled
                && (r.clicked()
                    || r.drag_started_by(PointerButton::Primary)
                    || r.dragged_by(PointerButton::Primary)
                    || r.drag_stopped_by(PointerButton::Primary))
            {
                hovered = Some((id, cy, r));
            }
        }
        if let Some((id, cy, r)) = hovered {
            if r.clicked() && !pointer && !order.awaiting_publication() {
                r.request_focus();
                if order.active_id() == Some(id) {
                    result.changed = order.drop_commit().unwrap_or(false);
                } else {
                    order.cancel();
                    let _ = order.keyboard_pickup(id);
                }
            }
            if r.drag_started_by(PointerButton::Primary) && !order.awaiting_publication() {
                r.request_focus();
                order.cancel();
                let start = ui
                    .input(|i| i.pointer.press_origin())
                    .map_or(cy, |p| ((p.y - self.origin.y) / self.zoom).round() as i32);
                let _ = order.pointer_arm(id, true, x + w - 29, start, 3);
            }
            if order.sensor() == Some(SortableSensor::Pointer) && order.active_id() == Some(id) {
                // 鎖定軸只影響清單內碰撞。未裁切前的實際指標必須在當幀可見區內。
                let height = (h + 10) * order.committed_slice().len() as i32 - 10;
                let bounds = self
                    .rect((x, y, w, height))
                    .intersect(ui.clip_rect())
                    .intersect(ui.ctx().content_rect());
                let pos = r.interact_pointer_pos().filter(|p| bounds.contains(*p));
                if let Some(pos) = pos {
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
                } else {
                    order.clear_target();
                }
                if r.drag_stopped_by(PointerButton::Primary) {
                    result.changed = order.drop_commit().unwrap_or(false);
                }
            }
        }
        // 捕捉隨節點消失時，框架可能只回報按鍵已放開。
        if order.sensor() == Some(SortableSensor::Pointer)
            && !ui.input(|i| i.pointer.primary_down())
        {
            order.cancel();
        }
        // 整幀使用同一份預覽，避免指標跨越多列時把一項重畫兩次。
        for (index, &id) in order.preview_slice().iter().enumerate() {
            let cy = y + index as i32 * (h + 10) + h / 2;
            let active = order.active_id() == Some(id);
            // 重排後繼續使用原把手節點。即時區僅更新當前項目，避免每列同時宣告。
            if active || prior == Some(id) {
                let action = if active {
                    "移動中"
                } else if result.changed {
                    "已放下"
                } else {
                    "已取消"
                };
                ui.ctx().accesskit_node_builder(key.with(id), |node| {
                    node.set_live(egui::accesskit::Live::Polite);
                    node.set_value(format!(
                        "{action}，第 {} 項，共 {} 項",
                        index + 1,
                        order.preview_slice().len()
                    ));
                });
            }
            let focused = keyboard && ui.memory(|m| m.has_focus(key.with(id)));
            let preview = active && order.phase() == SortablePhase::Dragging;
            if preview && paint.shadow > 0 {
                self.shadow(
                    (x, cy - h / 2, w, h),
                    paint.radius,
                    (paint.shadow / 2) as i8,
                    paint.shadow,
                    30,
                );
            }
            self.tile(
                (x, cy - h / 2, w, h),
                if preview { paint.radius } else { 15 },
                if preview { self.t.chosen } else { self.t.faint },
                if focused { self.t.blue } else { self.t.line },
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
            // 這條線與背景只用畫筆，不掛載副本、不註冊命中區，也不增加輔助樹節點。
            // 每次排版就地取樣和繪製，不將縮放後的像素帶回核心。
            if preview
                && let Some(revision) = ui
                    .ctx()
                    .cumulative_frame_nr()
                    .checked_add(1)
                    .and_then(GeometryRevision::from_raw)
                && let Some(IndicatorGeometry::Line { left, right }) =
                    order.vertical_indicator(DropBounds {
                        origin: DragPoint {
                            revision,
                            space: CoordinateSpace::Container,
                            x,
                            y: cy - h / 2,
                        },
                        width: w,
                        height: h,
                        indent: 0,
                        direction: if ui.layout().prefer_right_to_left() {
                            Direction::Rtl
                        } else {
                            Direction::Ltr
                        },
                    })
            {
                ui.painter().line_segment(
                    [self.p(left.x, left.y), self.p(right.x, right.y)],
                    egui::Stroke::new(paint.line * self.zoom, self.t.blue),
                );
            }
        }
        result
    }
}
