//! 跨欄放置。先量測全部欄位再決定目標，任一回合每張卡片的內容只繪製一次。
use super::{Board, Lift};
use crate::{
    View,
    skin::{self, Palette},
};
use egui::{
    Id, Key, Modifiers, Rect, Sense, Stroke, StrokeKind, UiBuilder, WidgetInfo, WidgetType, pos2,
    vec2,
};
use std::hash::Hash;

#[derive(Default)]
struct Header {
    pin: bool,
    pickup: bool,
    dragged: bool,
    released: bool,
}

/// <summary>只有把手接受拖動，卡內滑桿、文字選取和按鈕保留自己的指標捕捉。</summary>
fn header(ui: &mut View<'_>, id: Id, title: &str, pinned: bool, active: bool) -> Header {
    let t = ui.t;
    let (rect, _) = ui
        .ui
        .allocate_exact_size(vec2(ui.ui.available_width(), 30.), Sense::hover());
    let pin_rect = Rect::from_min_max(
        pos2((rect.right() - 56.).max(rect.left()), rect.top()),
        rect.max,
    );
    let pin = ui.ui.interact(pin_rect, id.with("pin"), Sense::click());
    let action = if pinned { "解除置頂" } else { "置頂" };
    pin.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::Button,
            ui.ui.is_enabled(),
            format!("{action} {title}"),
        )
    });
    let painter = ui.ui.painter();
    let marked = pinned || pin.hovered() || pin.has_focus();
    painter.rect_filled(pin_rect, 10., if marked { t.chosen } else { t.faint });
    if pin.has_focus() {
        painter.rect_stroke(
            pin_rect,
            10.,
            Stroke::new(1_f32, t.blue),
            StrokeKind::Inside,
        );
    }
    painter.text(
        pin_rect.center(),
        skin::C,
        action,
        skin::sized(ui.ui, 12., true),
        if marked { t.marked } else { t.dim },
    );
    let mut event = Header {
        pin: pin.clicked(),
        ..Default::default()
    };
    let grip = Rect::from_min_max(
        rect.min,
        pos2((pin_rect.left() - 6.).max(rect.left()), rect.bottom()),
    );
    let mut left = grip.left();
    if !pinned {
        let response = ui
            .ui
            .interact(grip, id.with("lift"), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::Grab);
        response.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Button,
                ui.ui.is_enabled(),
                format!("移動 {title}，空白鍵取放，方向鍵定位"),
            )
        });
        if response.clicked() || response.drag_started_by(egui::PointerButton::Primary) {
            response.request_focus();
        }
        if response.has_focus() {
            ui.ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    response.id,
                    egui::EventFilter {
                        horizontal_arrows: active,
                        escape: active,
                        vertical_arrows: active,
                        ..Default::default()
                    },
                )
            });
            painter.rect_stroke(grip, 8., Stroke::new(1_f32, t.blue), StrokeKind::Inside);
        }
        let ink = if active || response.hovered() {
            t.blue
        } else {
            t.edge
        };
        for x in [7., 12.] {
            for y in [-5., 0., 5.] {
                painter.circle_filled(pos2(left + x, grip.center().y + y), 1.45, ink);
            }
        }
        left += 21.;
        event.pickup = response.clicked();
        event.dragged = response.drag_started_by(egui::PointerButton::Primary);
        event.released = response.drag_stopped_by(egui::PointerButton::Primary);
    }
    painter
        .with_clip_rect(grip.intersect(ui.ui.clip_rect()))
        .text(
            pos2(left, grip.center().y),
            skin::L,
            title,
            skin::sized(ui.ui, 15., true),
            if active { t.blue } else { t.text },
        );
    event
}

/// <summary>用欄的有效範圍判定邊界。跳過來源和置頂項目後，同欄和跨欄使用同一套插入索引。</summary>
fn slots<K: Copy + Eq, const N: usize>(
    rows: &[(K, usize, bool); N],
    rects: &[Rect; N],
    key: K,
    col: usize,
) -> impl Iterator<Item = Rect> {
    rows.iter()
        .zip(rects)
        .filter_map(move |(&(k, c, pin), &r)| (c == col && !pin && k != key).then_some(r))
}

/// <summary>先消耗移動鍵，避免鍵盤巡覽把焦點交給相鄰的輸入框。</summary>
fn keyboard<K: Copy + Eq, const N: usize>(
    ui: &View<'_>,
    lift: &mut Lift<K>,
    rows: &[(K, usize, bool); N],
    columns: usize,
) -> bool {
    let Some((mut col, mut pos)) = lift.target else {
        return false;
    };
    let mut moved = false;
    for key in [
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
    ] {
        if !ui.ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
            continue;
        }
        ui.ui
            .memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        match key {
            Key::ArrowUp => pos = pos.saturating_sub(1),
            Key::ArrowDown => pos += 1,
            Key::ArrowLeft => col = col.saturating_sub(1),
            Key::ArrowRight => col = (col + 1).min(columns - 1),
            _ => {}
        }
        let n = rows
            .iter()
            .filter(|&&(k, c, p)| c == col && !p && k != lift.key)
            .count();
        pos = pos.min(n);
        moved = true;
    }
    lift.target = Some((col, pos));
    moved
}

/// <summary>一條插入線對應一個有效位置，空欄也能放入。鍵盤跨欄時把目標捲至可見範圍。</summary>
fn marker(ui: &View<'_>, lane: Rect, y: f32, t: Palette, scroll: bool) {
    let line = Rect::from_min_max(
        pos2(lane.left() + 4., y - 1.5),
        pos2(lane.right() - 4., y + 1.5),
    );
    ui.ui.painter().rect_filled(line, 1.5, t.blue);
    ui.ui
        .painter()
        .circle_filled(line.left_center(), 4., t.blue);
    if scroll {
        ui.ui.scroll_to_rect(line.expand(12.), None);
    }
}

impl View<'_> {
    /// <summary>繪製可編排工作台。拖動標題或用空白鍵取放、方向鍵定位、退出鍵取消。只有順序或置頂實際改變才回傳 true。</summary>
    pub fn board<K: Copy + Eq + Hash, const Z: usize, const N: usize>(
        &mut self,
        id: impl Hash,
        board: &mut Board<K, Z, N>,
        mut draw: impl FnMut(K, &mut View<'_>),
    ) -> bool {
        let root = self.ui.id().with(id);
        let rows = board.layout();
        let interrupted =
            crate::order::drag_interrupted(self.ui, board.lift.is_none_or(|l| l.pointer));
        if interrupted && board.lift.is_some() {
            self.ui
                .input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        }
        let enabled = self.ui.is_enabled()
            && !interrupted
            && self.ui.input(|i| i.focused)
            && self.ui.memory(|m| m.allows_interaction(self.ui.layer_id()));
        let mut scroll = false;
        if let Some(lift) = board.lift.as_mut() {
            let focus = root.with(lift.key).with("lift");
            if !enabled || !self.ui.memory(|m| m.has_focus(focus)) {
                board.cancel();
            } else if !lift.pointer {
                scroll = keyboard(self, lift, &rows, Z);
            }
        }

        let mut lanes = [Rect::NOTHING; Z];
        let mut rects = [Rect::NOTHING; N];
        let mut pin = None;
        let mut released = false;
        let mut start = None;
        self.weighted_grid(root, &[1; Z], board.min_width, |column, outer| {
            let palette = board.palettes[column].unwrap_or(outer.t);
            let count = rows.iter().filter(|r| r.1 == column).count();
            let start_pos = outer.ui.next_widget_position();
            let width = outer.ui.available_width();
            let dim = outer.t.dim;
            outer.styled(palette, |lane| {
                lane.ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.;
                    let (dot, _) = ui.allocate_exact_size(vec2(9., 9.), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 4.5, palette.blue);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!("{}   ·   {count}", board.labels[column]))
                                .font(skin::sized(ui, 14., true))
                                .color(dim),
                        )
                        .truncate(),
                    );
                });
                let mut position = 0;
                for (i, &(key, col, pinned)) in rows.iter().enumerate() {
                    if col != column {
                        continue;
                    }
                    let Some(index) = board.index(key) else {
                        continue;
                    };
                    let card_id = root.with(key);
                    let active = board.moving() == Some(key);
                    // 在欄容器之外指定穩定識別，搬移後內部的文字游標、展開狀態和焦點仍跟隨原卡。
                    let card = lane.ui.scope_builder(UiBuilder::new().id(card_id), |ui| {
                        let mut panel = View {
                            ui,
                            t: palette,
                            theme: lane.theme,
                        };
                        panel.compact_card("tile", |tile| {
                            tile.ui.spacing_mut().item_spacing.y = 10.;
                            let action =
                                header(tile, card_id, &board.titles[index], pinned, active);
                            draw(key, tile);
                            action
                        })
                    });
                    rects[i] = card.response.rect;
                    if active {
                        lane.ui.painter().rect_stroke(
                            rects[i],
                            palette.cards.corner_radius(),
                            Stroke::new(2_f32, palette.blue),
                            StrokeKind::Inside,
                        );
                    }
                    let event = card.inner;
                    if event.pin {
                        pin = Some((key, !pinned));
                    }
                    if event.pickup && active && board.lift.is_some_and(|l| !l.pointer)
                        || event.released && active && board.lift.is_some_and(|l| l.pointer)
                    {
                        released = true;
                    } else if (event.pickup || event.dragged)
                        && !board.lift.is_some_and(|l| l.pointer)
                    {
                        start = Some(Lift {
                            key,
                            pointer: event.dragged,
                            target: Some((col, position)),
                        });
                    }
                    if !pinned {
                        position += 1;
                    }
                }
                if count == 0 {
                    let (drop, _) = lane
                        .ui
                        .allocate_exact_size(vec2(lane.ui.available_width(), 82.), Sense::hover());
                    lane.ui.painter().rect_filled(drop, 12., palette.faint);
                    lane.ui.painter().rect_stroke(
                        drop,
                        12.,
                        Stroke::new(1_f32, palette.line),
                        StrokeKind::Inside,
                    );
                    lane.ui.painter().text(
                        drop.center(),
                        skin::C,
                        "將卡片移到這裡",
                        skin::sized(lane.ui, 13., false),
                        palette.dim,
                    );
                }
                lanes[column] = Rect::from_min_max(
                    start_pos,
                    pos2(start_pos.x + width, lane.ui.next_widget_position().y),
                );
            });
        });
        if !enabled {
            return false;
        }
        if let Some((key, value)) = pin {
            self.ui.ctx().request_repaint();
            return board.pin(key, value).unwrap_or(false);
        }
        if let Some(start) = start {
            board.lift = Some(start);
            self.ui.ctx().request_repaint();
        }
        let Some(lift) = board.lift.as_mut() else {
            return false;
        };
        if lift.pointer {
            self.ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let pointer = self.ui.input(|i| i.pointer.interact_pos());
            // 窄窗會把欄位折到下一列。指標貼近可視邊緣時帶動外層捲動，越界放開仍取消。
            let clip = self.ui.clip_rect().intersect(self.ui.ctx().content_rect());
            if !released && let Some(p) = pointer.filter(|p| clip.contains(*p)) {
                let velocity = -crate::behavior::scroll_velocity(p.y - clip.top(), clip.height());
                if velocity != 0. {
                    let step = self.ui.input(|i| i.stable_dt.min(0.05)) * velocity;
                    self.ui.scroll_with_delta(vec2(0., step));
                    self.ui.ctx().request_repaint();
                }
            }
            lift.target = pointer.filter(|p| clip.contains(*p)).and_then(|p| {
                let column = lanes.iter().position(|r| r.contains(p))?;
                let index = slots(&rows, &rects, lift.key, column)
                    .take_while(|r| r.center().y < p.y)
                    .count();
                Some((column, index))
            });
            if !released && !self.ui.input(|i| i.pointer.primary_down()) {
                board.cancel();
                return false;
            }
        }

        let target = lift.target;
        let key = lift.key;
        if released {
            board.cancel();
            self.ui.ctx().request_repaint();
            return target.is_some_and(|(col, pos)| board.move_to(key, col, pos).unwrap_or(false));
        }
        if let Some((col, pos)) = target {
            let lane = lanes[col];
            let next = slots(&rows, &rects, key, col).nth(pos);
            let gap = self.ui.spacing().item_spacing.y / 2.;
            let y = next.map_or(lane.bottom() - gap, |r| r.top() - gap);
            marker(self, lane, y, board.palettes[col].unwrap_or(self.t), scroll);
        }
        false
    }
}
