//! 交給原生堆疊切換頁面，背景的文字選取和捲動位置保持掛載。
use super::*;
use bricks_workbench::{Palette, PaletteInput, PaletteKey as Nav, PaletteWalk};
use gtk4::gdk::{Key, ModifierType as Mod};

pub(super) struct Search {
    pub(super) stack: gtk4::Stack,
    launch: gtk4::Button,
    field: Entry,
    rows: Container,
    origin: RefCell<Option<glib::WeakRef<Widget>>>,
    composing: Cell<bool>,
    updating: Cell<bool>,
    held: Cell<bool>,
    walk: RefCell<PaletteWalk>,
}

impl Search {
    /// <summary>使用獨立的原生搜尋框。整個工作台僅建立一組預編輯訂閱。</summary>
    pub(super) fn new(
        window: &ApplicationWindow,
        content: &Container,
        title: &Label,
        inner: &Container,
    ) -> Self {
        let launch = gtk4::Button::with_label(&Palette::launcher());
        let header = Container::new(Orientation::Horizontal, 8);
        title.set_hexpand(true);
        header.append(title);
        header.append(&launch);
        inner.append(&header);
        let stack = gtk4::Stack::new();
        stack.add_named(content, Some("content"));
        let body = Container::new(Orientation::Vertical, 12);
        body.set_margin_start(22);
        body.set_margin_end(22);
        body.set_margin_top(22);
        body.set_margin_bottom(22);
        let caption = Label::new(Some("搜尋快速命令"));
        caption.set_xalign(0.);
        caption.add_css_class("title-2");
        let field = entry("", &caption);
        let rows = Container::new(Orientation::Vertical, 8);
        body.append(&caption);
        body.append(&field);
        body.append(&rows);
        stack.add_named(
            &ScrolledWindow::builder()
                .child(&body)
                .hscrollbar_policy(gtk4::PolicyType::Never)
                .build(),
            Some("commands"),
        );
        window.set_child(Some(&stack));
        Self {
            stack,
            launch,
            field,
            rows,
            origin: RefCell::new(None),
            composing: Cell::new(false),
            updating: Cell::new(false),
            held: Cell::new(false),
            walk: Default::default(),
        }
    }
}

impl App {
    /// <summary>訊號只借用原生輸入物件，回呼只保留工作台的弱參考。</summary>
    pub(super) fn connect_search(
        self: &Rc<Self>,
        window: &ApplicationWindow,
        lease: WindowLease,
    ) -> Result<(), bricks_tokens::BricksError> {
        let weak = Rc::downgrade(self);
        self.search.launch.connect_clicked(move |_| {
            if let Some(app) = weak.upgrade() {
                app.search_event(PaletteInput::Open);
            }
        });
        let weak = Rc::downgrade(self);
        let watch = EntryWatch::attach(&self.search.field, move |field, event| {
            let _keep = &lease;
            let Some(app) = weak.upgrade() else {
                return;
            };
            if !app.alive.get() || app.search.updating.get() {
                return;
            }
            match event {
                EntryEvent::Composing => {
                    app.search.composing.set(true);
                    return;
                }
                EntryEvent::Finished { .. } => app.search.composing.set(false),
                EntryEvent::Changed => {}
            }
            let stamp = app.data.borrow().palette().map(Palette::stamp);
            if let Some(stamp) = stamp {
                app.search_event(PaletteInput::Edit(stamp, field.text().to_string()));
            }
        })?;
        self.watches.borrow_mut().push(watch);
        let weak = Rc::downgrade(self);
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        keys.connect_key_pressed(move |_, key, _, mods| {
            let Some(app) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if !app.alive.get() || app.search.composing.get() {
                return glib::Propagation::Proceed;
            }
            let state = app
                .data
                .borrow()
                .palette()
                .map(|p| (p.stamp(), p.spec().query.is_empty()));
            if let Some((stamp, empty)) = state {
                let nav = match key {
                    Key::Escape => Nav::Cancel,
                    Key::Up => Nav::Previous,
                    Key::Down => Nav::Next,
                    Key::Page_Down => Nav::PageNext,
                    Key::Page_Up => Nav::PagePrevious,
                    Key::BackSpace if empty => Nav::Back,
                    Key::Home if empty => Nav::Home,
                    Key::End if empty => Nav::End,
                    _ => return glib::Propagation::Proceed,
                };
                app.search_event(PaletteInput::Key(stamp, nav));
                return glib::Propagation::Stop;
            }
            if app.row_key(key, mods) {
                return glib::Propagation::Stop;
            }
            if key == Key::k
                && mods.intersects(Mod::CONTROL_MASK | Mod::META_MASK | Mod::SUPER_MASK)
                && !mods.intersects(Mod::SHIFT_MASK | Mod::ALT_MASK)
                && !app.data.borrow().overlay_open()
            {
                app.search.launch.emit_clicked();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        let weak = Rc::downgrade(self);
        keys.connect_key_released(move |_, key, _, _| {
            if let Some(app) = weak.upgrade() {
                app.rows.release(key);
            }
            if matches!(key, Key::Return | Key::KP_Enter)
                && let Some(app) = weak.upgrade()
            {
                app.search.held.set(false);
            }
        });
        window.add_controller(keys);
        let weak = Rc::downgrade(self);
        self.search.field.connect_activate(move |_| {
            if let Some(app) = weak.upgrade()
                && !app.search.held.replace(true)
            {
                let stamp = app.data.borrow().palette().map(Palette::stamp);
                if let Some(s) = stamp {
                    app.search_event(PaletteInput::Key(s, Nav::Confirm));
                }
            }
        });
        Ok(())
    }

    /// <summary>保留畫面版次，已拆下的原生按鈕不能觸發新一輪結果。</summary>
    fn search_event(self: &Rc<Self>, event: PaletteInput) {
        if !self.alive.get() || self.updating.get() || self.search.updating.get() {
            return;
        }
        if self.search.composing.get() && !matches!(event, PaletteInput::Key(_, Nav::Cancel)) {
            return;
        }
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if matches!(event, PaletteInput::Open) {
            if self.data.borrow_mut().open_palette().is_err() {
                return;
            }
            self.search
                .origin
                .replace(GtkWindowExt::focus(&window).map(|w| w.downgrade()));
            self.search.held.set(false);
            self.search.stack.set_visible_child_name("commands");
        } else {
            let action = self.data.borrow_mut().palette_input(event);
            if self.data.borrow().palette().is_none() {
                self.search.composing.set(false);
                self.search.stack.set_visible_child_name("content");
                if let Some(origin) = self
                    .search
                    .origin
                    .take()
                    .and_then(|w| w.upgrade())
                    .filter(|w| w.is_sensitive() && w.is_visible())
                {
                    origin.grab_focus();
                } else {
                    self.field.grab_focus();
                }
                if let Some(action) = action {
                    self.command(action);
                }
                return;
            }
        }
        self.draw_commands();
    }

    /// <summary>只更換結果列，原生搜尋框保留輸入及游標。更新期間不接收同步回填的訊號。</summary>
    fn draw_commands(self: &Rc<Self>) {
        let search = &self.search;
        search.updating.set(true);
        let (stamp, path, query, status, previous, next, items) = {
            let data = self.data.borrow();
            let Some(p) = data.palette() else {
                search.updating.set(false);
                return;
            };
            (
                p.stamp(),
                p.path().items,
                p.spec().query.to_owned(),
                p.status(),
                p.range().start > 0,
                p.range().end < p.spec().matched_count,
                p.rows()
                    .map(|r| (r.id, r.caption(), r.active, r.disabled))
                    .collect::<Vec<_>>(),
            )
        };
        if search.field.text().as_str() != query {
            search.field.set_text(&query);
            search.field.set_position(-1);
        }
        while let Some(widget) = search.rows.first_child() {
            search.rows.remove(&widget);
        }
        let add = |title: &str, key: Nav, active: bool, enabled: bool| {
            let b = gtk4::Button::with_label(title);
            b.set_sensitive(enabled);
            if active {
                b.add_css_class("suggested-action");
            }
            let weak = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(app) = weak.upgrade()
                    && app
                        .data
                        .borrow()
                        .palette()
                        .is_some_and(|p| p.stamp() == stamp)
                {
                    app.search_event(PaletteInput::Key(stamp, key));
                }
            });
            b
        };
        let header = Container::new(Orientation::Horizontal, 8);
        if path.len() > 1 {
            header.append(&add(path[0], Nav::Root, false, true));
            header.append(&Label::new(Some("›")));
        }
        let group = Label::new(path.last().copied());
        group.set_hexpand(true);
        group.set_xalign(0.);
        header.append(&group);
        header.append(&add("關閉  Esc", Nav::Cancel, false, true));
        search.rows.append(&header);
        search.rows.append(&Label::new(Some(&status)));
        for (id, caption, active, disabled) in items {
            search
                .rows
                .append(&add(&caption, Nav::Pick(id), active, !disabled));
        }
        let footer = Container::new(Orientation::Horizontal, 8);
        footer.append(&add("上一頁", Nav::PagePrevious, false, previous));
        footer.append(&add("下一頁", Nav::PageNext, false, next));
        footer.append(&Label::new(Some("↑ ↓ 選擇   Enter 執行")));
        search.rows.append(&footer);
        search.updating.set(false);
        search.field.grab_focus_without_selecting();
    }

    /// <summary>驗證啟動按鈕、原生文字變更及送出訊號。其餘導覽走同一命令入口。</summary>
    pub(super) fn walk_commands(self: &Rc<Self>) -> bool {
        let event = self.search.walk.borrow_mut().step(&self.data.borrow());
        match event {
            None => return false,
            Some(PaletteInput::Open) => self.search.launch.emit_clicked(),
            Some(PaletteInput::Edit(_, text)) => self.search.field.set_text(&text),
            Some(PaletteInput::Key(_, Nav::Confirm)) => self.search.field.emit_activate(),
            Some(event) => self.search_event(event),
        }
        true
    }
}
