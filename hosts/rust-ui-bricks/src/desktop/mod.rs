//! 桌面範例的視窗邊界，資料與文字只在事件回合結束後寫回。
mod records;
use crate::{ListRow, skin::Palette as RowPalette};
mod settings;
pub use bricks_workbench::PreviewDirectory;
pub use records::{RecordBrowser, run_records};
pub use settings::SettingsCenter;
mod detail;
mod palette;
use bricks_components::apps::RecordViewMode;
use bricks_egui::{BricksUi, color};
use bricks_tokens::MountId;
use bricks_workbench::{
    Action, DesktopWindow, PromptId, PromptTarget, Screen, WindowRemoval, Workbench,
};
use bricks_workbench::{CopyResult, RecordWalk, RowEvent};
use bricks_workbench::{Palette, PaletteInput, PaletteWalk};
use egui::{Context, Frame, Id, Key, Modifiers};

pub struct App {
    data: Workbench,
    settings_grid: bricks_behavior::ResponsiveGrid,
    lookup: settings::Lookup,
    embedded: bool,
    record_palette: Option<RowPalette>,
    go_back: bool,
    buffer: String,
    composition: bricks_egui::Composition,
    field: MountId,
    station_field: MountId,
    station_buffer: String,
    return_focus: Option<Id>,
    handoff: Option<(PromptId, bool)>,
    smoke: bool,
    frames: u32,
    focus_wait: Option<std::time::Instant>,
    search: palette::Search,
    walk: PaletteWalk,
    rows: detail::Rows,
    page_walk: bricks_workbench::PageSizeWalk,
    page_field: Option<Id>,
}

/// <summary>優先採用使用者指定的中文字型，再嘗試平台本機字型，避免隨套件散布。</summary>
pub fn fonts(ctx: &Context) {
    // macOS 的黑體未收錄 U+30FB「・」。以系統日文字型補缺，不改寫搜尋值或匯出內容。
    crate::skin::fonts(ctx);
}

impl eframe::App for App {
    /// <summary>桌面與測試共用同一套編輯器、輸入分派及業務回填。</summary>
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.draw(ctx);
    }
}

#[cfg(test)]
mod composition_tests;
#[cfg(test)]
mod layout_tests;

impl App {
    /// <summary>以正式值初始化兩個編輯緩衝區。冒煙驗證需由呼叫端明確啟用。</summary>
    pub fn new(data: Workbench, smoke: bool) -> Result<Self, bricks_tokens::BricksError> {
        Ok(Self {
            field: MountId::try_from(1)?,
            station_field: MountId::try_from(2)?,
            station_buffer: data.station_query().into(),
            buffer: data.text().into(),
            composition: Default::default(),
            data,
            settings_grid: Default::default(),
            lookup: Default::default(),
            embedded: false,
            record_palette: None,
            go_back: false,
            return_focus: None,
            handoff: None,
            smoke,
            frames: 0,
            focus_wait: None,
            search: Default::default(),
            walk: Default::default(),
            rows: Default::default(),
            page_walk: Default::default(),
            page_field: None,
        })
    }

    /// <summary>確認本輪事件已處理完畢才離開。避免同一幀開啟的面板或仍有候選字的欄位留在隱藏頁。</summary>
    fn show_embedded(&mut self, ctx: &Context) -> bool {
        self.go_back = false;
        self.draw(ctx);
        self.go_back && !self.data.overlay_open() && !self.data.settings.form.is_composing()
    }

    /// <summary>在一輪中只讀同一發布，再交付一個命令，避開重排造成的重複提交。</summary>
    pub fn draw(&mut self, ctx: &Context) {
        if ctx.input(|i| i.viewport().close_requested()) {
            self.data.stop_input();
            return;
        }
        if !self.data.accepts_input() {
            return;
        }
        let before = ctx.memory(|m| m.focused());
        let mut row_event = None;
        let mut glass_edit = None;
        self.rows.focused = None;
        let mut open = !self.data.overlay_open()
            && !self.data.settings.form.is_composing()
            && palette::Search::shortcut(ctx);
        // 只在隔離目錄的桌面驗證注入兩次按鍵。由真正的數字編輯器處理，不能直接指定頁長。
        let probe = if self.smoke && self.frames == 16 && !ctx.will_discard() {
            self.page_walk.step(&self.data, "egui")
        } else {
            None
        };
        if let (Some(direction), Some(id)) = (probe, self.page_field) {
            ctx.memory_mut(|m| m.request_focus(id));
            let key = if direction == bricks_workbench::NumberStep::Increment {
                Key::ArrowUp
            } else {
                Key::ArrowDown
            };
            ctx.input_mut(|input| {
                for pressed in [true, false] {
                    input.events.push(egui::Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    });
                }
            });
        }
        let mut command;
        let pending_choice;
        let focus_radio;
        let trigger;
        let field_response;
        let mut station_response = None;
        let mut record_station = None;
        let mut refinement = None;
        let mut station_editing = false;
        let mut station_preedit = false;
        let changed;
        // 同一視窗內的兩個頁面均有第一個編輯欄，分開命名可防止游標、復原和組字資料跨頁。
        let key = if self.embedded && self.data.screen == Screen::Records {
            "records-embedded"
        } else {
            "workbench"
        };
        let view = BricksUi::new(self.data.theme(), Id::new(key), None);
        let main_id = view.field_id(self.field);
        let station_id = view.field_id(self.station_field);
        let lookup_id = Id::new("settings-lookup");
        let fields = [
            (main_id, self.buffer.as_str()),
            (station_id, self.station_buffer.as_str()),
            (lookup_id, self.lookup.query.as_str()),
        ];
        let editable = if self.data.screen == Screen::Settings {
            &fields[..]
        } else {
            &fields[..1]
        };
        let ime = !self.data.overlay_open() && self.composition.begin(ctx, editable);
        if self.data.screen == Screen::Settings {
            // 兩個入口只共用這一份繪製。編輯、驗證、組字、對話框與寫入仍統一交給同一回合處理。
            let result = settings::draw(
                ctx,
                &mut self.settings_grid,
                settings::Page {
                    lookup: &mut self.lookup,
                    lookup_id,
                    data: &self.data,
                    view: &view,
                    embedded: self.embedded,
                    composition: &mut self.composition,
                    name: &mut self.buffer,
                    station: &mut self.station_buffer,
                    main_id,
                    station_id,
                    return_focus: &mut self.return_focus,
                },
            );
            command = result.command;
            glass_edit = result.glass;
            trigger = result.trigger;
            pending_choice = result.choice;
            focus_radio = result.focus;
            changed = result.field.as_ref().is_some_and(egui::Response::changed);
            field_response = result.field.or(result.lookup);
            station_response = result.station;
            open |= result.commands;
            self.go_back = result.back;
        } else {
            let result = records::draw(
                ctx,
                records::Page {
                    data: &self.data,
                    view: &view,
                    embedded: self.embedded,
                    palette: self.record_palette,
                    groups: &self.data.groups(),
                    main_id,
                    buffer: &mut self.buffer,
                    composition: &mut self.composition,
                    rows: &mut self.rows,
                    page_field: &mut self.page_field,
                    return_focus: &mut self.return_focus,
                },
            );
            command = result.command;
            trigger = result.trigger;
            pending_choice = result.choice;
            focus_radio = result.focus;
            row_event = result.row;
            station_editing = result.station_focus;
            station_preedit = result.station_composing;
            record_station = result.station;
            refinement = result.refinement;
            field_response = result.field;
            changed = field_response.as_ref().is_some_and(egui::Response::changed);
            open |= result.commands;
            self.go_back = result.back;
        }
        let mut event = None;
        if let Some(d) = self.data.detail() {
            row_event = detail::modal(&mut self.rows, ctx, &view, d);
        } else if let Some(panel) = self.data.palette() {
            event = self.search.draw(ctx, &view, panel);
        } else if let Some(prompt) = &self.data.prompt {
            if let Some(accepted) = view.confirm(
                ctx,
                Id::new(prompt.id.raw()),
                prompt.title,
                &prompt.message,
                prompt.accept,
            ) {
                command = Some(Action::Reply(prompt.id, accepted));
            }
        } else if let Some(field) = &field_response {
            let owner = self.composition.check_focus(ctx);
            let composing = owner.is_some() || station_preedit;
            let station_focused = station_response
                .as_ref()
                .is_some_and(|r| r.has_focus() || r.lost_focus());
            // 正式文字可能與下一段預編輯同批送達。只在正式緩衝區有變化時寫回，之後再鎖住新一段組字。
            if field.id == main_id
                && self.buffer != self.data.text()
                && (changed || ime || field.lost_focus())
            {
                self.data.edit(&self.buffer);
            }
            if self.station_buffer != self.data.station_query()
                && station_response
                    .as_ref()
                    .is_some_and(|r| r.changed() || r.lost_focus() || (r.has_focus() && ime))
            {
                self.data.settings.form.set_composing(None);
                self.data.search_station(&self.station_buffer);
                ctx.request_repaint();
            }
            // 站點草稿與主搜尋使用不同編輯器。正式輸入先交付，預編輯鎖只影響尚未確認的文字。
            if let Some(event) = record_station {
                self.data.settings.form.set_composing(None);
                let _result = self.data.record_station_event(event);
                ctx.request_repaint();
            }
            self.data.settings.form.set_composing(
                owner.or(station_preedit.then_some(station_id)).map(|id| {
                    if id == station_id {
                        bricks_components::apps::FIELD_STATION
                    } else {
                        bricks_components::apps::FIELD_WORKSPACE_NAME
                    }
                }),
            );
            if !ime && !composing && station_focused && self.data.settings.combobox.is_unresolved()
            {
                if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
                    self.data.move_station(true);
                } else if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
                    self.data.move_station(false);
                } else if ctx.input(|i| i.key_pressed(Key::Enter)) {
                    self.data.confirm_station();
                    self.station_buffer = self.data.station_query().into();
                } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    command = Some(Action::ResetStation);
                }
            }
            if !ime && !composing {
                if self.data.screen == Screen::Settings
                    && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S))
                {
                    command = Some(Action::Save);
                } else if self.data.screen == Screen::Records
                    && !station_editing
                    && (field.has_focus() || field.lost_focus())
                    && ctx.input(|i| i.key_pressed(Key::Escape))
                {
                    self.buffer.clear();
                    self.data.edit("");
                    field.request_focus();
                } else if self.data.screen == Screen::Records
                    && !station_editing
                    && !field.has_focus()
                    && ctx.input(|i| i.modifiers.is_none() && i.key_pressed(Key::Slash))
                {
                    field.request_focus();
                    field.scroll_to_me(None);
                    // 使用字元索引選取完整查詢，避免多位元組中文字被截斷。
                    if let Some(mut state) = egui::TextEdit::load_state(ctx, field.id) {
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(self.buffer.chars().count()),
                            )));
                        state.store(ctx, field.id);
                    }
                }
            }
        }
        // 完成原生面板及浮層繪製後再套用參數，同一幀的儲存命令會取得最新數值。
        if let Some(glass) = glass_edit
            && !self.data.overlay_open()
            && !self.data.settings.form.is_composing()
        {
            self.data.settings.preview_glass(glass);
        }
        if let Some(id) = focus_radio {
            self.return_focus = Some(id);
        }
        if let Some(change) = pending_choice {
            command = self.data.resolve_choice(change);
            if let Some(Action::Toggle(id, _)) = command {
                command = Some(Action::Toggle(id, ctx.input(|i| i.modifiers.shift)));
            }
        }
        // 關閉後的下一輪才有已啟用的背景控制項。若已有新輸入，放棄這次交接。
        if let Some((id, accepted)) = self.handoff.take() {
            let owned = command.is_none()
                && !changed
                && !ctx.input(|i| {
                    i.pointer.any_pressed() || i.keys_down.iter().any(|k| *k == Key::Tab)
                });
            if let Some(target) = self.data.take_prompt_target(id, owned) {
                let response = match target {
                    PromptTarget::Control(key) => {
                        trigger.as_ref().filter(|(k, _)| *k == key).map(|(_, r)| r)
                    }
                    PromptTarget::Field => field_response.as_ref(),
                };
                if let Some(response) = response.filter(|r| r.enabled()) {
                    response.request_focus();
                    response.scroll_to_me(None);
                    if self.smoke && ctx.memory(|m| m.focused() == Some(response.id)) {
                        target.trace_probe("egui", accepted);
                    }
                }
            }
        }
        if open && !self.data.settings.form.is_composing() {
            event = Some(PaletteInput::Open);
        }
        // macOS 可能先給出可排版、未聚焦的回合。隔離劇本只有在取得實際鍵盤焦點後才可消耗列步驟。
        if self.smoke
            && self.frames == 0
            && self.data.screen == Screen::Records
            && !ctx.input(|i| i.focused)
        {
            // 連續啟動兩個獨立視窗時，上一個程序可能仍在交還焦點。
            // 只在隔離驗證第一次發現未聚焦時向宿主請求一次，仍須等到真實焦點事件才可送鍵。
            let started = self.focus_wait.get_or_insert_with(|| {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                std::time::Instant::now()
            });
            if started.elapsed() >= std::time::Duration::from_secs(4) {
                eprintln!("egui 紀錄視窗等候鍵盤焦點逾時，未完成明細驗證");
                self.data.stop_input();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            }
            return;
        }
        if self.smoke && !ctx.will_discard() {
            row_event = self.rows.walk.step(&self.data, self.rows.focused, "egui");
            if matches!(row_event, Some(RowEvent::Copy(_)))
                && matches!(self.rows.plan, bricks_components::TooltipPlan::Floating(_))
                && self.rows.hint.confirmed().is_some()
                && self.rows.hint.dismiss(false)
                && self.data.detail().is_some_and(|d| d.copy_focus)
            {
                println!("工具提示 egui 複製按鈕提示位置核對通過，退出後明細保留");
            }
        }
        if let Some(change) = refinement
            && !ime
            && !changed
            && command.is_none()
            && event.is_none()
            && row_event.is_none()
            && !self.data.overlay_open()
        {
            if let Err(error) = self.data.apply_refinement(change) {
                self.data.notice = format!("條件已更新，請重新選擇 · {}", error.code);
                self.data.error = true;
            }
            self.buffer = self.data.text().into();
            ctx.request_repaint();
            return;
        }
        if let Some(e) = row_event {
            let isolated = self.smoke && self.data.test_output();
            let target = self.data.row_event(e, |value| {
                if isolated {
                    return RecordWalk::receive(value);
                }
                ctx.copy_text(value.to_owned());
                CopyResult::Submitted
            });
            if self.data.detail().is_none() {
                self.rows.restore = target;
                self.rows.hint = Default::default();
            }
            ctx.request_repaint();
            return;
        }
        if self.smoke && ctx.will_discard() {
            ctx.request_repaint();
            return;
        }
        if self.smoke && probe.is_none() {
            self.frames += 1;
            if self.frames >= 27 {
                event = self.walk.step(&self.data);
            }
            command = self.data.choice_probe(self.frames);
            if (self.data.screen == Screen::Records && self.frames == 3)
                || (self.data.screen == Screen::Settings && self.frames == 5)
            {
                self.buffer = self.data.text().into();
            }
        }
        if let Some(e) = event {
            if matches!(e, PaletteInput::Open) {
                self.search.origin = before.or_else(|| field_response.as_ref().map(|r| r.id));
            }
            command = self.data.palette_input(e);
            ctx.request_repaint();
        } else if !self.data.overlay_open()
            && let Some(id) = self.search.origin.take()
            && !ctx.input(|i| i.pointer.any_pressed())
        {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        if let Some(action) = command.filter(|a| self.data.enabled(*a)) {
            self.data.dispatch(action);
            if self.data.prompt.is_some() {
                self.search.origin = None;
            }
            if matches!(
                action,
                Action::Station(_) | Action::ResetStation | Action::Reply(..)
            ) {
                self.station_buffer = self.data.station_query().into();
            }
            if action == Action::ResetSearch {
                self.buffer = self.data.text().into();
                self.return_focus = None;
                if let Some(field) = field_response.as_ref() {
                    field.request_focus();
                }
            }
            if let Action::Reply(id, accepted) = action {
                self.buffer = self.data.text().into();
                self.handoff = Some((id, accepted));
            }
            // 只有名稱本身出錯才把設定頁焦點帶回名稱，磁碟衝突等全域問題保留當前焦點。
            let (_, _, name_error) = self.data.name_feedback();
            if self.data.error
                && (self.data.screen != Screen::Settings || !name_error.is_empty())
                && let Some(field) = field_response
            {
                field.request_focus();
                field.scroll_to_me(None);
            }
            ctx.request_repaint();
        }
        if self.smoke {
            if self.frames == 35 {
                println!(
                    "視窗繪製完成 {} 幀 {:?}",
                    self.frames,
                    self.data.theme().appearance.mode
                );
                self.data.stop_input();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        }
    }
}

/// <summary>以小視窗啟動，只有明確要求冒煙驗證才自動關閉。</summary>
pub fn run(screen: Screen) -> Result<(), Box<dyn std::error::Error>> {
    let (mut host, mut data) = DesktopWindow::open(screen)?;
    if screen == Screen::Records {
        data.load_record_style()?;
    }
    let smoke = std::env::args().any(|a| a == "--smoke");
    let app = App::new(data, smoke)?;
    let opts = eframe::NativeOptions {
        viewport: crate::branded_viewport()
            .with_inner_size([760., 720.])
            .with_min_inner_size([340., 400.]),
        ..Default::default()
    };
    eframe::run_native(
        app.data.title(),
        opts,
        Box::new(move |cc| {
            fonts(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )?;
    // 根事件迴圈已返回，模型的實際釋放另由存活憑據核對。
    host.confirm_removed(WindowRemoval::EventLoopReturned)?;
    host.finish(smoke)?;
    Ok(())
}

/// <summary>開啟完整的原生設定視窗。只有明確儲存才會寫入設定檔。</summary>
pub fn run_settings() -> Result<(), Box<dyn std::error::Error>> {
    run(Screen::Settings)
}
