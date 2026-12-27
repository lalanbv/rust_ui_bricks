//! 以原生堆疊顯示唯讀明細，離開後重新綁定背景按鈕，禁止重用舊控制項。
use super::*;
use bricks_workbench::{CopyResult, RecordWalk, RowEvent, RowIntent, RowKey};
use gtk4::gdk::{Key, ModifierType as Mod};

#[derive(Default)]
pub(super) struct Rows {
    pub(super) buttons: RefCell<Vec<(RowIntent, gtk4::Button)>>,
    actions: RefCell<Option<(gtk4::Button, gtk4::Button)>>,
    hint: RefCell<Option<bricks_gtk4::Tooltip>>,
    held: Cell<Option<Key>>,
    shift: Cell<bool>,
    step: Cell<u8>,
    hint_wait: Cell<u8>,
}

impl Rows {
    /// <summary>滑鼠核取也遵守目前的範圍修飾鍵。</summary>
    pub(super) fn extend(&self, action: Action) -> Action {
        if let Action::Toggle(key, _) = action {
            Action::Toggle(key, self.shift.get())
        } else {
            action
        }
    }
    /// <summary>按鍵放開後才接受下一次確認或核取。</summary>
    pub(super) fn release(&self, key: Key) {
        if self.held.get() == Some(key) {
            self.held.set(None);
        }
        if matches!(key, Key::Shift_L | Key::Shift_R) {
            self.shift.set(false);
        }
    }
    /// <summary>按編號重新取得原生查閱入口，不長期保存已拆除的列。</summary>
    fn find(&self, key: u32) -> Option<gtk4::Button> {
        self.buttons
            .borrow()
            .iter()
            .find(|(r, _)| r.key == key)
            .map(|(_, b)| b.clone())
    }
}

impl App {
    /// <summary>查閱入口與核取控制項分開設定敏感性，已取消印件仍能查閱。</summary>
    pub(super) fn row_widget(
        self: &Rc<Self>,
        r: RowIntent,
        choice: &Widget,
        table: bool,
        parts: &mut Vec<Widget>,
    ) -> Widget {
        let row = Container::new(
            if table {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            },
            6,
        );
        let view = gtk4::Button::with_label(&format!("明細 #{}", r.key));
        let weak = Rc::downgrade(self);
        let lifetime = Rc::downgrade(&self.mounted.borrow());
        view.connect_clicked(move |_| {
            if lifetime.upgrade().is_some()
                && let Some(app) = weak.upgrade()
            {
                app.row_event(RowEvent::Key(r, RowKey::Open));
            }
        });
        row.append(choice);
        row.append(&view);
        parts.push(view.clone().upcast());
        self.rows.buttons.borrow_mut().push((r, view));
        row.upcast()
    }

    /// <summary>先交還模型借用，才移動原生焦點、切換頁面或寫入剪貼簿。</summary>
    fn row_event(self: &Rc<Self>, op: RowEvent) {
        if !self.alive.get() || self.updating.get() {
            return;
        }
        let probe = self.data.borrow().test_output() && std::env::args().any(|a| a == "--smoke");
        let mut send = None;
        let result = self.data.borrow_mut().row_event(op, |code| {
            if probe {
                return RecordWalk::receive(code);
            }
            send = Some(code.to_owned());
            CopyResult::Submitted
        });
        let Some(mount) = result else {
            return;
        };
        if let Some(code) = send {
            self.field.clipboard().set_text(&code);
        }
        let detail = self.data.borrow().detail();
        let stack = &self.search.stack;
        if let Some(d) = detail {
            if let Some(page) = stack.child_by_name("detail") {
                if let Some(out) = page
                    .downcast_ref::<gtk4::Overlay>()
                    .and_then(|o| o.child())
                    .and_then(|p| p.last_child())
                    .and_then(|w| w.downcast::<Label>().ok())
                {
                    out.set_text(d.feedback());
                }
                if let Some((_, copy)) = self.rows.actions.borrow().as_ref() {
                    copy.set_label(d.copy_label());
                }
                return;
            }
            let panel = Container::new(Orientation::Vertical, 14);
            panel.set_margin_top(28);
            panel.set_margin_start(24);
            panel.set_margin_end(24);
            let title = label(d.info.row.title);
            title.add_css_class("title-1");
            panel.append(&label("印件明細"));
            panel.append(&title);
            for (name, value) in d.fields() {
                let field = label(&format!("{name}　{value}"));
                field.set_selectable(true);
                panel.append(&field);
            }
            let controls = Container::new(Orientation::Horizontal, 8);
            let close = gtk4::Button::with_label("關閉  Esc");
            let copy = gtk4::Button::with_label(d.copy_label());
            copy.add_css_class("suggested-action");
            for (b, event) in [
                (&close, RowEvent::Close(d.id)),
                (&copy, RowEvent::Copy(d.id)),
            ] {
                let weak = Rc::downgrade(self);
                b.connect_clicked(move |_| {
                    if let Some(app) = weak.upgrade() {
                        app.row_event(event);
                    }
                });
                controls.append(b);
            }
            panel.append(&controls);
            let inline = label("");
            panel.append(&inline);
            panel.append(&label(""));
            let overlay = gtk4::Overlay::new();
            overlay.set_child(Some(&panel));
            let hint = bricks_gtk4::Tooltip::attach(&overlay, &copy, &inline, d.copy_hint(), false);
            self.rows.hint.replace(Some(hint));
            stack.add_named(&overlay, Some("detail"));
            stack.set_visible_child_name("detail");
            close.grab_focus();
            self.rows.actions.replace(Some((close, copy)));
            return;
        }
        if let Some(page) = stack.child_by_name("detail") {
            stack.set_visible_child_name("content");
            self.rows.hint.take();
            stack.remove(&page);
            self.rows.actions.take();
        }
        self.refresh();
        let next = self.data.borrow().focused_row(mount);
        if let Some(r) = next
            && let Some(button) = self.rows.find(r.key)
        {
            button.grab_focus();
        }
    }

    /// <summary>在真正列焦點才攔截全選。輸入法和文字編輯器保留自身的按鍵。</summary>
    pub(super) fn row_key(self: &Rc<Self>, key: Key, mods: Mod) -> bool {
        self.rows
            .shift
            .set(mods.contains(Mod::SHIFT_MASK) || matches!(key, Key::Shift_L | Key::Shift_R));
        if self.updating.get() || self.data.borrow().settings.form.is_composing() {
            return false;
        }
        let detail = self.data.borrow().detail();
        if let Some(d) = detail {
            if key == Key::Escape {
                if self.rows.held.replace(Some(key)) == Some(key)
                    || self
                        .rows
                        .hint
                        .borrow()
                        .as_ref()
                        .is_some_and(|hint| hint.dismiss(false))
                {
                    return true;
                }
                self.row_event(RowEvent::Close(d.id));
                return true;
            }
            return self.rows.held.get() == Some(key);
        }
        if self.data.borrow().overlay_open() {
            return false;
        }
        let ctrl = mods.intersects(Mod::CONTROL_MASK | Mod::META_MASK | Mod::SUPER_MASK);
        let shift = mods.contains(Mod::SHIFT_MASK);
        if mods.contains(Mod::ALT_MASK) {
            return false;
        }
        if self.station_field.is_some() {
            if ctrl && key == Key::s && !shift {
                self.command(Action::Save);
                return true;
            }
            return false;
        }
        let Some(focus) = self.window.upgrade().and_then(|w| GtkWindowExt::focus(&w)) else {
            return false;
        };
        if focus == self.field || focus.is_ancestor(&self.field) {
            if key == Key::Escape && !self.field.text().is_empty() {
                self.command(Action::ResetSearch);
                return true;
            }
            return false;
        }
        if key == Key::slash && !ctrl && !shift {
            self.field.grab_focus();
            self.field.select_region(0, -1);
            return true;
        }
        let row = self
            .rows
            .buttons
            .borrow()
            .iter()
            .find(|(r, b)| {
                *b == focus || self.control(Action::Toggle(r.key, false)).as_ref() == Some(&focus)
            })
            .map(|(r, _)| *r);
        let Some(r) = row else {
            return false;
        };
        let op = match key {
            Key::a if ctrl && !shift => RowKey::All,
            _ if ctrl => return false,
            Key::Up => RowKey::Up(shift),
            Key::Down => RowKey::Down(shift),
            Key::Return | Key::KP_Enter => RowKey::Open,
            Key::space => RowKey::Toggle(shift),
            Key::Escape => RowKey::Reset,
            _ => return false,
        };
        if !matches!(op, RowKey::Up(false) | RowKey::Down(false))
            && self.rows.held.replace(Some(key)) == Some(key)
        {
            return true;
        }
        self.row_event(RowEvent::Key(r, op));
        true
    }

    /// <summary>實際點擊取消列和複製按鈕，讀回原生標籤與焦點，並嘗試重播拆下的按鈕。</summary>
    pub(super) fn walk_detail(self: &Rc<Self>, w: &ApplicationWindow) -> bool {
        let step = self.rows.step.get();
        if self.station_field.is_some() || step > 3 || !self.data.borrow().test_output() {
            return false;
        }
        self.rows.step.set(step + 1);
        if step == 0 {
            if let Some(b) = self.rows.find(2414) {
                b.emit_clicked();
            }
        } else if step == 1 {
            let actions = self.rows.actions.borrow().clone();
            if let Some((close, copy)) = actions
                && GtkWindowExt::focus(w).as_ref() == Some(close.upcast_ref())
            {
                copy.grab_focus();
            }
        } else if step == 2 {
            // 原生佈局可能晚於鍵盤焦點。只允許有限次重讀，不以等待時間直接判定呈現成功。
            let ready = self.rows.hint.borrow().as_ref().is_some_and(|hint| {
                matches!(hint.refresh(), bricks_components::TooltipPlan::Floating(_))
                    && hint.presented()
            });
            if !ready {
                let wait = self.rows.hint_wait.get();
                if wait < 8 {
                    self.rows.hint_wait.set(wait + 1);
                    self.rows.step.set(step);
                } else {
                    eprintln!("GTK4 複製按鈕提示未能核對位置，停止明細演練");
                    w.close();
                }
                return true;
            }
            let actions = self.rows.actions.borrow().clone();
            if let Some((_, copy)) = actions
                && self.row_key(Key::Escape, Mod::empty())
                && self.row_key(Key::Escape, Mod::empty())
                && self.data.borrow().detail().is_some()
                && self.rows.hint.borrow().as_ref().is_some_and(|hint| {
                    hint.refresh() == bricks_components::TooltipPlan::Hidden && !hint.presented()
                })
                && GtkWindowExt::focus(w).as_ref() == Some(copy.upcast_ref())
            {
                self.rows.release(Key::Escape);
                println!("工具提示 gtk4 複製按鈕提示位置核對通過，退出後明細保留");
                copy.emit_clicked();
            }
        } else {
            let actions = self.rows.actions.borrow().clone();
            if let Some((close, copy)) = actions
                && copy.label().as_deref() == Some("已複製編號")
                && let Some(old) = self.rows.find(2414)
            {
                close.emit_clicked();
                old.emit_clicked();
                copy.emit_clicked();
                if self.data.borrow().detail().is_none()
                    && self.data.borrow().records.store.selected_count() == 0
                    && let Some(b) = self.rows.find(2414)
                    && GtkWindowExt::focus(w).as_ref() == Some(b.upcast_ref())
                {
                    println!("紀錄明細 gtk4 PK-2414 停用列查閱、隔離複製與復焦通過");
                }
            }
        }
        true
    }
}
