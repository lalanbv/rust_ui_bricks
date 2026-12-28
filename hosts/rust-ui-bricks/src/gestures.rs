//! 可由鍵盤和指標操作的分欄、穿梭、滑動控制項及資料頁尾。
use crate::{
    OptionTile, View,
    behavior::{
        InfiniteScrollEngine, InfiniteScrollPhase, PullRefreshEngine, PullRefreshPhase,
        SplitConstraints, SwipeCellEngine, SwipeSide, TransferEngine, TransferPane,
        solve_split_pane,
    },
    skin::*,
    tokens::{CollectionRevision, RequestId},
};
use egui::{Key, Modifiers, Rect, Sense, Stroke, pos2, vec2};
use std::hash::Hash;

/// <summary>只在目前控制項擁有焦點時攔截左右鍵，避免宿主把焦點再移一次。</summary>
fn direction(r: &egui::Response) -> i32 {
    if !r.has_focus() || !r.enabled() {
        return 0;
    }
    let step = r.ctx.input_mut(|i| {
        i32::from(i.consume_key(Modifiers::NONE, Key::ArrowRight))
            - i32::from(i.consume_key(Modifiers::NONE, Key::ArrowLeft))
    });
    if step != 0 {
        r.ctx
            .memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    }
    step
}
impl View<'_> {
    /// <summary>首欄寬度以邏輯點保存。空間不足時改為垂直排列，恢復寬窗後沿用上次拖曳值。</summary>
    pub fn split_pane(
        &mut self,
        key: impl Hash,
        first: &mut i32,
        minimum: u16,
        mut draw: impl FnMut(usize, &mut View<'_>),
    ) -> bool {
        let id = self.ui.make_persistent_id(("split", key));
        let env = self.control_appearance();
        let sign = if env.rtl { -1 } else { 1 };
        let min = i32::from(minimum.max(80));
        let gap = self.ui.spacing().item_spacing.x.ceil().max(12.);
        let available = (self.ui.available_width().floor() - gap) as i32;
        let constraints = SplitConstraints {
            total: available,
            min_first: min,
            min_second: min,
            max_first: available,
            max_second: available,
        };
        let (a, b) = solve_split_pane(constraints, *first);
        // 每幀取走暫存，只在仍持有主指標時續存。改為直排或中斷時自然結案。
        let capture = id.with("split-drag");
        let mut active = self
            .ui
            .data_mut(|d| d.remove_temp::<(f32, i32, i32, i32, i32, bool)>(capture));
        let mut bounds = [Rect::NOTHING; 2];
        self.ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let mut view = View {
                ui,
                t: self.t,
                theme: self.theme,
            };
            view.weighted_grid(id, &[a as u16, b as u16], minimum, |i, pane| {
                bounds[i] = pane.ui.available_rect_before_wrap();
                pane.ui.set_min_height(28.);
                draw(i, pane);
                bounds[i].max.y = pane.ui.min_rect().bottom();
            });
        });
        if env.rtl {
            bounds.swap(0, 1);
        }
        if bounds[1].left() <= bounds[0].left() {
            return false;
        }
        let top = bounds[0].top();
        let handle = Rect::from_min_max(
            pos2(bounds[0].right(), top),
            pos2(
                bounds[1].left(),
                bounds[0].bottom().max(bounds[1].bottom()).max(top + 1.),
            ),
        );
        let handle = handle.intersect(self.ui.clip_rect());
        if handle.width() < 6. || handle.height() < 8. {
            return false;
        }
        let r = self
            .ui
            .interact(handle, id.with("grip"), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        let center = handle.center();
        let h = (handle.height() * 0.5).min(48.);
        let strong = if env.contrast {
            self.t.text
        } else {
            self.t.blue
        };
        let dragging = r.dragged_by(egui::PointerButton::Primary);
        let thickness: f32 = if dragging {
            6.
        } else if r.hovered() {
            5.
        } else {
            4.
        };
        self.ui.painter().rect_filled(
            Rect::from_center_size(center, vec2(thickness.min(handle.width() - 2.), h)),
            2,
            if !r.enabled() {
                self.t.dim
            } else if r.has_focus() || r.hovered() || dragging {
                strong
            } else if env.contrast {
                self.t.edge
            } else {
                self.t.border
            },
        );
        if r.has_focus() {
            // 僅把焦點線收進欄距，保留完整抓取寬度並讓左右文字各有空隙。
            let inset = ((handle.width() - 10.) * 0.5).clamp(1., 3.);
            self.ui.painter().rect_stroke(
                handle.shrink2(vec2(inset, 2.)),
                4,
                Stroke::new(if env.contrast { 2_f32 } else { 1.5_f32 }, strong),
                egui::StrokeKind::Inside,
            );
        }
        if !r.enabled() {
            self.ui.painter().line_segment(
                [center + vec2(-3., 3.), center + vec2(3., -3.)],
                Stroke::new(2_f32, self.t.text),
            );
        }
        r.widget_info(|| egui::WidgetInfo::slider(r.enabled(), f64::from(a), "調整分欄"));
        if !r.enabled()
            || !self.ui.input(|i| i.focused)
            || crate::order::drag_interrupted(self.ui, true)
        {
            return false;
        }
        let primary = egui::PointerButton::Primary;
        if r.clicked_by(primary) {
            r.request_focus();
        }
        let step = direction(&r) * sign;
        if r.drag_started_by(primary)
            && let Some(start) = self.ui.input(|i| i.pointer.press_origin())
        {
            active = Some((start.x, a, *first, available, min, env.rtl));
            r.request_focus();
        }
        let desired = if let Some((start, initial, before, space, floor, rtl)) = active
            && rtl == env.rtl
            && before == *first
            && available == space
            && min == floor
            && (r.dragged_by(primary) || r.drag_stopped_by(primary))
            && let Some(pos) = r.interact_pointer_pos()
        {
            let desired = initial.saturating_add(((pos.x - start) * sign as f32).round() as i32);
            if !r.drag_stopped_by(primary) {
                let (next, _) = solve_split_pane(constraints, desired);
                let x = center.x + ((next - a) * sign) as f32;
                self.ui
                    .painter()
                    .vline(x, handle.y_range(), Stroke::new(2_f32, strong));
                self.ui.data_mut(|d| {
                    d.insert_temp(capture, (start, initial, before, space, floor, rtl))
                });
                return false;
            }
            desired
        } else if step != 0 {
            a + step * 8
        } else {
            return false;
        };
        let next = solve_split_pane(constraints, desired).0;
        if next == *first {
            return false;
        }
        *first = next;
        self.ui.ctx().request_repaint();
        true
    }

    /// <summary>雙欄批次移動。兩欄繪製完成後才移動資料，避免同一項在單幀內被操作兩次。</summary>
    pub fn transfer<'a, const N: usize>(
        &mut self,
        key: impl Hash,
        engine: &mut TransferEngine<N>,
        titles: [&str; 2],
        name: impl Fn(u64) -> &'a str,
    ) -> usize {
        let mut action = None;
        self.weighted_grid(key, &[1, 1], 180, |side, col| {
            let pane = [TransferPane::Source, TransferPane::Target][side];
            let mut ids = vec![0; engine.count_in(pane)];
            engine.collect_pane_ids(pane, &mut ids);
            col.title(&format!("{} · {}", titles[side], ids.len()));
            let options: Vec<_> = ids
                .iter()
                .filter_map(|&id| {
                    let (_, checked, off) = engine.item_state(id)?;
                    Some(OptionTile::new(id, name(id), checked).disabled(off))
                })
                .collect();
            if options.is_empty() {
                col.note("尚無項目");
            } else {
                col.scroll_area("items", 200., |list| {
                    if let Some(i) = list.option_grid("check", &options, 1) {
                        let _ = engine.toggle_check(ids[i]);
                    }
                });
            }
            let mut count = 0;
            let mut enabled = 0;
            for id in ids {
                if let Some((_, checked, false)) = engine.item_state(id) {
                    enabled += 1;
                    count += usize::from(checked);
                }
            }
            col.toolbar(|bar| {
                let label = if count == enabled && enabled > 0 {
                    "取消全選"
                } else {
                    "全選"
                };
                let all = bar.toolbar_button(label, 80., false, enabled > 0);
                bar.ui.ctx().accesskit_node_builder(all.id, |n| {
                    n.set_label(format!("{} · {}", titles[side], label))
                });
                if all.clicked() {
                    engine.select_all_in(pane, count != enabled);
                }
                if bar
                    .toolbar_button(
                        if side == 0 { "加入" } else { "移回" },
                        76.,
                        true,
                        count > 0,
                    )
                    .clicked()
                {
                    action = Some(pane);
                }
            });
        });
        match action {
            Some(TransferPane::Source) => {
                engine.move_checked(TransferPane::Source, TransferPane::Target)
            }
            Some(TransferPane::Target) => {
                engine.move_checked(TransferPane::Target, TransferPane::Source)
            }
            None => 0,
        }
    }

    /// <summary>可下拉也可點擊的重新整理列。回傳真值時才以本次識別發出請求。</summary>
    pub fn pull_refresh(
        &mut self,
        key: impl Hash,
        model: &mut PullRefreshEngine,
        at_top: bool,
        next: RequestId,
    ) -> bool {
        let id = self.ui.make_persistent_id(("pull", key));
        let (_, rect) = self.ui.allocate_space(vec2(self.ui.available_width(), 44.));
        let r = self.ui.interact(rect, id, Sense::click_and_drag());
        if r.dragged() {
            let distance = r.ctx.input(|i| {
                i.pointer
                    .press_origin()
                    .zip(i.pointer.interact_pos())
                    .map_or(0., |(a, b)| b.y - a.y)
            });
            model.on_pull(distance as i32, at_top);
        }
        let (name, active) = match model.phase {
            PullRefreshPhase::Idle => ("下拉或點擊更新", false),
            PullRefreshPhase::Pulling => ("繼續下拉", true),
            PullRefreshPhase::CanRelease => ("放開更新", true),
            PullRefreshPhase::Refreshing(_) => ("正在更新", true),
            PullRefreshPhase::Complete => ("已更新 · 再次更新", false),
        };
        let t = self.t;
        let p = self.ui.painter();
        p.rect_filled(
            rect,
            t.cards.control_radius(12),
            if active { t.chosen } else { t.faint },
        );
        p.text(rect.center(), C, name, sized(self.ui, 13., true), t.marked);
        let progress =
            (model.effective_pull_px as f32 / model.threshold_px.max(1) as f32).clamp(0., 1.);
        if progress > 0. {
            p.line_segment(
                [
                    rect.left_bottom() + vec2(12., -4.),
                    rect.left_bottom() + vec2(12. + progress * (rect.width() - 24.).max(0.), -4.),
                ],
                Stroke::new(2_f32, t.blue),
            );
        }
        let available =
            at_top && !matches!(model.phase, PullRefreshPhase::Refreshing(_)) && r.enabled();
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, available, name));
        if r.clicked() && available {
            model.on_pull(i32::MAX, true);
        }
        if r.drag_stopped() && !available {
            model.reset_idle();
        }
        available && (r.drag_stopped() || r.clicked()) && model.on_release(next) == Ok(true)
    }

    /// <summary>放在捲動區的最後一項。只有可見、空閒且還有資料時才發出一次請求；失敗需要使用者主動重試。</summary>
    pub fn infinite_scroll(
        &mut self,
        model: &mut InfiniteScrollEngine,
        next: RequestId,
        revision: CollectionRevision,
    ) -> bool {
        if let InfiniteScrollPhase::Loading { base_revision, .. } = model.phase
            && base_revision != revision
        {
            model.invalidate_revision();
        }
        match model.phase {
            InfiniteScrollPhase::Idle => {
                let rect = Rect::from_min_size(
                    self.ui.next_widget_position(),
                    vec2(self.ui.available_width(), 24.),
                );
                self.note("載入更多");
                self.ui.is_enabled()
                    && self.ui.is_rect_visible(rect)
                    && model.on_reach_threshold(next, revision)
            }
            InfiniteScrollPhase::Failed { .. } => {
                self.button("重新載入") && model.retry(next, revision)
            }
            InfiniteScrollPhase::Loading { .. } => {
                self.note("正在載入");
                false
            }
            InfiniteScrollPhase::Exhausted => {
                self.note("已顯示全部");
                false
            }
        }
    }

    /// <summary>同組列共用滑動引擎。左右拖曳、方向鍵或點擊都能展開，只有點選動作才回傳側別。</summary>
    pub fn swipe_cell<const N: usize>(
        &mut self,
        model: &mut SwipeCellEngine<N>,
        id: u64,
        label: &str,
        actions: [&str; 2],
    ) -> Option<SwipeSide> {
        let state = model.state_of(id)?;
        let key = self.ui.make_persistent_id(("swipe", id));
        let t = self.t;
        let (_, rect) = self.ui.allocate_space(vec2(self.ui.available_width(), 46.));
        let w = (model.action_width_px as f32).min(rect.width() * 0.48);
        let sign = if model.rtl { -1. } else { 1. };
        let offset = (state.offset_px as f32 * sign).clamp(-w, w);
        let mut hit = rect;
        if offset > 0. {
            hit.min.x += offset;
        } else {
            hit.max.x += offset;
        }
        let r = self.ui.interact(hit, key, Sense::click_and_drag());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, r.enabled(), label));
        let drag = key.with("distance");
        if r.dragged() {
            let dx = r.ctx.input(|i| {
                i.pointer
                    .press_origin()
                    .zip(i.pointer.interact_pos())
                    .map_or(0., |(a, b)| b.x - a.x)
            });
            self.ui.data_mut(|d| d.insert_temp(drag, dx));
        }
        let step = direction(&r);
        let shift = if r.drag_stopped() {
            self.ui
                .data_mut(|d| d.remove_temp::<f32>(drag))
                .unwrap_or_default() as i32
        } else if step != 0 {
            step * model.snap_threshold_px.max(1)
        } else if r.clicked() {
            r.request_focus();
            if offset == 0. {
                -model.snap_threshold_px.max(1)
            } else {
                0
            }
        } else {
            0
        };
        if r.drag_stopped() || step != 0 || r.clicked() {
            let _ = model.finish_swipe(id, shift);
            r.ctx.request_repaint();
        }
        let visible = if r.dragged() {
            self.ui
                .data(|m| m.get_temp::<f32>(drag))
                .unwrap_or(0.)
                .clamp(-w, w)
        } else {
            offset
        };
        let p = self
            .ui
            .painter()
            .with_clip_rect(rect.intersect(self.ui.clip_rect()));
        let mut selected = None;
        if visible != 0. {
            let side = if visible * sign > 0. { 0 } else { 1 };
            let area = Rect::from_min_size(
                pos2(
                    if visible > 0. {
                        rect.left()
                    } else {
                        rect.right() - w
                    },
                    rect.top(),
                ),
                vec2(w, rect.height()),
            );
            let action = actions[side];
            p.rect_filled(
                area,
                t.cards.control_radius(10),
                if side == 0 {
                    t.chosen
                } else {
                    mix(t.paper, t.danger, 0.1)
                },
            );
            p.text(
                area.center(),
                C,
                action,
                sized(self.ui, 13., true),
                if side == 0 { t.marked } else { t.danger },
            );
            if !r.dragged() && state.side != SwipeSide::Closed {
                let button = self.ui.interact(area, key.with(side), Sense::click());
                button.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, button.enabled(), action)
                });
                if button.clicked() {
                    selected = Some(state.side);
                    let _ = model.finish_swipe(id, 0);
                }
            }
        }
        let surface = rect.translate(vec2(visible, 0.));
        p.rect(
            surface,
            t.cards.control_radius(10),
            if r.hovered() { t.chosen } else { t.faint },
            Stroke::new(1_f32, if r.has_focus() { t.blue } else { t.line }),
            egui::StrokeKind::Inside,
        );
        let mut job = egui::text::LayoutJob::simple_singleline(
            label.to_owned(),
            sized(self.ui, 14., true),
            t.text,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(
            (rect.width() - visible.abs() - 48.).max(1.),
        );
        let text = p.layout_job(job);
        p.galley(
            pos2(
                surface.left().max(rect.left()) + 14.,
                rect.center().y - text.size().y * 0.5,
            ),
            text,
            t.text,
        );
        p.text(
            pos2(surface.right().min(rect.right()) - 18., rect.center().y),
            C,
            "···",
            sized(self.ui, 15., true),
            t.dim,
        );
        selected
    }
}
