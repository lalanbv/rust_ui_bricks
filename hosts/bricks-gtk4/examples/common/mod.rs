mod detail;
mod palette;
mod settings;
use bricks_components::apps::{FIELD_STATION, FIELD_WORKSPACE_NAME};
use bricks_gtk4::dialog::{ConfirmSpec, DialogHost};
use bricks_gtk4::{EntryEvent, EntryWatch, Sheet, button, entry};
use bricks_workbench::{
    Action, DesktopWindow, NativeResult, Prompt, PromptTarget, Screen, WindowLease, WindowRemoval,
    Workbench,
};
use gtk4::{
    Application, ApplicationWindow, Box as Container, Entry, Label, Orientation, ScrolledWindow,
    Widget, Window, glib, prelude::*,
};
use settings::{Area, Settings};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

struct App {
    search: palette::Search,
    rows: detail::Rows,
    page_size: RefCell<Option<gtk4::SpinButton>>,
    window: glib::WeakRef<ApplicationWindow>,
    data: RefCell<Workbench>,
    dialogs: Rc<DialogHost>,
    field: Entry,
    station_field: Option<Entry>,
    body: Container,
    groups: Container,
    layout: Option<Settings>,
    static_parts: Vec<Widget>,
    sheet: RefCell<Option<Sheet>>,
    style_lease: RefCell<Option<WindowLease>>,
    watches: RefCell<Vec<EntryWatch>>,
    updating: Cell<bool>,
    refresh_pending: Cell<bool>,
    alive: Cell<bool>,
    buttons: RefCell<Vec<(Action, Widget)>>,
    mounted: RefCell<Rc<()>>,
}

/// <summary>每個可見文字節點明確加入品牌範圍。</summary>
fn label(text: &str) -> Label {
    let label = Label::new(Some(text));
    label.add_css_class("bricks-label");
    label.set_xalign(0.);
    label.set_wrap(true);
    label
}

impl App {
    /// <summary>回傳原生控制項的獨立參考，在發出訊號前先結束集合借用。</summary>
    fn control(&self, action: Action) -> Option<Widget> {
        self.buttons
            .borrow()
            .iter()
            .find(|(a, _)| *a == action)
            .map(|(_, b)| b.clone())
    }

    /// <summary>測試實際的原生切換、核取與點擊訊號，不直接修改應用狀態。</summary>
    fn trigger(&self, action: Action) {
        if let Some(widget) = self.control(action)
            && widget.is_sensitive()
        {
            if let Some(switch) = widget.downcast_ref::<gtk4::Switch>() {
                switch.set_active(!switch.is_active());
            } else if let Some(check) = widget.downcast_ref::<gtk4::CheckButton>() {
                check.set_active(!check.is_active());
            } else if let Some(button) = widget.downcast_ref::<gtk4::Button>() {
                button.emit_clicked();
            }
        }
    }

    /// <summary>由原生預編輯控制儲存資格，欄位間焦點切換時忽略遲到的結束訊號。</summary>
    fn watch(
        self: &Rc<Self>,
        field: &Entry,
        station: bool,
        lease: WindowLease,
    ) -> Result<(), bricks_tokens::BricksError> {
        let weak = Rc::downgrade(self);
        let key = if station {
            FIELD_STATION
        } else {
            FIELD_WORKSPACE_NAME
        };
        let watch = EntryWatch::attach(field, move |entry, event| {
            let _keep = &lease;
            let Some(app) = weak.upgrade() else {
                return;
            };
            if !app.alive.get() || app.updating.get() {
                return;
            }
            {
                let mut data = app.data.borrow_mut();
                let deliver = match event {
                    EntryEvent::Composing => {
                        data.settings.form.set_composing(Some(key));
                        false
                    }
                    EntryEvent::Finished { edited } => {
                        if !data.settings.form.finish_composing(key) {
                            return;
                        }
                        edited
                    }
                    EntryEvent::Changed => true,
                };
                if deliver {
                    if station {
                        data.search_station(&entry.text());
                    } else {
                        data.edit(&entry.text());
                    }
                }
            }
            app.defer_refresh();
        })?;
        self.watches.borrow_mut().push(watch);
        Ok(())
    }

    /// <summary>先讓原生編輯器結束文字和游標更新，下一個主迴圈才重建按鈕及樣式。合併同輪通知。</summary>
    fn defer_refresh(self: &Rc<Self>) {
        if self.refresh_pending.replace(true) {
            return;
        }
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            if let Some(app) = weak.upgrade()
                && app.alive.get()
                && app.refresh_pending.replace(false)
            {
                app.refresh();
            }
        });
    }

    /// <summary>先解除狀態借用再修改控制項，忽略同步回填和舊視窗訊號。</summary>
    fn command(self: &Rc<Self>, action: Action) {
        if !self.alive.get() || self.updating.get() || !self.data.borrow().enabled(action) {
            return;
        }
        let visual = matches!(
            action,
            Action::Mode
                | Action::Brand(_)
                | Action::Surface(_)
                | Action::Density(_)
                | Action::Radius(_)
        ) || (matches!(action, Action::Reply(_, true))
            && self.station_field.is_some());
        if visual {
            if !self.change_visual(action) {
                return;
            }
        } else {
            self.data.borrow_mut().dispatch(action);
        }
        let prompt = self.data.borrow().prompt.clone();
        if let Some(prompt) = prompt {
            self.dialog(prompt);
        } else {
            self.refresh();
            if self.data.borrow().error || action == Action::ResetSearch {
                self.field.grab_focus();
            }
        }
    }

    /// <summary>凍結所有存活目標的樣式通知。候選全部裝妥且模型完成提交後，才允許檢視新版。</summary>
    fn change_visual(&self, action: Action) -> bool {
        self.updating.set(true);
        let mut installed = self.sheet.take();
        let targets = installed.as_ref().map(Sheet::targets).unwrap_or_default();
        let guards: Vec<_> = targets.iter().map(|w| w.freeze_notify()).collect();
        let result = Workbench::dispatch_native(
            &self.data,
            action,
            |theme| Sheet::prepare(&self.body.display(), theme, None),
            |sheet| {
                sheet.install(&targets, &mut installed)?;
                if !installed.as_ref().is_some_and(Sheet::healthy) {
                    return Err(bricks_tokens::BricksError::host_failure(
                        "gtk4.deferred_css",
                    ));
                }
                Ok(())
            },
        );
        if let NativeResult::Isolated(error) = result {
            drop(installed);
            self.isolate(error);
        } else if self.alive.get() {
            self.sheet.replace(installed);
        }
        drop(guards);
        self.updating.set(false);
        self.alive.get()
    }

    /// <summary>原生和模型不能確認一致時，撤銷輸入並關閉這一扇視窗。其餘視窗不受影響。</summary>
    fn isolate(&self, error: bricks_tokens::BricksError) {
        self.data.borrow_mut().stop_input();
        if self.alive.replace(false) {
            eprintln!("原生樣式無法復原 {}", error.code);
            if let Some(window) = self.window.upgrade() {
                window.close();
            }
        }
    }

    /// <summary>保留原生編輯器與游標，更新命令群組時按業務鍵恢復焦點。</summary>
    fn refresh(self: &Rc<Self>) {
        // 編輯後排隊的重繪可能在模態視窗開啟後到達。背景此時不能拆除原焦點，
        // 否則 GTK 會把它自動移到容器，讓回覆誤判為使用者主動轉移。
        if self.data.borrow().overlay_open() || self.updating.replace(true) {
            return;
        }
        self.refresh_pending.set(false);
        let (text, message, theme, grid) = {
            let data = self.data.borrow();
            (
                data.text().to_owned(),
                data.notice.clone(),
                data.theme().clone(),
                data.records.view_mode == bricks_components::apps::RecordViewMode::CardGrid,
            )
        };
        let composing = self.data.borrow().settings.form.is_composing();
        if !composing && self.field.text().as_str() != text {
            self.field.set_text(&text);
        }
        if !composing && let Some(entry) = &self.station_field {
            let query = self.data.borrow().station_query().to_owned();
            if entry.text().as_str() != query {
                entry.set_text(&query);
            }
        }
        // 暫時父視窗失去系統鍵盤焦點時，has_focus 會是 false，但根視窗仍持有目前控制項。
        let previous = self
            .window
            .upgrade()
            .and_then(|root| GtkWindowExt::focus(&root));
        let restore_page = self.page_size.take().is_some_and(|spin| {
            previous
                .as_ref()
                .is_some_and(|w| w == spin.upcast_ref::<Widget>() || w.is_ancestor(&spin))
        });
        let focus = self
            .buttons
            .borrow()
            .iter()
            .find(|(_, b)| previous.as_ref() == Some(b))
            .map(|(a, _)| *a);
        // 先令舊回呼失效，再卸下原生控制項，避免過期的切換影響新一頁。
        self.mounted.replace(Rc::new(()));
        self.buttons.borrow_mut().clear();
        self.rows.buttons.borrow_mut().clear();
        while let Some(child) = self.groups.first_child() {
            self.groups.remove(&child);
        }
        let mut parts = self.static_parts.clone();
        if !message.is_empty() {
            let status = label(&message);
            self.groups.append(&status);
            parts.push(status.upcast());
        }
        if self.data.borrow().screen == Screen::Records {
            let summary = self.data.borrow().records.summary();
            self.groups
                .append(&bricks_gtk4::record_summary(summary, &mut parts));
            let page = self.data.borrow().page_size_control();
            let row = Container::new(Orientation::Horizontal, 10);
            let title = label(page.spec().label);
            let lifetime = Rc::downgrade(&self.mounted.borrow());
            let weak = Rc::downgrade(self);
            let spin = bricks_gtk4::number_stepper(page.spec(), move |change| {
                if lifetime.upgrade().is_some()
                    && let Some(app) = weak.upgrade()
                    && let Some(action) = page.accept(change)
                {
                    app.command(action);
                }
            });
            title.set_mnemonic_widget(Some(&spin));
            row.append(&title);
            row.append(&spin);
            self.groups.append(&row);
            parts.push(title.upcast());
            parts.push(spin.clone().upcast());
            self.page_size.replace(Some(spin));
        }
        let mut preview = String::new();
        let groups = if let Some(layout) = &self.layout {
            let mut page = self.data.borrow().settings_page();
            preview = std::mem::take(&mut page.preview);
            Vec::from(layout.update(page, &mut parts))
        } else {
            self.data
                .borrow()
                .groups()
                .into_iter()
                .map(|g| (g, &self.groups, Area::Records))
                .collect()
        };
        for (group, parent, area) in groups {
            let card = Container::new(
                if area == Area::Actions {
                    Orientation::Horizontal
                } else {
                    Orientation::Vertical
                },
                8,
            );
            if matches!(area, Area::Records | Area::Brands | Area::Materials) {
                card.add_css_class("bricks-card");
            }
            let header = label(&group.title);
            let heading = Container::new(Orientation::Horizontal, 6);
            header.set_hexpand(true);
            if matches!(area, Area::Brands | Area::Materials) {
                header.add_css_class("title-3");
            }
            heading.append(&header);
            card.append(&heading);
            parts.push(header.upcast());
            if group.filters() {
                let data = self.data.borrow();
                let counts = data.records.scope_counts();
                let expanded = data.filter_panel().expanded;
                if expanded || counts.hidden > 0 {
                    card.append(&bricks_gtk4::filter_details(counts, expanded, &mut parts));
                }
            }
            let flow = gtk4::FlowBox::new();
            flow.set_selection_mode(gtk4::SelectionMode::None);
            flow.set_min_children_per_line(1);
            flow.set_row_spacing(6);
            flow.set_column_spacing(6);
            match area {
                Area::Stations => flow.set_max_children_per_line(1),
                Area::Brands | Area::Materials | Area::Geometry => {
                    flow.set_homogeneous(true);
                    flow.set_max_children_per_line(if area == Area::Materials { 4 } else { 3 });
                }
                _ => {}
            }
            if matches!(
                group.controls.first().map(|c| { c.action }),
                Some(Action::Toggle(..))
            ) {
                flow.set_max_children_per_line(if grid { 2 } else { 1 });
            }
            let count = group.header_count();
            let segmented = group.segmented();
            let table = gtk4::Grid::builder()
                .column_spacing(10)
                .row_spacing(7)
                .build();
            let strip = Container::new(Orientation::Horizontal, 0);
            strip.add_css_class("linked");
            let mut anchor: Option<gtk4::CheckButton> = None;
            let mut toggle_anchor: Option<gtk4::ToggleButton> = None;
            for (index, c) in group.controls.into_iter().enumerate() {
                let lifetime = Rc::downgrade(&self.mounted.borrow());
                let choice = c.choice(&self.data.borrow());
                if let Some(spec) = choice {
                    let intent = c.intent(&self.data.borrow());
                    let weak = Rc::downgrade(self);
                    if segmented || c.chip(&self.data.borrow()).is_some() {
                        let segment = gtk4::ToggleButton::with_label(spec.label);
                        if segmented {
                            segment.set_group(toggle_anchor.as_ref());
                        } else {
                            segment.add_css_class("bricks-chip");
                            segment.add_css_class(if spec.checked() {
                                "bricks-primary"
                            } else {
                                "bricks-secondary"
                            });
                        }
                        segment.set_sensitive(!spec.disabled);
                        segment.set_active(spec.checked());
                        if segmented && toggle_anchor.is_none() {
                            toggle_anchor = Some(segment.clone());
                        }
                        segment.connect_toggled(move |item| {
                            if lifetime.upgrade().is_some()
                                && let (Some(app), Some(intent)) = (weak.upgrade(), intent)
                                && item.is_active() == intent.change.desired
                                && app.alive.get()
                                && !app.updating.get()
                            {
                                let next = app.data.borrow().resolve_choice(intent);
                                if let Some(action) = next {
                                    app.command(action);
                                }
                            }
                        });
                        if segmented {
                            strip.append(&segment);
                        } else {
                            flow.insert(&segment, -1);
                        }
                        self.buttons
                            .borrow_mut()
                            .push((c.action, segment.clone().upcast()));
                        parts.push(segment.upcast());
                        continue;
                    }
                    let widget = bricks_gtk4::choice(spec, anchor.as_ref(), move |change| {
                        if lifetime.upgrade().is_none() {
                            return;
                        }
                        if let (Some(app), Some(intent)) = (weak.upgrade(), intent)
                            && app.alive.get()
                            && !app.updating.get()
                            && intent.change == change
                        {
                            let next = app.data.borrow().resolve_choice(intent);
                            if let Some(action) = next {
                                app.command(app.rows.extend(action));
                            }
                        }
                    });
                    if matches!(spec.kind, bricks_workbench::ChoiceKind::Radio { .. })
                        && anchor.is_none()
                    {
                        anchor = widget.input.clone().downcast::<gtk4::CheckButton>().ok();
                    }
                    let outer = if let Some(r) = c.row(&self.data.borrow()) {
                        self.row_widget(r, &widget.root, count > 0, &mut parts)
                    } else {
                        widget.root.clone()
                    };
                    if count > 0 {
                        let row = (index - count + 1) as i32;
                        table.attach(&outer, 0, row, 1, 1);
                        for (column, text) in c.cells.iter().enumerate() {
                            let cell = label(text);
                            table.attach(&cell, column as i32 + 1, row, 1, 1);
                            parts.push(cell.upcast());
                        }
                    } else if area == Area::Brands && c.action == Action::Mode {
                        heading.append(&outer);
                    } else {
                        flow.insert(&outer, -1);
                    }
                    if widget.input != widget.root {
                        parts.push(widget.input.clone());
                    }
                    self.buttons.borrow_mut().push((c.action, widget.input));
                    parts.push(widget.root);
                    continue;
                }
                let b = button(&c.label, c.variant, c.enabled);
                if let Some(ink) = c.swatch(theme.appearance.mode) {
                    settings::swatch(&b, &c.label, ink);
                }
                let weak = Rc::downgrade(self);
                let action = c.action;
                b.connect_clicked(move |_| {
                    if lifetime.upgrade().is_some()
                        && let Some(app) = weak.upgrade()
                    {
                        app.command(action);
                    }
                });
                if count > 0 {
                    b.set_width_request(i32::from(c.header_width()));
                    table.attach(&b, index as i32, 0, 1, 1);
                } else if area == Area::Actions {
                    card.append(&b);
                } else {
                    flow.insert(&b, -1);
                }
                self.buttons.borrow_mut().push((action, b.clone().upcast()));
                parts.push(b.upcast());
            }
            if count > 0 {
                card.append(
                    &ScrolledWindow::builder()
                        .child(&table)
                        .hscrollbar_policy(gtk4::PolicyType::Automatic)
                        .vscrollbar_policy(gtk4::PolicyType::Never)
                        .propagate_natural_height(true)
                        .build(),
                );
            } else if segmented {
                card.append(&strip);
            } else if area != Area::Actions {
                card.append(&flow);
            }
            if area == Area::Materials {
                let sample = label(&format!("預覽　{preview}"));
                sample.add_css_class("bricks-card");
                card.append(&sample);
                parts.push(sample.upcast());
            }
            parent.append(&card);
            parts.push(card.upcast());
        }
        // 樣式變更與通知期間不持有應用狀態的可變借用。
        let mut installed = self.sheet.take();
        let result = if let Some(sheet) = installed.as_mut() {
            sheet.rebind(&theme, None, &parts)
        } else {
            Sheet::prepare(&self.body.display(), &theme, None)
                .and_then(|candidate| candidate.install(&parts, &mut installed))
        };
        if let Err(error) = result {
            drop(installed);
            self.isolate(error);
            self.updating.set(false);
            return;
        }
        if !self.alive.get() {
            self.updating.set(false);
            return;
        }
        self.sheet.replace(installed);
        if restore_page && let Some(spin) = self.page_size.borrow().as_ref() {
            spin.grab_focus();
        }
        // 已選條件變更後動作的目標值會反向，仍以原條件找回焦點。移除標籤後回到面板。
        if let Some(action) = focus
            && let Some((_, b)) = self
                .buttons
                .borrow()
                .iter()
                .find(|(a, _)| match (action, *a) {
                    (
                        Action::Panel(_) | Action::RemoveFilter(..) | Action::ClearFilters,
                        Action::Panel(_),
                    ) => true,
                    (Action::Filter(old, _), Action::Filter(new, _)) => old == new,
                    _ => *a == action,
                })
        {
            b.grab_focus();
        }
        self.updating.set(false);
    }

    /// <summary>讀回原生根視窗的目前焦點。輸入元件可把焦點交給自己的文字子元件。</summary>
    fn restore_action(&self, target: PromptTarget, accepted: bool, probe: bool) {
        let widget = match target {
            PromptTarget::Control(id) if id.raw() == 40 => self.control(Action::Discard),
            PromptTarget::Control(id) if id.raw() == 57 => self.control(Action::Export),
            PromptTarget::Field => Some(self.field.clone().upcast()),
            _ => None,
        };
        let Some(widget) = widget.filter(|w| w.is_visible() && w.is_sensitive()) else {
            return;
        };
        if widget.grab_focus()
            && probe
            && let Some(window) = self.window.upgrade()
            && let Some(actual) = GtkWindowExt::focus(&window)
            && (actual == widget || actual.is_ancestor(&widget))
        {
            target.trace_probe("gtk4", accepted);
        }
    }

    /// <summary>模態視窗以來源為暫時父視窗，取消、退出鍵和關窗共用單一回覆。</summary>
    fn dialog(self: &Rc<Self>, prompt: Prompt) {
        let Some(parent) = self.window.upgrade() else {
            return;
        };
        let origin = GtkWindowExt::focus(&parent);
        let previous = origin.as_ref().map(|w| w.downgrade());
        let probe =
            std::env::args().any(|arg| arg == "--smoke") && self.data.borrow().test_output();
        let theme = self.data.borrow().theme().clone();
        let weak = Rc::downgrade(self);
        let view = bricks_tokens::OverlayId::try_from(prompt.id.raw()).and_then(|id| {
            self.dialogs.confirm(
                ConfirmSpec {
                    id,
                    scope: None,
                    title: prompt.title,
                    message: &prompt.message,
                    accept: prompt.accept,
                    trigger: origin.as_ref(),
                    fallback: Some(self.field.upcast_ref()),
                },
                &theme,
                move |accept| {
                    if let Some(app) = weak.upgrade() {
                        let current = app
                            .window
                            .upgrade()
                            .and_then(|root| GtkWindowExt::focus(&root));
                        let owned = current.is_none()
                            || current == previous.as_ref().and_then(|w| w.upgrade());
                        app.command(Action::Reply(prompt.id, accept));
                        // 命令區剛剛重建。原按鈕已卸載，重新解析業務鍵才能回到新的實體物件。
                        let target = app.data.borrow_mut().take_prompt_target(prompt.id, owned);
                        if let Some(target) = target
                            && app.alive.get()
                            && !app.data.borrow().error
                        {
                            app.restore_action(target, accept, probe);
                        }
                    }
                },
            )
        });
        let view = match view {
            Ok(view) => view,
            Err(error) => {
                // 原生建立失敗時解除業務模態，不執行匯出或還原。
                eprintln!("對話框建立失敗 {}", error.code);
                self.command(Action::Reply(prompt.id, false));
                return;
            }
        };
        let dialog = view.window;
        let cancel = view.cancel;
        let ok = view.accept;
        if probe {
            let cancel_draft = self.data.borrow().text() == "保留這份草稿";
            let hidden = self.data.borrow().records.scope_counts().hidden;
            let description = prompt.message.clone();
            let cancel = cancel.clone();
            dialog.add_tick_callback(move |_, _| {
                if cancel_draft {
                    cancel.emit_clicked();
                } else if hidden > 0 {
                    if hidden == 6 && description.contains("隱藏 6 筆") {
                        println!("條件外六筆確認通過");
                    }
                    cancel.emit_clicked();
                } else {
                    ok.emit_clicked();
                }
                glib::ControlFlow::Break
            });
        }
        if !probe {
            dialog.present();
            cancel.grab_focus();
        } else {
            show_probe(&dialog);
        }
    }
}

/// <summary>只對自動化視窗使用透明且不接收點擊的原生表面，避免取得使用者輸入。</summary>
fn show_probe(window: &impl IsA<Window>) {
    let window: &Window = window.as_ref();
    window.set_focusable(false);
    window.set_opacity(0.);
    window.set_visible(true);
    if let Some(surface) = window.surface() {
        surface.set_input_region(Some(&gtk4::cairo::Region::create()));
    }
}

/// <summary>開啟原生應用，獨立實例可驗證同時開窗與檔案衝突。</summary>
pub fn run(screen: Screen) -> Result<(), Box<dyn std::error::Error>> {
    let application = Application::builder()
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    let (mut host, model) = DesktopWindow::open(screen)?;
    let field_lease = host.track_subscription()?;
    let station_lease = if screen == Screen::Settings {
        Some(host.track_subscription()?)
    } else {
        None
    };
    let style_lease = host.track_resource()?;
    let search_lease = host.track_subscription()?;
    let data = RefCell::new(Some((
        model,
        field_lease,
        station_lease,
        style_lease,
        search_lease,
    )));
    let observed = Rc::new(RefCell::new(None));
    let native = observed.clone();
    let smoke = std::env::args().any(|arg| arg == "--smoke");
    application.connect_activate(move |application| {
        let Some((model, field_lease, station_lease, style_lease, search_lease)) = data.take()
        else {
            return;
        };
        let window = ApplicationWindow::builder()
            .application(application)
            .title(model.title())
            .default_width(760)
            .default_height(720)
            .build();
        native.replace(Some(window.downgrade()));
        let body = Container::new(Orientation::Vertical, 12);
        body.add_css_class("bricks-canvas");
        let inner = Container::new(Orientation::Vertical, 12);
        inner.set_margin_top(20);
        inner.set_margin_bottom(20);
        inner.set_margin_start(20);
        inner.set_margin_end(20);
        let title = label(model.title());
        title.add_css_class("title-1");
        let caption = label(model.field_label());
        let field = entry(model.text(), &caption);
        let groups = Container::new(Orientation::Vertical, 12);
        let header = Container::new(Orientation::Vertical, 6);
        let frame = Container::new(Orientation::Vertical, 0);
        frame.add_css_class("bricks-canvas");
        let mut static_parts = vec![
            body.clone().upcast(),
            frame.clone().upcast(),
            title.clone().upcast(),
            caption.clone().upcast(),
            field.clone().upcast(),
        ];
        let scroll = ScrolledWindow::builder()
            .child(&body)
            .vexpand(true)
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .build();
        let search = palette::Search::new(&window, &frame, &title, &header);
        let (layout, station_field) = if screen == Screen::Settings {
            header.set_margin_top(12);
            header.set_margin_start(20);
            header.set_margin_end(20);
            frame.append(&header);
            inner.append(&groups);
            let (layout, station) =
                Settings::mount(&header, &inner, &caption, &field, &mut static_parts);
            (Some(layout), Some(station))
        } else {
            inner.append(&header);
            inner.append(&caption);
            inner.append(&field);
            inner.append(&groups);
            (None, None)
        };
        body.append(&inner);
        frame.append(&scroll);
        let dialogs = match DialogHost::new(&window) {
            Ok(ready) => ready,
            Err(e) => {
                eprintln!("對話框初始化失敗 {}", e.code);
                window.destroy();
                return;
            }
        };
        let state = Rc::new(App {
            rows: Default::default(),
            page_size: Default::default(),
            search,
            dialogs,
            window: window.downgrade(),
            data: RefCell::new(model),
            field: field.clone(),
            station_field,
            body,
            groups,
            layout,
            static_parts,
            sheet: RefCell::new(None),
            style_lease: RefCell::new(Some(style_lease)),
            watches: RefCell::new(Vec::new()),
            updating: Cell::new(false),
            refresh_pending: Cell::new(false),
            alive: Cell::new(true),
            buttons: RefCell::new(Vec::new()),
            mounted: RefCell::new(Rc::new(())),
        });
        let result = state.watch(&field, false, field_lease).and_then(|()| {
            state.connect_search(&window, search_lease)?;
            if let Some(input) = &state.station_field {
                state.watch(
                    input,
                    true,
                    station_lease
                        .ok_or_else(|| bricks_tokens::BricksError::invalid("gtk4.station_lease"))?,
                )?;
            }
            Ok(())
        });
        if let Err(error) = result {
            eprintln!("無法連接原生輸入訊號 {}", error.code);
            window.destroy();
            return;
        }
        if let Some(input) = &state.station_field {
            let weak = Rc::downgrade(&state);
            let keys = gtk4::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, _| {
                use gtk4::gdk::Key;
                if let Some(app) = weak.upgrade()
                    && app.alive.get()
                    && !app.updating.get()
                    && !app.data.borrow().settings.form.is_composing()
                    && !app.data.borrow().station_query().is_empty()
                {
                    match key {
                        Key::Up | Key::Down => {
                            app.data.borrow_mut().move_station(key == Key::Down);
                        }
                        Key::Escape => {
                            app.command(Action::ResetStation);
                            return glib::Propagation::Stop;
                        }
                        _ => {
                            return glib::Propagation::Proceed;
                        }
                    }
                    app.refresh();
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            input.add_controller(keys);
            let weak = Rc::downgrade(&state);
            input.connect_activate(move |_| {
                if let Some(app) = weak.upgrade()
                    && app.alive.get()
                    && !app.updating.get()
                {
                    app.data.borrow_mut().confirm_station();
                    app.refresh();
                }
            });
        }
        state.refresh();
        if !state.alive.get() {
            window.destroy();
            return;
        }
        if smoke {
            let app = state.clone();
            let step = Cell::new(0);
            let table_step = Cell::new(9);
            let pages = RefCell::new(bricks_workbench::PageSizeWalk::default());
            let walk = Cell::new(false);
            window.add_tick_callback(move |window, _| {
                // 等待上一筆設定的原生通知與投影都完成，不能以排程先後假設已生效。
                if app.refresh_pending.get() {
                    return glib::ControlFlow::Continue;
                }
                if walk.get() {
                    if app.walk_commands() {
                        return glib::ControlFlow::Continue;
                    }
                    window.close();
                    return glib::ControlFlow::Break;
                }
                if app.walk_detail(window) {
                    return glib::ControlFlow::Continue;
                }
                step.set(step.get() + 1);
                if step.get() == 2 {
                    app.trigger(Action::Mode);
                    if app.station_field.is_some() {
                        app.trigger(Action::Radius(bricks_tokens::RadiusScale::Sharp));
                        app.trigger(Action::Density(bricks_tokens::Density::Compact));
                        let radius = app.control(Action::Radius(bricks_tokens::RadiusScale::Sharp));
                        let density = app.control(Action::Density(bricks_tokens::Density::Compact));
                        if radius
                            .and_then(|w| w.downcast::<gtk4::CheckButton>().ok())
                            .is_some_and(|b| b.is_active())
                            && density
                                .and_then(|w| w.downcast::<gtk4::CheckButton>().ok())
                                .is_some_and(|b| b.is_active())
                        {
                            println!("GTK4 兩組單選各自保留");
                        }
                    }
                    app.field.set_text("海");
                    if let Some(input) = &app.station_field {
                        input.set_text("港區");
                        app.data.borrow_mut().move_station(true);
                        input.emit_activate();
                    }
                }
                if step.get() == 3 && app.field.text().as_str() != app.data.borrow().text() {
                    eprintln!("編輯器與正式查詢不同步");
                    window.close();
                    return glib::ControlFlow::Break;
                }
                if step.get() == 3 {
                    println!(
                        "視窗換色與輸入 {:?} {} 樣式正常 {:?}",
                        app.data.borrow().theme().appearance.mode,
                        app.data.borrow().text(),
                        app.sheet.borrow().as_ref().map(Sheet::healthy)
                    );
                    if app.station_field.is_some() {
                        println!("取件站 {}", app.data.borrow().settings.draft.station_id);
                    } else {
                        app.field.set_text("");
                    }
                }
                let records = app.station_field.is_none();
                if records && step.get() == 5 {
                    app.field.set_text("沒有這筆印件");
                }
                if records && step.get() == 6 {
                    let before = app.data.borrow().records.summary();
                    app.trigger(Action::ResetSearch);
                    let after = app.data.borrow().records.summary();
                    if before.off_page == 5
                        && before.empty.is_some()
                        && before.progress.is_none()
                        && app.field.text().is_empty()
                        && after.badge.count == Some(5)
                        && after.progress.is_some_and(|p| p.percent == 100)
                    {
                        println!("空態清除後保留五筆");
                    }
                }
                if step.get() == 4 || (7..=9).contains(&step.get()) {
                    let action = app.data.borrow().smoke_action(if step.get() == 4 {
                        1
                    } else {
                        step.get() - 5
                    });
                    if let Some(action) = action {
                        if step.get() == 4 && app.station_field.is_none() {
                            let stale = app.control(Action::Toggle(2418, false));
                            app.trigger(Action::Toggle(2418, false));
                            if let Some(old) =
                                stale.and_then(|w| w.downcast::<gtk4::CheckButton>().ok())
                            {
                                old.set_active(false);
                                old.set_active(true);
                            }
                            if app
                                .control(Action::SelectPage)
                                .and_then(|w| w.downcast::<gtk4::CheckButton>().ok())
                                .is_some_and(|w| w.is_inconsistent())
                                && app.data.borrow().records.store.selected_count() == 1
                            {
                                println!("GTK4 部分選取與舊回呼隔離");
                            }
                        }
                        app.trigger(action);
                    }
                }
                if records
                    && step.get() >= 10
                    && app.data.borrow().prompt.is_none()
                    && table_step.get() <= 26
                {
                    let index = table_step.get();
                    if index == 17 {
                        // 原生增減訊號會同步重繪，觸發前先放下模型和控制項的借用。
                        let direction = pages.borrow_mut().step(&app.data.borrow(), "gtk4");
                        let spin = app.page_size.borrow().clone();
                        if let (Some(direction), Some(spin)) = (direction, spin) {
                            spin.grab_focus();
                            let forward = direction == bricks_workbench::NumberStep::Increment;
                            spin.spin(
                                if forward {
                                    gtk4::SpinType::StepForward
                                } else {
                                    gtk4::SpinType::StepBackward
                                },
                                1.,
                            );
                            // 再次改動已卸下的元件，不得操作新頁。
                            spin.set_value(1.);
                            return glib::ControlFlow::Continue;
                        }
                    }
                    // 第 24 輪由原生確認窗的取消訊號處理，等待對話框關閉後才前進。
                    let next = if index == 24 {
                        None
                    } else {
                        app.data.borrow_mut().choice_probe(index)
                    };
                    table_step.set(index + 1);
                    // 深色在第 2 輪已啟用，最後一輪只讀回驗證結果。
                    if index < 26
                        && let Some(action) = next
                    {
                        app.trigger(action);
                    }
                    return glib::ControlFlow::Continue;
                }
                if !records && step.get() >= 10 && app.data.borrow().test_output() {
                    if app.data.borrow().prompt.is_some() || app.dialogs.counts() != (0, 0, 0, 0) {
                        return glib::ControlFlow::Continue;
                    }
                    match step.get() {
                        10 => app.field.set_text("保留這份草稿"),
                        11 => {
                            app.trigger(Action::Discard);
                            if app.data.borrow().prompt.is_none()
                                || app.dialogs.counts() != (1, 1, 1, 5)
                            {
                                eprintln!("未建立還原確認視窗");
                                window.close();
                                return glib::ControlFlow::Break;
                            }
                        }
                        _ if app.data.borrow().text() == "保留這份草稿" => {
                            println!("GTK4 取消還原保留草稿");
                            app.field.set_text("將要還原");
                        }
                        _ if app.data.borrow().text() == "將要還原" => {
                            app.trigger(Action::Discard)
                        }
                        _ => {
                            if app.field.text().as_str() == "海"
                                && app.data.borrow().text() == "海"
                                && !app.data.borrow().settings.is_dirty()
                            {
                                println!("GTK4 確認還原已儲存設定且釋放對話框");
                            }
                            walk.set(true);
                        }
                    }
                    return glib::ControlFlow::Continue;
                }
                if step.get() >= 12 && app.data.borrow().prompt.is_none() {
                    walk.set(true);
                }
                glib::ControlFlow::Continue
            });
        }
        window.connect_close_request(move |_| {
            state.alive.set(false);
            if let Ok(mut model) = state.data.try_borrow_mut() {
                model.stop_input();
            }
            state.dialogs.shutdown();
            state.watches.borrow_mut().clear();
            state.sheet.take();
            state.style_lease.take();
            glib::Propagation::Proceed
        });
        if smoke {
            show_probe(&window);
        } else {
            window.present();
        }
    });
    let exit = application.run_with_args::<&str>(&[]);
    if exit != glib::ExitCode::SUCCESS {
        return Err("GTK4 事件迴圈失敗".into());
    }
    let weak = observed.take().ok_or("GTK4 視窗未建立")?;
    if !application.windows().is_empty() || weak.upgrade().is_some() {
        return Err("GTK4 視窗仍被持有".into());
    }
    host.confirm_removed(WindowRemoval::NativeDestroyed)?;
    host.finish(smoke)?;
    Ok(())
}
