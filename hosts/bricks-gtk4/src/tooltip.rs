//! 以原生覆蓋容器承載提示。輔助文字與浮層都不取得鍵盤焦點，存活期間由呼叫端持有綁定。
use bricks_adapters::tooltip::TooltipHandle;
use bricks_components::{TooltipInput, TooltipPlan, TooltipSpec, tooltip::Rect};
use bricks_tokens::GeometryRevision;
use gtk4::{
    EventControllerFocus, EventControllerMotion, Fixed, Label, Orientation, Overlay, Widget, glib,
    prelude::*,
};
use std::{cell::Cell, rc::Rc};

/// <summary>觸發項和容器使用弱參考，拆下綁定時一併移除動態控制器。</summary>
pub struct Tooltip(Rc<Binding>);

struct Binding {
    trigger: glib::WeakRef<Widget>,
    root: glib::WeakRef<Overlay>,
    surface: Fixed,
    label: Label,
    inline: Label,
    motion: EventControllerMotion,
    focus: EventControllerFocus,
    text: String,
    state: TooltipHandle,
    moved_at: Cell<Option<i64>>,
    pointer: Cell<Option<(i32, i32)>>,
    plan: Cell<TooltipPlan>,
    revision: Cell<u64>,
    watching: Cell<bool>,
    inline_only: bool,
}

impl Tooltip {
    /// <summary>傳入已掛載的來源按鈕、其覆蓋容器與預留的可換行說明。純觸控環境可指定常駐說明。</summary>
    pub fn attach(
        root: &Overlay,
        trigger: &impl IsA<Widget>,
        inline: &Label,
        spec: TooltipSpec<'_>,
        inline_only: bool,
    ) -> Self {
        let trigger = trigger.as_ref();
        let text = spec.description().unwrap_or_default().to_owned();
        let surface = Fixed::new();
        surface.set_can_target(false);
        surface.set_focusable(false);
        surface.set_visible(false);
        let label = Label::builder()
            .label(&text)
            .accessible_role(gtk4::AccessibleRole::Tooltip)
            .build();
        label.add_css_class("osd");
        label.set_can_target(false);
        label.set_focusable(false);
        surface.put(&label, 0., 0.);
        root.add_overlay(&surface);
        inline.set_label(&text);
        inline.set_wrap(true);
        inline.set_visible(false);
        let motion = EventControllerMotion::new();
        motion.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let focus = EventControllerFocus::new();
        let binding = Rc::new(Binding {
            trigger: trigger.downgrade(),
            root: root.downgrade(),
            surface,
            label,
            inline: inline.clone(),
            text,
            motion: motion.clone(),
            focus: focus.clone(),
            state: TooltipHandle::default(),
            moved_at: Cell::default(),
            pointer: Cell::default(),
            plan: Cell::default(),
            revision: Cell::new(0),
            watching: Cell::new(false),
            inline_only,
        });
        // 控制器回呼不持有強參考，晚到訊號不能復活舊的明細頁面。
        let weak = Rc::downgrade(&binding);
        motion.connect_motion(move |_, x, y| {
            if let Some(b) = weak.upgrade() {
                b.pointer.set(Some((x.floor() as i32, y.floor() as i32)));
                b.refresh();
            }
        });
        let weak = Rc::downgrade(&binding);
        motion.connect_leave(move |_| {
            if let Some(b) = weak.upgrade() {
                b.pointer.set(None);
                b.refresh();
            }
        });
        let weak = Rc::downgrade(&binding);
        focus.connect_enter(move |_| {
            if let Some(b) = weak.upgrade() {
                b.refresh();
            }
        });
        let weak = Rc::downgrade(&binding);
        focus.connect_leave(move |_| {
            if let Some(b) = weak.upgrade() {
                b.refresh();
            }
        });
        root.add_controller(motion);
        trigger.add_controller(focus);
        binding.refresh();
        Self(binding)
    }

    /// <summary>先交由輸入法及重複按鍵政策過濾。回傳真值時父層必須停止退出事件傳遞。</summary>
    pub fn dismiss(&self, composing: bool) -> bool {
        if !self.0.state.dismiss(composing) {
            return false;
        }
        self.0.apply(TooltipPlan::Hidden);
        true
    }

    /// <summary>宿主完成換頁或改變可見區後，可立即重算並讀取目前顯示方式。</summary>
    pub fn refresh(&self) -> TooltipPlan {
        self.0.refresh();
        self.0.plan.get()
    }

    /// <summary>供原生驗證確認浮動標籤已掛載、核對容器座標且無法取得焦點。</summary>
    pub fn presented(&self) -> bool {
        self.0.state.confirmed().is_some()
            && self.0.label.is_mapped()
            && !self.0.label.is_focusable()
            && self.0.surface.is_visible()
    }
}

impl Binding {
    /// <summary>懸停或焦點期間才追蹤幾何改變。未配置的首幀待原生視窗分配尺寸後再量測。</summary>
    fn refresh(self: &Rc<Self>) {
        let (Some(root), Some(trigger)) = (self.root.upgrade(), self.trigger.upgrade()) else {
            self.apply(TooltipPlan::Hidden);
            return;
        };
        let focused = trigger.root().and_then(|r| r.focus()).as_ref() == Some(&trigger);
        let rect = trigger.compute_bounds(&root);
        let anchor = rect
            .map(|r| Rect {
                x: r.x().floor() as i32,
                y: r.y().floor() as i32,
                width: ((r.x() + r.width()).ceil() - r.x().floor()) as i32,
                height: ((r.y() + r.height()).ceil() - r.y().floor()) as i32,
            })
            .unwrap_or(Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            });
        let hovered = self.pointer.get().is_some_and(|(x, y)| {
            x >= anchor.x && x < anchor.right() && y >= anchor.y && y < anchor.bottom()
        });
        let revision = self.revision.get().saturating_add(1);
        self.revision.set(revision);
        let width = self.label.measure(Orientation::Horizontal, -1).1;
        let height = self.label.measure(Orientation::Vertical, width).1;
        let plan = self.state.project_input(
            TooltipSpec::plain(&self.text),
            TooltipInput {
                anchor,
                viewport: Rect {
                    x: 0,
                    y: 0,
                    width: root.width(),
                    height: root.height(),
                },
                revision: GeometryRevision::from_raw(revision).unwrap_or(GeometryRevision::INVALID),
                size: (width, height),
                focused,
                hovered,
                pointer: self.pointer.get(),
                inline_only: self.inline_only,
            },
        );
        self.apply(plan);
        if let TooltipPlan::Floating(expected) = plan
            && self.label.is_mapped()
            && let Some(b) = self.label.compute_bounds(&root)
            && let Some(ticket) = self.state.pending()
        {
            // 同一次移動的前兩個原生繪製週期可能仍讀到舊配置，不因密集的指標訊號提前耗盡等待。
            let actual = Rect {
                x: b.x().round() as i32,
                y: b.y().round() as i32,
                width: b.width().round() as i32,
                height: b.height().round() as i32,
            };
            let settled = self
                .moved_at
                .get()
                .zip(root.frame_clock())
                .is_some_and(|(start, clock)| clock.frame_counter().saturating_sub(start) >= 2);
            if (expected == actual || settled) && !ticket.acknowledge(actual) {
                eprintln!("GTK4 提示位置不符，預期 {expected:?} 實際 {actual:?}");
                self.apply(self.state.plan());
            }
        }
        if !self.inline_only
            && (focused || hovered || matches!(plan, TooltipPlan::Floating(_)))
            && !self.watching.replace(true)
        {
            let weak = Rc::downgrade(self);
            root.add_tick_callback(move |_, _| {
                let Some(b) = weak.upgrade() else {
                    return glib::ControlFlow::Break;
                };
                b.refresh();
                // 收起後即停止要求重繪。下一個焦點或指標事件會按需恢復追蹤。
                if b.plan.get() != TooltipPlan::Hidden {
                    glib::ControlFlow::Continue
                } else {
                    b.watching.set(false);
                    glib::ControlFlow::Break
                }
            });
        }
    }

    /// <summary>重排前後相同的計畫不寫回版面，避免每幀重觸發尺寸分配。</summary>
    fn apply(&self, plan: TooltipPlan) {
        if self.plan.replace(plan) == plan {
            return;
        }
        self.inline.set_visible(plan == TooltipPlan::Inline);
        if let TooltipPlan::Floating(r) = plan {
            self.moved_at.set(
                self.surface
                    .frame_clock()
                    .map(|clock| clock.frame_counter()),
            );
            self.surface
                .move_(&self.label, f64::from(r.x), f64::from(r.y));
            self.surface.set_visible(true);
        } else {
            self.surface.set_visible(false);
        }
    }
}

impl Drop for Binding {
    /// <summary>解除原生訊號來源，允許同一按鈕重新綁定而不共用舊的退出狀態。</summary>
    fn drop(&mut self) {
        if let Some(root) = self.root.upgrade() {
            root.remove_controller(&self.motion);
            if self.surface.parent().as_ref() == Some(root.upcast_ref()) {
                root.remove_overlay(&self.surface);
            }
        }
        if let Some(trigger) = self.trigger.upgrade() {
            trigger.remove_controller(&self.focus);
        }
        self.inline.set_visible(false);
    }
}
