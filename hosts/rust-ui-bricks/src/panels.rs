//! 相同色盤、焦點回復和視口限制的彈層。每個觸發器以所在容器與資料鍵隔離。
mod access;
use crate::{
    View,
    behavior::{MenuEngine, MenuItemSpec},
    components::{AlertDialogSpec, HoverCardSpec},
    skin::*,
};
use egui::{Align2, Frame, Key, Modifiers, Response, Stroke, vec2};
use std::{collections::HashMap, hash::Hash, time::Duration};

/// <summary>在自訂 egui 模態內容開頭呼叫，讓輔助技術只能操作頂層。內建對話框與命令面板自動套用。</summary>
pub fn modal_access(ui: &egui::Ui, title: &str) {
    access::enter(ui, title, false);
}

/// <summary>命令的標記獨立於焦點和可執行性。停用項也可以是已選的危險操作。</summary>
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuDecoration {
    pub selected: bool,
    pub danger: bool,
}

impl Palette {
    /// <summary>內建彈層與自訂模態視窗共用發布時的動效偏好。減少動效時遮罩和內文立即顯示。</summary>
    pub fn modal_area(self, id: egui::Id) -> egui::Area {
        self.modal_area_in(id, false)
    }
    /// <summary>新圖層不會複製來源樣式，額外傳入父區域的動效限制。</summary>
    pub(crate) fn modal_area_in(self, id: egui::Id, inherited: bool) -> egui::Area {
        egui::Modal::default_area(id).fade_in(!inherited && !self.reduced_motion())
    }
}

/// <summary>同一視窗每輪只讀一次輸入法狀態。保留候選文字給原編輯器，組字期間的退出與確認不能冒泡到彈層。</summary>
pub(crate) fn guard_ime(ctx: &egui::Context) -> bool {
    let key = egui::Id::new("rust-ui-bricks/overlay-composition").with(ctx.viewport_id());
    let frame = ctx.cumulative_frame_nr();
    let previous = ctx.data(|m| m.get_temp::<(u64, bool, bool)>(key));
    if let Some((n, _, guard)) = previous
        && n == frame
    {
        return guard;
    }
    let mut active =
        previous.is_some_and(|(n, active, _)| active && n.checked_add(1) == Some(frame));
    let mut guard = active;
    ctx.input_mut(|input| {
        for e in &input.events {
            if let egui::Event::Ime(ime) = e {
                guard = true;
                match ime {
                    egui::ImeEvent::Preedit(text) => active = !text.is_empty(),
                    egui::ImeEvent::Commit(_) | egui::ImeEvent::Disabled => active = false,
                    egui::ImeEvent::Enabled => {}
                }
            }
        }
        active &= input.focused;
        if guard {
            input.events.retain(|e| {
                !matches!(
                    e,
                    egui::Event::Key {
                        key: Key::Escape | Key::Enter,
                        pressed: true,
                        ..
                    }
                )
            });
        }
    });
    ctx.data_mut(|m| m.insert_temp(key, (frame, active, guard)));
    guard
}

#[derive(Clone, Copy, PartialEq, Hash)]
enum Kind {
    Dialog,
    Alert,
    Drawer,
    Sheet,
}

/// <summary>只記錄仍在互動的彈層。復焦是一次性的，不能被另一個同名來源接收。</summary>
#[derive(Clone, Copy)]
enum LayerState {
    Open,
    Restore,
    Menu(u64),
    Hover(Preview),
}

/// <summary>每個視口只保留連續繪製的來源。表格容量由同時使用的彈層決定，捲過的所有列不會逐一留下關閉記錄。</summary>
#[derive(Default, Clone)]
struct ActiveLayers {
    frame: u64,
    entries: HashMap<egui::Id, (u64, LayerState)>,
}

struct LayerSlot {
    viewport: egui::Id,
    source: egui::Id,
    frame: u64,
}

impl LayerSlot {
    /// <summary>先取出舊狀態，再由本輪仍開啟的來源寫回。重排同一幀保留狀態，缺一次完整繪製即失效。</summary>
    fn take(ctx: &egui::Context, source: egui::Id) -> (Self, Option<LayerState>) {
        let viewport = egui::Id::new("rust-ui-bricks/active-layers").with(ctx.viewport_id());
        let frame = ctx.cumulative_frame_nr();
        let state = ctx.data_mut(|data| {
            let layers = data.get_temp_mut_or_default::<ActiveLayers>(viewport);
            if layers.frame != frame {
                // 每幀只清一次。經過空白頁後，即使第一個回來的是舊來源也必須先清理。
                layers
                    .entries
                    .retain(|_, (last, _)| last.checked_add(1) == Some(frame));
                layers.frame = frame;
            }
            layers.entries.remove(&source).map(|(_, state)| state)
        });
        (
            Self {
                viewport,
                source,
                frame,
            },
            state,
        )
    }

    /// <summary>繪製子彈層時不持有記憶體鎖，以便在同一視口內巢狀呼叫。</summary>
    fn keep(self, ctx: &egui::Context, state: LayerState) {
        ctx.data_mut(|data| {
            data.get_temp_mut_or_default::<ActiveLayers>(self.viewport)
                .entries
                .insert(self.source, (self.frame, state));
        });
    }
}

/// <summary>以卡片色盤建立浮層，明暗主題共用陰影與邊緣。</summary>
fn surface(t: Palette, padding: i8) -> Frame {
    Frame::NONE
        .fill(t.paper)
        .inner_margin(padding)
        .corner_radius(t.cards.control_radius(18))
        .stroke(Stroke::new(1_f32, t.line))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 22,
            spread: 0,
            color: Ink::from_black_alpha(28),
        })
}
impl View<'_> {
    /// <summary>讓重複的觸發文字也能各自維持開關狀態及焦點。</summary>
    fn trigger(&mut self, key: egui::Id, label: &str) -> Response {
        let w = (self
            .ui
            .painter()
            .layout_no_wrap(label.to_owned(), sized(self.ui, 14., true), self.t.text)
            .size()
            .x
            + 36.)
            .min(self.ui.available_width());
        self.ui
            .push_id(key, |ui| {
                View {
                    ui,
                    t: self.t,
                    theme: self.theme,
                }
                .toolbar_button(label, w, false, true)
            })
            .inner
    }
    /// <summary>顯示對話框。內容回傳 Some 時提交，退出或按背景則無結果。</summary>
    pub fn dialog<R>(
        &mut self,
        key: impl Hash,
        trigger: &str,
        title: &str,
        body: impl FnOnce(&mut View<'_>) -> Option<R>,
    ) -> Option<R> {
        self.modal(key, trigger, title, Kind::Dialog, |ui, _| body(ui))
    }
    /// <summary>從右側開啟抽屜，內容過長時僅在抽屜內捲動。</summary>
    pub fn drawer<R>(
        &mut self,
        key: impl Hash,
        trigger: &str,
        title: &str,
        body: impl FnOnce(&mut View<'_>) -> Option<R>,
    ) -> Option<R> {
        self.modal(key, trigger, title, Kind::Drawer, |ui, _| body(ui))
    }
    /// <summary>底部動作清單。取消及點擊外側皆不會回傳項目。</summary>
    pub fn action_sheet(
        &mut self,
        key: impl Hash,
        trigger: &str,
        title: &str,
        actions: &[&str],
    ) -> Option<usize> {
        self.modal(key, trigger, title, Kind::Sheet, |ui, _| {
            let mut chosen = None;
            for (i, label) in actions.iter().enumerate() {
                if ui.button(label) {
                    chosen = Some(i);
                }
            }
            chosen
        })
    }
    /// <summary>確認與取消各自回傳一次。背景和退出鍵不會提交或隱藏警示。</summary>
    pub fn alert_dialog(&mut self, trigger: &str, spec: AlertDialogSpec<'_>) -> Option<bool> {
        self.modal(
            (spec.mount, spec.scope),
            trigger,
            spec.title,
            Kind::Alert,
            |ui, opening| {
                ui.label(spec.description);
                ui.divider();
                ui.toolbar(|bar| {
                    let cancel = bar.toolbar_button(spec.cancel_label, 104., false, true);
                    if opening {
                        cancel.request_focus();
                    }
                    if cancel.clicked() {
                        return Some(false);
                    }
                    if spec.destructive {
                        bar.t.blue = bar.t.danger;
                        bar.t.on = bricks_egui::color(bar.t.semantic().on_danger);
                    }
                    bar.toolbar_button(spec.confirm_label, 112., true, true)
                        .clicked()
                        .then_some(true)
                })
            },
        )
    }
    /// <summary>統一阻隔背景事件，關閉後把焦點交還觸發器。每個視口只有頂層處理退出鍵。</summary>
    fn modal<R>(
        &mut self,
        key: impl Hash,
        label: &str,
        title: &str,
        kind: Kind,
        body: impl FnOnce(&mut View<'_>, bool) -> Option<R>,
    ) -> Option<R> {
        let id = self.ui.make_persistent_id(("panel", kind, key));
        let trigger = self.trigger(id, label);
        let ctx = self.ui.ctx().clone();
        // 前景層存在的最後一幀仍會封鎖背景焦點。待宿主移除該層後再交回。
        let (slot, previous) = LayerSlot::take(&ctx, id);
        if matches!(previous, Some(LayerState::Restore))
            && trigger.enabled()
            && self.ui.is_rect_visible(trigger.rect)
            && ctx.memory(|m| m.focused().is_none_or(|f| f == trigger.id))
        {
            trigger.request_focus();
        }
        let opening = trigger.clicked();
        let active = opening || matches!(previous, Some(LayerState::Open));
        ctx.accesskit_node_builder(trigger.id, |n| n.set_expanded(active));
        if !active {
            return None;
        }
        // 輔助點擊可以略過聚焦事件。先把焦點從背景移到入口，內容若自行聚焦會優先於預設關閉鍵。
        if opening {
            trigger.request_focus();
        }
        guard_ime(&ctx);
        let t = self.t;
        let size = ctx.content_rect().size();
        let (pivot, width) = match kind {
            Kind::Drawer => (Align2::RIGHT_CENTER, 334.),
            Kind::Sheet => (Align2::CENTER_BOTTOM, 422.),
            _ => (Align2::CENTER_CENTER, 374.),
        };
        let w = (size.x - 58.).clamp(1., width);
        let h = (size.y - 58.).max(1.);
        let inherited = self.ui.style().animation_time <= 0.;
        let area = t
            .modal_area_in(id, inherited)
            .anchor(pivot, vec2(0., 0.))
            .default_width(w + 38.);
        let mut close = false;
        let response = egui::Modal::new(id)
            .area(area)
            .frame(surface(t, 18))
            .backdrop_color(Ink::from_black_alpha(82))
            .show(&ctx, |ui| {
                access::enter(ui, title, kind == Kind::Alert);
                if inherited {
                    ui.style_mut().animation_time = 0.;
                }
                ui.set_width(w);
                if kind == Kind::Drawer {
                    ui.set_min_height(h);
                }
                let mut view = View::using(ui, self.theme, t);
                view.scroll_area(id, h, |ui| {
                    ui.title(title);
                    let result = body(ui, opening);
                    if kind != Kind::Alert {
                        let cancel = ui.toolbar_button(
                            if kind == Kind::Sheet {
                                "取消"
                            } else {
                                "關閉"
                            },
                            86.,
                            false,
                            true,
                        );
                        if opening && !ctx.memory(|m| m.focused().is_some_and(|f| f != trigger.id))
                        {
                            cancel.request_focus();
                        }
                        close = cancel.clicked();
                    }
                    result
                })
            });
        let dismiss = response.should_close();
        if close || response.inner.is_some() || (dismiss && kind != Kind::Alert) {
            slot.keep(&ctx, LayerState::Restore);
            trigger.request_focus();
            ctx.request_repaint();
        } else {
            slot.keep(&ctx, LayerState::Open);
        }
        response.inner
    }

    /// <summary>非模態浮層，內部操作可連續進行，回傳結果時關閉。</summary>
    pub fn popover<R>(
        &mut self,
        key: impl Hash,
        label: &str,
        body: impl FnOnce(&mut View<'_>) -> Option<R>,
    ) -> Option<R> {
        let id = self.ui.make_persistent_id(("popover", key));
        let trigger = self.trigger(id, label);
        let ctx = self.ui.ctx().clone();
        let (slot, previous) = LayerSlot::take(&ctx, id);
        let mut open = matches!(previous, Some(LayerState::Open));
        if trigger.clicked() {
            open = !open;
        }
        let was_open = open;
        open &= trigger.enabled() && self.ui.is_rect_visible(trigger.rect);
        if open {
            guard_ime(&ctx);
        }
        let t = self.t;
        let w = (ctx.content_rect().width() - 44.).clamp(1., 262.);
        let value = egui::Popup::from_response(&trigger)
            .open_bool(&mut open)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(w + 26.)
            .frame(surface(t, 12))
            .show(|ui| {
                ui.set_width(w);
                View::using(ui, self.theme, t).scroll_area(
                    id,
                    (ctx.content_rect().height() * 0.55).min(378.),
                    body,
                )
            })
            .and_then(|r| r.inner);
        if value.is_some() || (was_open && !open && ctx.input(|i| i.key_pressed(Key::Escape))) {
            trigger.request_focus();
            open = false;
            ctx.request_repaint();
        }
        if open {
            slot.keep(&ctx, LayerState::Open);
        }
        ctx.accesskit_node_builder(trigger.id, |n| n.set_expanded(open));
        value
    }

    /// <summary>以穩定項目鍵回報命令。鍵盤上下鍵與輸入首字會自動跳過分隔線及停用項。</summary>
    pub fn menu(&mut self, key: impl Hash, label: &str, items: &[MenuItemSpec<'_>]) -> Option<u64> {
        self.menu_decorated(key, label, items, |_| MenuDecoration::default())
    }

    /// <summary>標記只決定繪製和輔助說明。漫遊、子選單和命令資格一律由同一份項目與核心引擎決定。</summary>
    pub fn menu_decorated(
        &mut self,
        key: impl Hash,
        label: &str,
        items: &[MenuItemSpec<'_>],
        decorate: impl Fn(u64) -> MenuDecoration,
    ) -> Option<u64> {
        let id = self.ui.make_persistent_id(("menu", key));
        let env = self.control_appearance();
        let ctx = self.ui.ctx().clone();
        let (slot, previous) = LayerSlot::take(&ctx, id);
        let mut active = match previous {
            Some(LayerState::Menu(key)) => Some(key),
            _ => None,
        };
        let mut shown = false;
        let result = self.popover(id, label, |menu| {
            shown = true;
            let composing = guard_ime(&ctx);
            if !composing && ctx.input(|i| i.key_pressed(Key::Tab)) {
                menu.ui.close();
                active = None;
                return None;
            }
            let mut model = MenuEngine::new();
            model.active_index = items
                .iter()
                .position(|i| Some(i.id) == active && !i.disabled && !i.separator);
            let opening = model.active_index.is_none();
            if opening {
                model.move_next(items);
            }
            let previous = model.active_index;
            let mut selected = None;
            if !opening && !composing {
                ctx.input_mut(|input| {
                    use crate::{
                        behavior::navigation::{MenuEffect, MenuKey},
                        tokens::Direction,
                    };
                    let direction = if env.rtl {
                        Direction::Rtl
                    } else {
                        Direction::Ltr
                    };
                    if input.consume_key(Modifiers::NONE, Key::ArrowDown) {
                        model.key(items, MenuKey::Down, direction, false);
                    }
                    if input.consume_key(Modifiers::NONE, Key::ArrowUp) {
                        model.key(items, MenuKey::Up, direction, false);
                    }
                    for (key, nav) in [
                        (Key::ArrowLeft, MenuKey::Left),
                        (Key::ArrowRight, MenuKey::Right),
                    ] {
                        if input.consume_key(Modifiers::NONE, key)
                            && let MenuEffect::Enter(index) =
                                model.key(items, nav, direction, false)
                        {
                            selected = Some(items[index].id);
                        }
                    }
                    for e in &input.events {
                        if let egui::Event::Text(s) = e
                            && let Some(ch) = s.chars().next()
                        {
                            model.typeahead(items, ch);
                        }
                    }
                });
            }
            if previous != model.active_index {
                ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            }
            for (index, item) in items.iter().enumerate() {
                if item.separator {
                    menu.divider();
                    continue;
                }
                let current = Some(index) == model.active_index;
                let row = menu.menu_row(item, current, decorate(item.id), env);
                if current && (opening || model.active_index != previous) {
                    row.request_focus();
                    row.scroll_to_me(None);
                }
                if row.has_focus() {
                    ctx.memory_mut(|m| {
                        m.set_focus_lock_filter(
                            row.id,
                            egui::EventFilter {
                                vertical_arrows: true,
                                horizontal_arrows: true,
                                ..Default::default()
                            },
                        )
                    });
                }
                if row.clicked() && !item.disabled && !composing && selected.is_none() {
                    selected = Some(item.id);
                }
            }
            active = model.active_index.map(|i| items[i].id);
            selected
        });
        if shown
            && result.is_none()
            && let Some(key) = active
        {
            slot.keep(&ctx, LayerState::Menu(key));
        }
        result
    }
    /// <summary>左右各保留圖示欄，極窄時獨立成列。文字按實際字寬換行，焦點環畫在命中區內。</summary>
    fn menu_row(
        &mut self,
        item: &MenuItemSpec<'_>,
        current: bool,
        mark: MenuDecoration,
        env: crate::view::ControlAppearance,
    ) -> Response {
        use egui::{Sense, StrokeKind, pos2};
        let t = self.t;
        let width = self.ui.available_width().max(1.);
        let pad = 8f32.min(width / 5.);
        let lane = (16. * env.scale).clamp(16., 26.);
        let stacked = width < 2. * (pad + lane) + 32. * env.scale;
        let inset = if stacked { pad } else { pad + lane };
        let size = 14. * env.scale;
        let ink = if mark.danger {
            t.danger
        } else if item.disabled {
            t.dim
        } else if current || mark.selected {
            t.marked
        } else {
            t.text
        };
        let galley = self.ui.painter().layout(
            item.label.to_owned(),
            sized(self.ui, size, current),
            if env.contrast && item.disabled && !mark.danger {
                t.text
            } else {
                ink
            },
            (width - 2. * inset).max(1.),
        );
        let strip = if stacked { lane + 4. } else { 0. };
        let height = (galley.size().y + 14. + strip).max(34.);
        let (rect, _) = self
            .ui
            .allocate_exact_size(vec2(width, height), Sense::hover());
        let id = self.ui.make_persistent_id(("item", item.id));
        let row = self.ui.interact(
            rect,
            id,
            if item.disabled {
                Sense::hover()
            } else {
                Sense::click()
            },
        );
        row.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                !item.disabled && row.enabled(),
                item.label,
            )
        });
        self.ui.ctx().accesskit_node_builder(row.id, |n| {
            n.set_role(egui::accesskit::Role::MenuItem);
            n.set_label(item.label);
            if item.disabled {
                n.set_disabled();
            }
            if mark.selected {
                n.set_selected(true);
            }
            if mark.danger {
                n.set_description("危險操作");
            }
        });
        let painter = self.ui.painter().with_clip_rect(rect);
        let focus = if env.contrast { t.text } else { t.blue };
        let radius = t.cards.control_radius(9);
        painter.rect_filled(
            rect,
            radius,
            if current || mark.selected {
                t.chosen
            } else if row.hovered() && !item.disabled {
                t.faint
            } else {
                t.paper
            },
        );
        let x = if env.rtl {
            rect.right() - inset - galley.size().x
        } else {
            rect.left() + inset
        };
        let y = rect.center().y + (strip - galley.size().y) * 0.5;
        painter.galley(pos2(x, y), galley, ink);
        let side = (pad + lane * 0.5).min(width * 0.25);
        let cy = if stacked {
            rect.top() + strip * 0.5 + 3.
        } else {
            rect.center().y
        };
        let (start, end) = if env.rtl {
            (rect.right() - side, rect.left() + side)
        } else {
            (rect.left() + side, rect.right() - side)
        };
        let stroke = Stroke::new(if env.contrast { 2.5_f32 } else { 2_f32 }, ink);
        let d = (lane * 0.28).min(width * 0.1);
        if mark.selected {
            painter.line_segment(
                [pos2(start - d, cy), pos2(start - d * 0.25, cy + d * 0.7)],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(start - d * 0.25, cy + d * 0.7),
                    pos2(start + d, cy - d * 0.7),
                ],
                stroke,
            );
        }
        if item.disabled {
            painter.circle_stroke(pos2(end, cy), d, stroke);
            painter.line_segment(
                [
                    pos2(end - d * 0.7, cy + d * 0.7),
                    pos2(end + d * 0.7, cy - d * 0.7),
                ],
                stroke,
            );
        } else if item.has_submenu {
            let dx = if env.rtl { -d * 0.5 } else { d * 0.5 };
            for dy in [d, -d] {
                painter.line_segment([pos2(end - dx, cy + dy), pos2(end + dx, cy)], stroke);
            }
        }
        if mark.danger {
            let x = if env.rtl {
                rect.right() - 5.
            } else {
                rect.left() + 5.
            };
            painter.vline(x, rect.shrink(7.).y_range(), Stroke::new(2_f32, t.danger));
        }
        if row.has_focus() || current {
            painter.rect_stroke(
                rect.shrink(1.),
                radius,
                Stroke::new(if env.contrast { 2_f32 } else { 1.5_f32 }, focus),
                StrokeKind::Inside,
            );
        }
        row
    }
    /// <summary>唯讀預覽不搶焦點。延遲依視窗時間計算，移入預覽時保持顯示，退出後需先移開才再開。</summary>
    pub fn hover_card(
        &mut self,
        label: &str,
        spec: HoverCardSpec<'_>,
        body: impl FnOnce(&mut View<'_>),
    ) -> bool {
        let id = self
            .ui
            .make_persistent_id(("hover", spec.mount, spec.anchor));
        let r = self.trigger(id, label);
        let ctx = self.ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let (slot, previous) = LayerSlot::take(&ctx, id);
        let mut state = match previous {
            Some(LayerState::Hover(value)) => value,
            _ => Preview::default(),
        };
        let over = r.hovered() || r.has_focus() || spec.open;
        let inside = over
            || state.rect.is_some_and(|b| {
                ctx.input(|i| i.pointer.hover_pos().is_some_and(|pos| b.contains(pos)))
            });
        if !inside {
            state.dismissed = false;
        }
        if inside && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            state.dismissed = true;
        }
        let want = inside && !state.dismissed;
        if want != state.want {
            state.since = now;
            state.want = want;
        }
        if want != state.open {
            let ms = if spec.open || state.dismissed {
                0
            } else if want {
                spec.open_delay_ms
            } else {
                spec.close_delay_ms
            };
            let remaining = f64::from(ms) * 0.001 - (now - state.since);
            if remaining <= 0. {
                state.open = want;
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(remaining));
            }
        }
        if !r.enabled()
            || !self.ui.is_rect_visible(r.rect)
            || !ctx.memory(|m| m.allows_interaction(r.layer_id))
        {
            state = Preview::default();
        }
        state.rect = None;
        if state.open {
            let w = (ctx.content_rect().width() - 54.).clamp(1., 268.);
            state.rect = egui::Popup::from_response(&r)
                .open(true)
                .width(w + 30.)
                .frame(surface(self.t, 14))
                .sense(egui::Sense::hover())
                .show(|ui| {
                    ui.set_width(w);
                    ui.disable();
                    ui.set_opacity(1.);
                    let mut view = View::using(ui, self.theme, self.t);
                    view.title(spec.title);
                    body(&mut view);
                })
                .map(|r| r.response.rect);
        }
        if state.want || state.open || state.dismissed {
            slot.keep(&ctx, LayerState::Hover(state));
        }
        state.open
    }
}

#[derive(Default, Clone, Copy)]
struct Preview {
    want: bool,
    open: bool,
    dismissed: bool,
    since: f64,
    rect: Option<egui::Rect>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// <summary>OVL-12、OVL-29。兩個視口交替使用同一個識別，其他來源每幀更換，保留量只涵蓋相鄰兩幀。</summary>
    #[test]
    fn overlay_history_expires_per_viewport() {
        let ctx = egui::Context::default();
        let first = egui::ViewportId::ROOT;
        let second = egui::ViewportId::from_hash_of("另一扇窗");
        let stable = egui::Id::new("相同來源");
        // 第二個視口只在首尾兩次繪製，第一個視口的大量更新不得清掉它的狀態。
        for step in 0..=1001 {
            let viewport_id = if step == 0 || step == 1001 {
                second
            } else {
                first
            };
            let mut raw = egui::RawInput {
                viewport_id,
                ..Default::default()
            };
            raw.viewports.entry(second).or_default();
            let _ = ctx.run(raw, |ctx| {
                let (slot, old) = LayerSlot::take(ctx, stable);
                let expected = if viewport_id == second { 7 } else { 9 };
                if step < 2 {
                    assert!(old.is_none());
                } else {
                    assert!(matches!(old,Some(LayerState::Menu(key)) if key == expected));
                }
                let viewport = slot.viewport;
                slot.keep(ctx, LayerState::Menu(expected));
                let (row, prior) = LayerSlot::take(ctx, egui::Id::new(("列", step)));
                assert!(prior.is_none());
                row.keep(ctx, LayerState::Open);
                ctx.data_mut(|data| {
                    let entries = &data
                        .get_temp_mut_or_default::<ActiveLayers>(viewport)
                        .entries;
                    assert!(entries.len() <= 3);
                });
            });
        }
        // 前一視口略過完整一幀，不得再接收任何舊選取或復焦。
        let _ = ctx.run(Default::default(), |_| {});
        let _ = ctx.run(Default::default(), |ctx| {
            let (slot, old) = LayerSlot::take(ctx, stable);
            assert!(old.is_none());
            ctx.data_mut(|data| {
                assert!(
                    data.get_temp_mut_or_default::<ActiveLayers>(slot.viewport)
                        .entries
                        .is_empty()
                )
            });
        });
    }
}
