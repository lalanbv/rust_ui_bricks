//! 展廳和自動排版共用的可重用控制項。只依賴呼叫端的值，不讀應用資料。
use super::skin::*;
use bricks_behavior::{CalendarEngine, OtpEngine, SeatState};
use egui::{Key, Sense};
use std::ops::RangeInclusive;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateEvent {
    Unchanged,
    MonthChanged,
    Selected,
    Rejected,
}
impl Sheet<'_> {
    /// <summary>按可用寬度等分當前列的選項。回傳是否發生實際變更。</summary>
    pub fn segmented(&self, b: Box2, labels: &[&str], current: &mut usize) -> bool {
        let group = self.ui.id().with((self.key, "segments", b.0, b.1));
        self.segmented_rows(b, labels, current, labels.len(), group)
    }
    /// <summary>分段控制項跨列仍是一組。橫向逐項移動，縱向依欄位移動，首尾鍵直達端點。</summary>
    pub(crate) fn segmented_rows(
        &self,
        b: Box2,
        labels: &[&str],
        current: &mut usize,
        per: usize,
        group: egui::Id,
    ) -> bool {
        let t = self.t;
        let n = labels.len();
        if n == 0 || per == 0 || b.2 < 8 || b.3 < 8 {
            return false;
        }
        let before = *current;
        // 先處理鍵盤，再繪製整組，往前移動時也能於同一幀更新標記。
        if self.ui.is_enabled()
            && let Some(index) = self.ui.memory(|m| {
                let focused = m.focused()?;
                (0..n).find(|&i| focused == group.with(i))
            })
        {
            let mut target = None;
            let step = if per == n { 1 } else { per };
            for (key, next) in [
                (Key::ArrowRight, (index + 1) % n),
                (Key::ArrowLeft, (index + n - 1) % n),
                (Key::ArrowUp, index.saturating_sub(step)),
                (Key::ArrowDown, (index + step).min(n - 1)),
                (Key::Home, 0),
                (Key::End, n - 1),
            ] {
                if self
                    .ui
                    .input_mut(|i| i.consume_key(egui::Modifiers::NONE, key))
                {
                    target = Some(next);
                    break;
                }
            }
            if let Some(next) = target {
                *current = next;
                self.ui.memory_mut(|m| {
                    m.request_focus(group.with(next));
                });
            }
        }
        for (row, chunk) in labels.chunks(per).enumerate() {
            let y = b.1 + row as i32 * (b.3 + 4);
            self.tile(
                (b.0, y, b.2, b.3),
                t.cards.control_radius(12),
                t.neutral,
                CLEAR,
            );
            let count = chunk.len() as i32;
            for (col, label) in chunk.iter().enumerate() {
                let index = row * per + col;
                let left = b.0 + (b.2 - 2) * col as i32 / count;
                let right = b.0 + (b.2 - 2) * (col as i32 + 1) / count;
                let r = (left + 3, y + 3, (right - left - 4).max(1), b.3 - 6);
                let response = self.hit_with_id(r, label, Sense::click(), group.with(index));
                if response.clicked() {
                    response.request_focus();
                    *current = index;
                }
                // 設定焦點鎖後由分段群組處理方向鍵，避免宿主在下一幀又將焦點移到鄰近控制項。
                if response.has_focus() {
                    self.ui.memory_mut(|m| {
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
                let active = *current == index;
                let radius = t.cards.control_radius(9);
                if active {
                    self.shadow(r, radius, 1, 3, 22);
                    // 玻璃與深色卡片上的底色相近，以品牌輪廓和反白文字標出選中項目。
                    self.tile(r, radius, t.paper, t.border);
                    let length = (r.2 - 8).clamp(1, 26);
                    self.tile(
                        (r.0 + (r.2 - length) / 2, r.1 + r.3 - 4, length, 3),
                        2,
                        t.blue,
                        CLEAR,
                    );
                }
                if response.hovered() || response.is_pointer_button_down_on() {
                    let alpha = if response.is_pointer_button_down_on() {
                        0.16
                    } else {
                        0.07
                    };
                    self.tile(r, radius, t.blue.gamma_multiply(alpha), CLEAR);
                }
                self.fitted(r, label, 13., true, if active { t.marked } else { t.dim });
                self.ui.ctx().accesskit_node_builder(response.id, |node| {
                    node.set_selected(active);
                    node.set_position_in_set(index + 1);
                    node.set_size_of_set(n);
                });
            }
        }
        before != *current
    }
    /// <summary>標籤和整行都是開關的可點選範圍，空白鍵同樣可切換。</summary>
    pub fn switch(&self, b: Box2, label: &str, on: &mut bool) -> bool {
        let t = self.t;
        let x = b.0 + b.2 - 46;
        let y = b.1 + b.3 / 2;
        self.leading((b.0, b.1, b.2 - 55, b.3), label, 13., true, t.text);
        self.tile(
            (x, y - 13, 46, 27),
            14,
            if *on { t.blue } else { t.edge },
            CLEAR,
        );
        self.dot(
            if *on { x + 33 } else { x + 13 },
            y,
            11.,
            if *on { t.on } else { t.paper },
        );
        let response = self.hit(b, label, Sense::click());
        if response.hovered() {
            self.ring(if *on { x + 33 } else { x + 13 }, y, 14., 2., t.blue);
        }
        let changed = response.clicked();
        self.ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(egui::accesskit::Role::Switch);
            node.set_toggled(egui::accesskit::Toggled::from(*on ^ changed));
        });
        if changed {
            *on = !*on;
        }
        changed
    }
    /// <summary>上下界和進位都採整數，使用較寬型別計算全域距離，無效步距和未對齊的範圍不改變資料。</summary>
    pub fn slider(
        &self,
        b: Box2,
        label: &str,
        value: &mut i32,
        range: RangeInclusive<i32>,
        step: i32,
    ) -> bool {
        let (min, max) = range.into_inner();
        let span = i64::from(max) - i64::from(min);
        let step = i64::from(step);
        if step <= 0 || span <= 0 || span % step != 0 || b.2 < 20 {
            return false;
        }
        let before = *value;
        let steps = span / step;
        let track = b.2 - 16;
        let id = self.hit(b, label, Sense::click_and_drag());
        let mut stop = ((i64::from(*value) - i64::from(min)) / step).clamp(0, steps);
        if (id.dragged() || id.clicked())
            && let Some(p) = id.interact_pointer_pos()
        {
            let fraction =
                ((p.x - self.p(b.0 + 8, 0).x) / (track as f32 * self.zoom)).clamp(0., 1.);
            stop = (steps as f64 * f64::from(fraction)).round() as i64;
            id.request_focus();
        }
        if id.has_focus() {
            let delta = self.ui.input(|i| {
                i64::from(i.key_pressed(Key::ArrowRight)) - i64::from(i.key_pressed(Key::ArrowLeft))
            });
            stop = (stop + delta).clamp(0, steps);
        }
        let x = b.0 + 8 + (i64::from(track) * stop / steps) as i32;
        let y = b.1 + b.3 / 2;
        self.tile(
            (b.0 + 1, y - 4, b.2 - 2, 8),
            4,
            self.t.neutral,
            self.t.border,
        );
        self.tile((b.0 + 1, y - 4, x - b.0 - 1, 8), 4, self.t.blue, CLEAR);
        if id.hovered() || id.has_focus() || id.dragged() {
            self.dot(x, y, 14., self.t.blue.gamma_multiply(0.17));
        }
        self.dot(x, y, 8., self.t.blue);
        self.dot(x, y, 4., self.t.on);
        if id.dragged() || id.clicked() || id.has_focus() {
            *value = (i64::from(min) + stop * step) as i32;
        }
        before != *value
    }
    /// <summary>加減按鈕共用外部值，邊界以飽和運算保護。</summary>
    pub fn stepper(
        &self,
        b: Box2,
        label: &str,
        value: &mut i32,
        range: RangeInclusive<i32>,
    ) -> bool {
        let before = *value;
        let t = self.t;
        if range.is_empty() {
            return false;
        }
        let y = b.1 + b.3 / 2;
        for (x, d, name) in [(b.0 + 15, -1, "減少"), (b.0 + b.2 - 15, 1, "增加")] {
            let area = (x - 15, y - 15, 30, 30);
            let enabled = if d < 0 {
                *value > *range.start()
            } else {
                *value < *range.end()
            };
            self.tile(
                area,
                t.cards.control_radius(9),
                if enabled { t.chosen } else { t.faint },
                if enabled { CLEAR } else { t.line },
            );
            self.text(
                (x, y - 1),
                C,
                if d < 0 { "−" } else { "+" },
                17.,
                true,
                if enabled { t.marked } else { t.dim },
            );
            let caption = format!("{name}{label}");
            if enabled {
                if self.click(area, &caption) {
                    *value = value.saturating_add(d).clamp(*range.start(), *range.end());
                }
            } else {
                // 邊界仍可被讀出，但不接收點擊或佔用鍵盤移動順序。
                let id = self.ui.id().with((self.key, area.0, area.1));
                let r = self.ui.interact(self.rect(area), id, Sense::hover());
                r.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, false, &caption)
                });
                self.ui.ctx().accesskit_node_builder(id, |n| {
                    n.set_disabled();
                });
            }
        }
        self.fitted(
            (b.0 + 30, b.1, b.2 - 60, b.3),
            &value.to_string(),
            15.,
            true,
            t.text,
        );
        before != *value
    }
    /// <summary>碼槽數量、允許的字元、貼上及退格由核心決定。只消費目前鍵盤焦點所屬元件的事件。</summary>
    pub fn code<const N: usize>(&self, origin: (i32, i32), otp: &mut OtpEngine<N>) -> bool {
        let t = self.t;
        let enabled = !otp.disabled && self.ui.is_enabled();
        let id = self.ui.id().with((self.key, origin, "code"));
        let width = 48 * otp.slot_count() as i32 - 8;
        let response = self.ui.interact(
            self.rect((origin.0, origin.1, width, 46)),
            id,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        if !enabled {
            response.surrender_focus();
        } else if response.clicked() {
            response.request_focus();
            if let Some(pos) = response.interact_pointer_pos() {
                let x = ((pos.x - response.rect.min.x) / self.zoom) as usize;
                if x % 48 < 40 {
                    otp.focus_slot(x / 48);
                }
            }
        }
        let focused = enabled && response.has_focus();
        let before = *otp;
        if focused {
            bricks_egui::otp_events(self.ui.ctx(), id, otp);
        } else {
            self.ui
                .ctx()
                .data_mut(|d| d.remove::<bool>(id.with("otp-preedit")));
        }
        self.ui.ctx().accesskit_node_builder(id, |n| {
            n.set_role(egui::accesskit::Role::PasswordInput);
            n.set_label("驗證碼");
            n.set_description(format!(
                "共 {} 碼，已輸入 {} 碼，第 {} 格",
                otp.slot_count(),
                otp.filled_count(),
                otp.active_slot() + 1
            ));
            if !enabled {
                n.set_disabled();
            }
        });
        let y = origin.1;
        for i in 0..otp.slot_count() {
            let x = origin.0 + 48 * i as i32;
            let b = (x, y, 40, 46);
            let active = otp.active_slot() == i && enabled;
            if active {
                self.tile(
                    (x - 3, y - 3, 46, 52),
                    17,
                    mix(t.paper, t.blue, 0.15),
                    CLEAR,
                );
            }
            self.tile(b, 14, t.paper, if active { t.blue } else { t.edge });
            if let Some(c) = otp.slot_char(i) {
                self.text((x + 20, y + 23), C, &c.to_string(), 18., true, t.text);
            } else if active && focused {
                self.path(&[(x + 20, y + 15), (x + 20, y + 30)], 1., t.blue);
            }
        }
        otp.is_complete() && (0..otp.slot_count()).any(|i| before.slot_char(i) != otp.slot_char(i))
    }
    /// <summary>一個座位的可用、已選、佔用與停用狀態，佔用與停用格沒有輸入入口。</summary>
    pub fn seat(&self, b: Box2, name: &str, state: SeatState) -> bool {
        let t = self.t;
        let selected = state == SeatState::Selected;
        let occupied = matches!(state, SeatState::Disabled | SeatState::Occupied);
        self.tile(
            b,
            8,
            if occupied {
                t.sold
            } else if selected {
                t.blue
            } else {
                t.paper
            },
            if occupied || selected {
                CLEAR
            } else {
                t.border
            },
        );
        let x = b.0 + b.2 / 2;
        let y = b.1 + b.3 / 2;
        if selected {
            self.path(&[(x - 4, y), (x - 1, y + 3), (x + 4, y - 4)], 1.8, t.on);
        }
        !occupied && self.click(b, name)
    }
    /// <summary>由序列的實際範圍縮放趨勢，單點與常數列置中。回傳選中的資料索引。</summary>
    pub fn trend(&self, b: Box2, values: &[i64]) -> Option<usize> {
        // 簡式介面由目前視窗保留選點。資料長度改變後回到末點，避免指向越界的舊資料。
        let id = self.ui.id().with((self.key, b.0, b.1, "trend-selection"));
        let selected = self
            .ui
            .data(|d| d.get_temp::<(usize, usize)>(id))
            .filter(|(len, _)| *len == values.len())
            .map_or(values.len().saturating_sub(1), |(_, i)| i);
        let index = self.trend_series(b, values, selected, "選擇趨勢資料點")?;
        self.ui
            .data_mut(|d| d.insert_temp(id, (values.len(), index)));
        Some(index)
    }
    /// <summary>共用原始整數和折線卡規格的繪製與鍵盤選點，避免將每組資料複製成另一種數字型別。</summary>
    pub(crate) fn trend_series<T: Copy + Ord + Into<i64>>(
        &self,
        b: Box2,
        values: &[T],
        index: usize,
        label: &str,
    ) -> Option<usize> {
        if b.2 <= 0 || b.3 <= 0 {
            return None;
        }
        let lo: i64 = (*values.iter().min()?).into();
        let hi: i64 = (*values.iter().max()?).into();
        let selected = index.min(values.len() - 1);
        let span = i128::from(hi) - i128::from(lo);
        let t = self.t;
        let pts: Vec<_> = values
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let v: i64 = v.into();
                let x = if values.len() == 1 {
                    b.2 / 2
                } else {
                    (i * b.2 as usize / (values.len() - 1)) as i32
                };
                let y = if span == 0 {
                    b.3 / 2
                } else {
                    ((i128::from(hi) - i128::from(v)) * i128::from(b.3) / span) as i32
                };
                (b.0 + x, b.1 + y)
            })
            .collect();
        let mut mesh = egui::Mesh::default();
        for (i, &(x, y)) in pts.iter().enumerate() {
            mesh.colored_vertex(self.p(x, y), t.blue.gamma_multiply(0.19));
            mesh.colored_vertex(self.p(x, b.1 + b.3 + 18), CLEAR);
            let j = 2 * i as u32;
            if i > 0 {
                mesh.add_triangle(j - 2, j - 1, j);
                mesh.add_triangle(j, j - 1, j + 1);
            }
        }
        if pts.len() > 1 {
            self.ui.painter().add(mesh);
            self.path(&pts, 2.5, t.blue);
        }
        for &(x, y) in &pts {
            if pts.len() <= 48 {
                self.dot(x, y, 4., t.paper);
                self.dot(x, y, 3., t.blue);
            }
        }
        // 先畫完所有節點，再畫選取圈，避免密集序列遮住目前選取位置。
        let (x, y) = pts[selected];
        self.dot(x, y, 7.5, t.marked);
        self.dot(x, y, 4., t.paper);
        let r = self.hit(
            (b.0 - 10, b.1 - 10, b.2 + 20, b.3 + 20),
            label,
            Sense::click(),
        );
        if r.clicked() {
            r.request_focus();
            let Some(point) = r.interact_pointer_pos() else {
                return Some(selected);
            };
            // 直接依連續座標映射原始索引。資料量超過水平像素數時，兩個端點仍可精確選取。
            let fraction =
                ((point.x - self.p(b.0, b.1).x) / (b.2 as f32 * self.zoom)).clamp(0., 1.);
            return Some((f64::from(fraction) * (values.len() - 1) as f64).round() as usize);
        }
        if r.has_focus()
            && self.ui.is_enabled()
            && self.ui.input(|i| i.focused)
            && self
                .ui
                .ctx()
                .memory(|m| m.allows_interaction(self.ui.layer_id()))
        {
            for (key, to) in [
                (Key::ArrowLeft, selected.saturating_sub(1)),
                (Key::ArrowRight, (selected + 1).min(values.len() - 1)),
                (Key::Home, 0),
                (Key::End, values.len() - 1),
            ] {
                if self
                    .ui
                    .input_mut(|i| i.consume_key(egui::Modifiers::NONE, key))
                {
                    self.ui
                        .memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                    return Some(to);
                }
            }
        }
        None
    }
    /// <summary>月份天數由日曆引擎計算。跨六週時縮短列距，保留全部日期。</summary>
    pub fn calendar(&self, calendar: &mut CalendarEngine) -> DateEvent {
        self.calendar_in(246, calendar)
    }
    /// <summary>依欄寬均分七日，保留節點的基準高度。</summary>
    pub fn calendar_in(&self, width: i32, calendar: &mut CalendarEngine) -> DateEvent {
        let s = self;
        let width = width.max(246);
        let grid = calendar.build_month_grid();
        let layout =
            bricks_components::CalendarLayout::new(width, grid[35].in_current_month, calendar.rtl);
        let mut event = DateEvent::Unchanged;
        let t = s.t;
        s.card((0, 0, width, 288));
        s.text(
            (19, 33),
            L,
            &format!("{} 年 {} 月", calendar.view_year, calendar.view_month),
            14.6,
            true,
            t.text,
        );
        for (x, d, name) in [(width - 65, -1, "上個月"), (width - 33, 1, "下個月")] {
            s.tile((x - 14, 19, 28, 28), 8, t.neutral, CLEAR);
            s.path(&[(x - 2 * d, 30), (x + d, 33), (x - 2 * d, 36)], 2., t.text);
            if s.click((x - 14, 19, 28, 28), name) {
                if d < 0 {
                    calendar.prev_month();
                } else {
                    calendar.next_month();
                }
                event = DateEvent::MonthChanged;
            }
        }
        for i in 0..7 {
            let name = ["日", "一", "二", "三", "四", "五", "六"]
                [(i + calendar.first_day_of_week as usize) % 7];
            s.text((layout.center(i), 72), C, name, 12., true, t.dim);
        }
        // 在換月的那一幀也保持標題、星期與點擊命中的日期相符。
        for (i, day) in grid.iter().enumerate().filter(|(_, d)| d.in_current_month) {
            let (x, y, w, h) = layout.day(i);
            let on = day.range_start || day.range_end;
            let b = (x - w / 2, y - h / 2, w, h);
            if on || day.in_range {
                s.tile(
                    b,
                    if on { 10 } else { 6 },
                    if on { t.blue } else { t.chosen },
                    CLEAR,
                );
            }
            s.text(
                (x, y),
                C,
                &day.date.day.to_string(),
                13.5,
                true,
                if day.disabled {
                    t.edge
                } else if on {
                    t.on
                } else if day.in_range {
                    t.marked
                } else {
                    t.text
                },
            );
            if !day.disabled && s.click(b, &format!("{} 月 {} 日", day.date.month, day.date.day))
            {
                event = if calendar.select(day.date).is_ok() {
                    DateEvent::Selected
                } else {
                    DateEvent::Rejected
                };
            }
        }
        event
    }
}
