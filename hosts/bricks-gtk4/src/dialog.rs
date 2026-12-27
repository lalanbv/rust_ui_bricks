//! 每個頂層視窗共用一個模態堆疊。各個對話框獨立擁有樣式及原生訊號，回呼只借用管理器的弱引用。
use crate::{Sheet, button, prepare_window};
use bricks_behavior::runtime::guard_host_callback;
use bricks_behavior::{
    DismissPolicy, DismissReason, FocusScope, LayerClass, Modality, OpenOverlayRequest,
    OverlayKind, ScrollPolicy,
    overlay::dialog::{DialogDismiss, DialogStack, DialogTicket, DismissOutcome, ReleaseRoute},
};
use bricks_resolve::{ComponentVariant, PublishedTheme};
use bricks_tokens::{BricksError, GeometryRevision, OverlayId, ScopeId};
use gtk4::{Box as Container, Button, Label, Orientation, Widget, Window, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

/// <summary>框架使用原生物件弱引用確認焦點目標。來源作用域決定樣式與卸載責任。</summary>
pub struct ConfirmSpec<'a> {
    pub id: OverlayId,
    pub scope: Option<ScopeId>,
    pub title: &'a str,
    pub message: &'a str,
    pub accept: &'a str,
    pub trigger: Option<&'a Widget>,
    pub fallback: Option<&'a Widget>,
}

/// <summary>對話框交給宿主顯示，測試也使用同一批原生控制項。收到關閉後應釋放額外參考。</summary>
#[derive(Clone)]
pub struct ConfirmView {
    pub ticket: DialogTicket,
    pub window: Window,
    pub cancel: Button,
    pub accept: Button,
}

struct Active {
    view: ConfirmView,
    scope: Option<ScopeId>,
    previous: Option<glib::WeakRef<Widget>>,
    trigger: Option<glib::WeakRef<Widget>>,
    fallback: Option<glib::WeakRef<Widget>>,
    respond: Option<Box<dyn FnOnce(bool)>>,
    _sheet: Sheet,
    handlers: Vec<(glib::Object, glib::SignalHandlerId)>,
}

impl Drop for Active {
    /// <summary>先切斷訊號，外部即使保留原生按鈕也不會繼續持有應用回呼或操作新世代。</summary>
    fn drop(&mut self) {
        for (object, id) in self.handlers.drain(..) {
            object.disconnect(id);
        }
        self.view.window.destroy();
    }
}

/// <summary>最後一筆焦點交接的實際結果。不保存原生物件、標題或使用者文字。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusResult {
    Primary,
    Fallback,
    Moved,
    Unavailable,
    Superseded,
}

/// <summary>同一宿主最多保留八個仍在使用或等待退場的世代。每個視窗使用自己的管理器。</summary>
pub struct DialogHost {
    parent: glib::WeakRef<Window>,
    stack: RefCell<DialogStack<bool, 8>>,
    active: RefCell<Vec<Active>>,
    failed: Cell<bool>,
    focus: Cell<Option<(DialogTicket, FocusResult)>>,
}

impl DialogHost {
    /// <summary>只保留根視窗的弱引用。呼叫端在根視窗銷毀前呼叫 shutdown。</summary>
    pub fn new(window: &impl IsA<Window>) -> Result<Rc<Self>, BricksError> {
        Ok(Rc::new(Self {
            parent: window.as_ref().downgrade(),
            stack: RefCell::new(DialogStack::new()?),
            active: RefCell::new(Vec::with_capacity(8)),
            failed: Cell::new(false),
            focus: Cell::new(None),
        }))
    }

    /// <summary>以開啟票核對診斷，晚到的退場回呼不更新此記錄。</summary>
    pub fn last_focus(&self) -> Option<(DialogTicket, FocusResult)> {
        self.focus.get()
    }

    /// <summary>應用回呼曾異常展開時，此視窗的對話框將永久停止接收輸入。</summary>
    pub fn failed(&self) -> bool {
        self.failed.get()
    }

    /// <summary>同時取得互動深度、背景鎖、待清理位置與仍已連接的訊號數。</summary>
    pub fn counts(&self) -> (usize, usize, usize, usize) {
        let stack = self.stack.borrow();
        (
            stack.depth(),
            stack.locks() as usize,
            stack.occupied(),
            self.active.borrow().iter().map(|v| v.handlers.len()).sum(),
        )
    }

    /// <summary>準備原生視窗、控制項與來源品牌。呼叫端在成功後以原生方式呈現視窗。</summary>
    pub fn confirm(
        self: &Rc<Self>,
        spec: ConfirmSpec<'_>,
        theme: &PublishedTheme,
        respond: impl FnOnce(bool) + 'static,
    ) -> Result<ConfirmView, BricksError> {
        let parent = self
            .parent
            .upgrade()
            .ok_or_else(|| BricksError::stale("dialog.parent"))?;
        let geometry = GeometryRevision::try_from(1)?;
        let ticket = self.stack.borrow_mut().prepare(OpenOverlayRequest {
            overlay_id: spec.id,
            source_scope: spec.scope,
            trigger_mount: None,
            opening_input: None,
            kind: OverlayKind::Dialog,
            modality: Modality::Modal,
            focus_scope: FocusScope::Trap,
            dismiss: DismissPolicy {
                escape: true,
                outside_pointer: false,
                interceptable: false,
            },
            scroll: ScrollPolicy::BlockBackground,
            layer: LayerClass::Dialog,
            geometry_revision: geometry,
        })?;
        let built = prepare_window(|window| {
            window.set_title(Some(spec.title));
            window.set_modal(true);
            // 以根為暫時父視窗，兩個來源的壽命互相獨立。下層先卸載不會級聯銷毀上層。
            window.set_transient_for(Some(&parent));
            window.set_destroy_with_parent(true);
            window.set_default_width(360);
            let content = Container::new(Orientation::Vertical, 12);
            content.add_css_class("bricks-card");
            let message = Label::new(Some(spec.message));
            message.add_css_class("bricks-label");
            message.set_xalign(0.);
            message.set_wrap(true);
            let cancel = button("取消", ComponentVariant::Secondary, true);
            let accept = button(spec.accept, ComponentVariant::Primary, true);
            content.append(&message);
            content.append(&cancel);
            content.append(&accept);
            window.set_child(Some(&content));
            let parts = [
                message.upcast(),
                content.upcast(),
                cancel.clone().upcast(),
                accept.clone().upcast(),
            ];
            let mut installed = None;
            Sheet::prepare(&WidgetExt::display(window), theme, spec.scope)?
                .install(&parts, &mut installed)?;
            let sheet = installed.ok_or_else(|| BricksError::host_failure("dialog.style"))?;
            Ok((cancel, accept, sheet))
        });
        let (window, (cancel, accept, sheet)) = match built {
            Ok(parts) => parts,
            Err(e) => {
                self.retire(ticket);
                return Err(e);
            }
        };
        let view = ConfirmView {
            window,
            cancel,
            accept,
            ticket,
        };
        let mut handlers = Vec::with_capacity(5);
        let weak = Rc::downgrade(self);
        let initial = view.cancel.downgrade();
        // GTK4 在映射時才完成原生暫時父視窗的配置。尚未顯示的候選不應遮蔽原本的互動。
        let map = view.window.connect_map(move |window| {
            let Some(host) = weak.upgrade() else {
                return;
            };
            let ready = {
                let mut stack = host.stack.borrow_mut();
                stack.positioned(ticket, geometry) && stack.activate(ticket)
            };
            if ready
                && GtkWindowExt::focus(window).is_none()
                && let Some(cancel) = initial.upgrade()
            {
                GtkWindowExt::set_focus(window, Some(&cancel));
            }
        });
        handlers.push((view.window.clone().upcast(), map));
        for (button, value) in [(&view.cancel, false), (&view.accept, true)] {
            let weak = Rc::downgrade(self);
            let id = button.connect_clicked(move |_| {
                if let Some(host) = weak.upgrade() {
                    host.reply(ticket, value, DismissReason::Programmatic);
                }
            });
            handlers.push((button.clone().upcast(), id));
        }
        let weak = Rc::downgrade(self);
        let close = view.window.connect_close_request(move |_| {
            if let Some(host) = weak.upgrade() {
                host.reply(ticket, false, DismissReason::Programmatic);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        handlers.push((view.window.clone().upcast(), close));
        let keys = gtk4::EventControllerKey::new();
        let weak = Rc::downgrade(self);
        let key = keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk4::gdk::Key::Escape
                && let Some(host) = weak.upgrade()
            {
                host.reply(ticket, false, DismissReason::Escape);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        handlers.push((keys.clone().upcast(), key));
        view.window.add_controller(keys);
        self.active.borrow_mut().push(Active {
            view: view.clone(),
            scope: spec.scope,
            previous: GtkWindowExt::focus(&parent).map(|w| w.downgrade()),
            trigger: spec.trigger.map(|w| w.downgrade()),
            fallback: spec.fallback.map(|w| w.downgrade()),
            respond: Some(Box::new(respond)),
            _sheet: sheet,
            handlers,
        });
        Ok(view)
    }

    /// <summary>只接受最上層的原生動作。取出命令後解除借用，允許應用在回覆內重入、開窗或移除來源。</summary>
    fn reply(self: &Rc<Self>, ticket: DialogTicket, accepted: bool, reason: DismissReason) {
        let Ok(geometry) = GeometryRevision::try_from(1) else {
            return;
        };
        let input = DialogDismiss {
            reason,
            input: None,
            pointer: None,
            geometry,
            composing: false,
        };
        let intent = {
            let mut stack = self.stack.borrow_mut();
            if !stack.accepts(ticket)
                || stack.request(ticket, input, accepted) != Ok(DismissOutcome::Accepted)
            {
                return;
            }
            stack.take_intent(ticket)
        };
        let Some(intent) = intent else {
            return;
        };
        let native = {
            let mut active = self.active.borrow_mut();
            active
                .iter_mut()
                .find(|a| a.view.ticket == ticket)
                .map(|a| (a.view.window.clone(), a.respond.take()))
        };
        let Some((window, respond)) = native else {
            return;
        };
        let before = self.parent.upgrade().and_then(|p| GtkWindowExt::focus(&p));
        // 此處是 Rust 回到 GTK4 原生訊號前的最後邊界。失敗的回覆不能跨語言展開或再次交付。
        if let Some(respond) = respond
            && guard_host_callback(|| {
                respond(intent.value);
                Ok(())
            })
            .is_err()
        {
            self.failed.set(true);
            self.shutdown();
            if let Some(parent) = self.parent.upgrade() {
                parent.close();
            }
            return;
        }
        if !self.stack.borrow_mut().handoff(ticket) {
            return;
        }
        window.set_sensitive(false);
        window.set_visible(false);
        let after = self.parent.upgrade().and_then(|p| GtkWindowExt::focus(&p));
        self.restore(ticket, after.is_none() || after == before);
        // 下一個主迴圈才釋放訊號與樣式。若此時來源卸載，舊世代不得代替強制清理或操作新視窗。
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            if let Some(host) = weak.upgrade() {
                host.finish_exit(ticket);
            }
        });
    }

    /// <summary>優先回到仍在互動的下層視窗。回到主視窗時先查原觸發，其次查應用提供的回退。</summary>
    fn restore(&self, ticket: DialogTicket, owned: bool) {
        let Some(plan) = self.stack.borrow_mut().take_focus(ticket, true) else {
            return;
        };
        if !owned {
            self.focus.set(Some((ticket, FocusResult::Moved)));
            return;
        }
        self.focus.set(Some((ticket, FocusResult::Unavailable)));
        let targets = {
            let active = self.active.borrow();
            if let Some(to) = plan.destination {
                let Some(layer) = active.iter().find(|a| a.view.ticket == to) else {
                    return;
                };
                (
                    layer.view.window.clone(),
                    GtkWindowExt::focus(&layer.view.window),
                    Some(layer.view.cancel.clone().upcast::<Widget>()),
                )
            } else {
                let Some(root) = self.parent.upgrade() else {
                    return;
                };
                let Some(layer) = active.iter().find(|a| a.view.ticket == ticket) else {
                    return;
                };
                // 來源流程已明確移動焦點時，不能把它搶回開啟前的按鈕。
                let saved = layer.previous.as_ref().and_then(|w| w.upgrade());
                if let Some(current) = GtkWindowExt::focus(&root)
                    && Some(&current) != saved.as_ref()
                    && current.root().as_ref() == Some(root.upcast_ref::<gtk4::Root>())
                    && current.is_visible()
                    && current.is_sensitive()
                {
                    self.focus.set(Some((ticket, FocusResult::Moved)));
                    return;
                }
                (
                    root,
                    layer.trigger.as_ref().and_then(|w| w.upgrade()),
                    layer.fallback.as_ref().and_then(|w| w.upgrade()),
                )
            }
        };
        let (window, primary, fallback) = targets;
        for (candidate, kind) in [
            (primary, FocusResult::Primary),
            (fallback, FocusResult::Fallback),
        ] {
            let Some(target) = candidate else {
                continue;
            };
            if self.stack.borrow().top() != plan.destination || !window.is_visible() {
                self.focus.set(Some((ticket, FocusResult::Superseded)));
                return;
            }
            if target.root().as_ref() != Some(window.upcast_ref::<gtk4::Root>())
                || !target.is_visible()
                || !target.is_sensitive()
            {
                continue;
            }
            let accepted = target.grab_focus();
            // 原生焦點訊號可在此重入。新交接已經接手時不得覆寫它的實際結果或再試回退。
            if self.focus.get().is_none_or(|(owner, _)| owner != ticket) {
                return;
            }
            if self.stack.borrow().top() != plan.destination || !window.is_visible() {
                self.focus.set(Some((ticket, FocusResult::Superseded)));
                return;
            }
            if accepted
                && GtkWindowExt::focus(&window)
                    .is_some_and(|chosen| chosen == target || chosen.is_ancestor(&target))
            {
                self.focus.set(Some((ticket, kind)));
                return;
            }
        }
    }

    /// <summary>在沒有持有清單借用時斷開事件，銷毀原生頂層並歸還該世代樣式。</summary>
    fn release(&self, ticket: DialogTicket, route: ReleaseRoute) -> bool {
        let removed = {
            let mut active = self.active.borrow_mut();
            active
                .iter()
                .position(|a| a.view.ticket == ticket)
                .map(|i| active.swap_remove(i))
        };
        drop(removed);
        self.stack.borrow_mut().released(ticket, route)
    }

    /// <summary>只有等待正常退場的世代能結案，跨視窗與重複回呼沒有副作用。</summary>
    pub fn finish_exit(&self, ticket: DialogTicket) -> bool {
        if !self.stack.borrow().awaits_exit(ticket) {
            return false;
        }
        self.release(ticket, ReleaseRoute::Exit)
    }

    /// <summary>直接移除一個來源實例，保留其他品牌和新開啟的視窗。</summary>
    pub fn retire(&self, ticket: DialogTicket) -> bool {
        if !self.stack.borrow_mut().force(ticket) {
            return false;
        }
        self.restore(ticket, true);
        self.release(ticket, ReleaseRoute::Forced)
    }

    /// <summary>只處理呼叫當下屬於此來源的視窗，避免重入時釋放後續新開啟的資源。</summary>
    pub fn detach(&self, scope: ScopeId) -> usize {
        let keys: Vec<_> = self
            .active
            .borrow()
            .iter()
            .filter(|a| a.scope == Some(scope))
            .map(|a| a.view.ticket)
            .collect();
        // 先一次失效整個來源，避免逐一復焦到同樣即將卸載的下層。
        let count = self.stack.borrow_mut().force_scope(scope);
        for ticket in keys {
            self.restore(ticket, true);
            self.release(ticket, ReleaseRoute::Forced);
        }
        count
    }

    /// <summary>根視窗銷毀後不復焦。先撤銷所有權，再依序斷開訊號。</summary>
    pub fn shutdown(&self) {
        self.stack.borrow_mut().shutdown();
        let active = self.active.take();
        for layer in active {
            let ticket = layer.view.ticket;
            drop(layer);
            self.stack
                .borrow_mut()
                .released(ticket, ReleaseRoute::Forced);
        }
    }
}
