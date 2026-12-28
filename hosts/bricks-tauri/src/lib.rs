//! 單一本機網頁視窗的參考接入。只交換型別化命令、固定權杖與應用資料。
mod detail;
mod installation;
mod layout;
mod palette;
mod targets;
mod tooltip;
use bricks_adapters::tauri::{
    BridgeMessageHeader, HandshakeRequest, MessageAccept, TauriBridge, TauriBridgePhase,
};
use bricks_resolve::{CatalogCoveragePolicy, CatalogVersion, ComponentVariant, Sha256, StyleQuery};
use bricks_tokens::{BricksError, Color, IdAllocator, MountId, PageId, WindowId};
use bricks_workbench::{
    Action, Checked, ChoiceKind, ChoiceStamp, DesktopWindow, NameCheck, PromptId, PromptTarget,
    Screen, SettingsPage, VisualUpdate, WindowLease, WindowRemoval, Workbench,
};
use installation::LayoutExit;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Mutex;
use targets::{Batch, Receipt, decode, encoded, number};
use tauri::{Manager, State, WebviewWindow};

/// <summary>宿主獨立持有清理控制權。整頁重載只釋放舊頁，原生銷毀後才釋放工作台。</summary>
struct ManagedWindow {
    install: installation::Watch,
    host: DesktopWindow,
    session: Option<Session>,
    page: Option<WindowLease>,
    smoke: bool,
}

impl ManagedWindow {
    /// <summary>初始建立與視窗識別共用同一份宿主資料。</summary>
    fn new(host: DesktopWindow, model: Workbench, smoke: bool) -> Self {
        let session = Session::for_window(model, smoke, host.id());
        Self {
            install: installation::Watch::default(),
            host,
            session: Some(session),
            page: None,
            smoke,
        }
    }

    /// <summary>先檢查宿主資格，再處理頁面權杖及冪等快取，關閉後連相同序號都不得讀回。</summary>
    fn active(&mut self) -> Result<&mut Session, &'static str> {
        self.session
            .as_mut()
            .filter(|s| s.model.accepts_input())
            .ok_or("bridge.closed")
    }

    /// <summary>在接受新頁之前預留一份憑據。握手失敗回傳時由局部擁有者自動歸還。</summary>
    fn prepare_page(&mut self) -> Result<WindowLease, &'static str> {
        self.expire_before_input();
        if self.install.expired {
            return Err("bridge.handshake_timeout");
        }
        if self.active()?.bridge.active_page_id().is_some() || self.page.is_some() {
            return Err("bridge.active");
        }
        self.host.track_resource().map_err(|e| e.code)
    }

    /// <summary>頁面資格與首次投影必須都建立成功才保留頁面憑據。</summary>
    fn begin_page(&mut self, challenge: [u8; 32], version: u32) -> Result<Value, &'static str> {
        let page = self.prepare_page()?;
        let session = self.active()?;
        let mut token = [0u8; 32];
        getrandom::fill(&mut token).map_err(|_| "bridge.entropy")?;
        let response = session
            .bridge
            .begin_handshake(
                HandshakeRequest {
                    protocol_major: version,
                    protocol_minor: 0,
                    frontend_catalog: CatalogVersion { major: 1, minor: 0 },
                    client_challenge: challenge,
                    frontend_has_uncovered_entries: false,
                },
                token,
            )
            .map_err(|e| e.code)?;
        let data = match session.projection() {
            Ok(data) => data,
            Err(error) => {
                // 握手已取得頁面資格。若首次投影失敗，必須一起撤回，以免下一次握手永久卡在 active。
                session.loading();
                return Err(error.code);
            }
        };
        if session.smoke {
            eprintln!("Tauri 頁面已握手，等待兩個掛載確認");
        }
        let reply = json!({"page":response.page_id.raw().to_string(),"token":encoded(&response.page_token),"resumed":session.resumed,"staleCheck":session.stale_check,"data":data,"smoke":session.smoke,"testOutput":session.smoke && session.model.test_output()});
        self.page = Some(page);
        Ok(reply)
    }

    /// <summary>新頁開始時釋放舊快取、候選和驗證請求，保留視窗模型。</summary>
    fn loading(&mut self) {
        self.install.cancel();
        if let Ok(session) = self.active() {
            session.loading();
            self.page = None;
        }
    }

    /// <summary>立即停止新命令，關閉請求還不能作為原生銷毀證據。</summary>
    fn request_close(&mut self) {
        self.install.cancel();
        if let Ok(session) = self.active() {
            session.model.stop_input();
            session.loading();
        }
        self.host.begin_close();
    }

    /// <summary>確認接手仍在進行。只有舊頁仍能輸入且持有半數確認與完整等待時，才是預期的交錯位置。</summary>
    fn pending_layout(&self) -> bool {
        self.install.probe_layout.is_some()
            && self.page.is_some()
            && self.install.observing()
            && self.session.as_ref().is_some_and(|s| {
                s.model.accepts_input()
                    && s.layout.retiring()
                    && s.batch.as_ref().is_some_and(Batch::half_applied)
            })
    }

    /// <summary>只在主視窗銷毀通知中結束頁面及模型壽命。外部仍持有的命令入口將被拒絕。</summary>
    fn destroyed(&mut self) -> Result<(), BricksError> {
        let direct = self.pending_layout();
        self.request_close();
        self.page = None;
        self.session = None;
        self.host.confirm_removed(WindowRemoval::NativeDestroyed)?;
        if direct
            && self.install.cancelled()
            && self.active().is_err()
            && self.host.progress().is_ok_and(|state| state.resources == 0)
        {
            println!("操作區 直接銷毀已撤銷接手、掛載等待與輸入");
        }
        self.host.finish(self.smoke)
    }
}

struct Session {
    // 1、2 是編輯與操作序列，3、4 只記各自的安裝確認，5 管理重排，不佔用業務命令序號。
    bridge: TauriBridge<5>,
    layout: layout::Layout,
    model: Workbench,
    last: [Option<Result<Value, BricksError>>; 5],
    ids: IdAllocator,
    batch: Option<Batch>,
    visual: Option<VisualUpdate>,
    reply: Option<PromptId>,
    resumed: bool,
    checking: Option<NameCheck>,
    stale_check: Option<String>,
    detail_checked: bool,
    pages: bricks_workbench::PageSizeWalk,
    hint: tooltip::Hint,
    hint_checked: Option<bricks_workbench::DetailId>,
    smoke: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", deny_unknown_fields)]
enum Command {
    Layout {
        mount: String,
    },
    Replace {
        ticket: Receipt,
        compact: bool,
    },
    Unmounted {
        ticket: Receipt,
        successor: String,
    },
    QuickOpen,
    Hint {
        key: u32,
        stamp: String,
        step: tooltip::Step,
    },
    Row {
        key: u32,
        stamp: String,
        operation: detail::Operation,
    },
    Quick {
        stamp: String,
        operation: palette::Operation,
    },
    CheckName,
    CompleteName {
        request: String,
    },
    Edit {
        value: String,
    },
    StationEdit {
        value: String,
    },
    StationStep {
        forward: bool,
    },
    StationConfirm,
    PageSize {
        stamp: String,
        value: i32,
    },
    Press {
        key: u32,
        shift: bool,
        stamp: Option<String>,
    },
    Choose {
        key: u32,
        shift: bool,
        desired: bool,
        stamp: String,
    },
    Reply {
        id: String,
        accept: bool,
    },
    Applied {
        ticket: Receipt,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    page: String,
    token: String,
    sequence: String,
    command: Command,
}

/// <summary>只接受隨程式封裝的主頁。</summary>
fn local(url: &tauri::Url) -> bool {
    matches!(
        (url.scheme(), url.host_str()),
        ("tauri", Some("localhost")) | ("http" | "https", Some("tauri.localhost"))
    ) && matches!(url.path(), "" | "/" | "/index.html")
        && url.port().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

/// <summary>視窗標籤和目前頁面來源必須同時匹配。</summary>
fn verify(window: &WebviewWindow) -> Result<(), &'static str> {
    if window.label() != "main" || !window.url().is_ok_and(|u| local(&u)) {
        return Err("bridge.origin");
    }
    Ok(())
}

/// <summary>將內部色值限制為六位色碼，不下發樣式程式碼。</summary>
fn hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// <summary>完整保留發布、版面、選取版次與六個頁面鍵。七個 u64、六個 u32 以十六進位配十二個分隔符最多 172 位元組。只作比對，前端不解析識別。</summary>
fn choice_stamp(stamp: ChoiceStamp) -> String {
    let [a, b, c, d, e, f] = stamp.keys;
    format!(
        "{:x}:{:x}:{:x}:{:x}:{:x}:{:x}:{:x}:{a:x}:{b:x}:{c:x}:{d:x}:{e:x}:{f:x}",
        stamp.instance,
        stamp.prompt_generation,
        stamp.publication,
        stamp.collection,
        stamp.order,
        stamp.selection,
        stamp.layout
    )
}

impl Session {
    /// <summary>兩個掛載共用頁面壽命，保留各自的最後一份冪等回覆。</summary>
    #[cfg(test)]
    fn new(model: Workbench, smoke: bool) -> Result<Self, BricksError> {
        Ok(Self::for_window(model, smoke, WindowId::try_from(1)?))
    }

    /// <summary>生產入口使用宿主核發的視窗識別，測試也沿用同一組頁面快取。</summary>
    fn for_window(model: Workbench, smoke: bool, id: WindowId) -> Self {
        Self {
            bridge: TauriBridge::new(id, CatalogCoveragePolicy::RequireFullCatalog),
            model,
            last: [const { None }; 5],
            layout: layout::Layout::default(),
            ids: IdAllocator::new(),
            batch: None,
            visual: None,
            reply: None,
            resumed: false,
            checking: None,
            stale_check: None,
            detail_checked: false,
            pages: Default::default(),
            hint: tooltip::Hint::default(),
            hint_checked: None,
            smoke,
        }
    }

    /// <summary>重載撤銷舊候選和對話框，不接受舊頁未完成的業務確認。</summary>
    fn loading(&mut self) {
        self.bridge.on_page_load();
        if let Some(check) = self.checking.take() {
            if self.smoke && self.model.accepts_input() {
                self.stale_check = Some(check.request().raw().to_string());
            }
            self.model.cancel_name_check(check);
        }
        if let Some(mut batch) = self.batch.take() {
            // 只有繼續使用原生視窗的重載才會恢復。單純關窗不能當成重載證據。
            if self.smoke
                && self.model.accepts_input()
                && self.visual.is_some()
                && batch.half_applied()
            {
                self.resumed = true;
                println!("第一個目標已確認，重載撤銷未完成候選");
            }
            // 整頁已不再公開，這裡不以全部釋放為由推進未知的候選。
            for id in [1, self.layout.id] {
                if let Some(mount) = MountId::from_raw(id) {
                    let _ = batch.release(mount);
                }
            }
        }
        if let Some(update) = self.visual.take() {
            self.model.abort_visual(update);
        }
        self.reply = None;
        self.model.retire_prompt();
        self.pages = Default::default();
        self.hint = tooltip::Hint::default();
        self.hint_checked = None;
        self.last = [const { None }; 5];
        self.layout = layout::Layout::default();
    }

    /// <summary>具有外觀效果的操作延後至兩個掛載都確認，其他命令立即執行。</summary>
    fn dispatch(&mut self, action: Action) -> Result<(), BricksError> {
        self.visual = self.model.prepare_visual(action)?;
        if self.visual.is_none() {
            self.model.dispatch(action);
        }
        if let Action::Reply(id, _) = action {
            self.reply = Some(id);
        }
        Ok(())
    }

    /// <summary>未展開時省去卡片字串，但仍為條件外的勾選產生提示與語義色。</summary>
    fn filter_details(&self, tokens: &bricks_adapters::UniversalFrameTokens) -> Value {
        let expanded = self.model.filter_panel().expanded;
        let counts = self.model.records.scope_counts();
        let mut cards = Vec::new();
        if expanded {
            for card in counts.cards() {
                let spec = card.spec();
                let badge = tokens.badge(spec.tone);
                cards.push(json!({
                    "label":spec.label,"value":spec.value,"trend":spec.trend,
                    "background":hex(badge.background),"foreground":hex(badge.foreground)
                }));
            }
        }
        let warning = counts.warning().map(|w| {
            let tone = tokens.badge(w.tone);
            json!({
                "title": counts.warning_title(w.title), "body":w.body,
                "background":hex(tone.background), "foreground":hex(tone.foreground)
            })
        });
        json!({"expanded":expanded,"cards":cards,"warning":warning})
    }

    /// <summary>初始同步與換色都等候前端確認。普通輸入無須重發主題候選。</summary>
    fn projection(&mut self) -> Result<Value, BricksError> {
        self.project_layout(None)
    }

    /// <summary>掛載更新只換請求及目標集合，維持同一份正式主題。重排完成前保留復焦票。</summary>
    fn project_layout(
        &mut self,
        reserved: Option<bricks_tokens::RequestId>,
    ) -> Result<Value, BricksError> {
        let rebind = reserved.is_some();
        // 還原設定必須等兩個樣式目標皆確認後，再交接焦點。重載直接撤銷交接。
        let handoff = if !rebind && self.model.prompt.is_none() {
            self.reply.take().and_then(|id| {
                self.model.take_prompt_target(id, true).map(|target| {
                    let key = match target {
                        PromptTarget::Field => 0,
                        PromptTarget::Control(key) => key.raw(),
                    };
                    json!({"id":id.raw().to_string(),"key":key})
                })
            })
        } else {
            None
        };
        let preview = self.visual.as_ref().map(VisualUpdate::preview);
        let t = preview.as_ref().unwrap_or_else(|| self.model.theme());
        let revision = (t.publication_id, t.environment_revision);
        let needs_ack = rebind
            || self.bridge.phase() == TauriBridgePhase::Recovering
            || self.bridge.stable_pub() != Some(revision);
        if needs_ack {
            self.bridge.prepare_publish(revision.0, revision.1)?;
            self.bridge.mark_committing()?;
        }
        let tokens =
            self.bridge
                .project_universal(t, None, StyleQuery::button(ComponentVariant::Primary));
        let s = tokens.surface;
        let project = |g: bricks_workbench::Group| {
            let panel = g.filters();
            let details = panel.then(|| self.filter_details(&tokens));
            let headers = g.header_count();
            let segmented = g.segmented();
            let items: Vec<_> = g.controls.into_iter().map(|c| {
                let choice = c.choice(&self.model).map(|spec| {
                    let (kind, group) = match spec.kind {
                        ChoiceKind::Switch => ("switch",None),
                        ChoiceKind::Checkbox => ("checkbox",None),
                        ChoiceKind::Radio {group,..} => ("radio",Some(group.raw().to_string())),
                    };
                    json!({"kind":kind,"group":group,"label":spec.label,"checked":spec.checked(),
                        "mixed":spec.state==Checked::Mixed, "stamp":choice_stamp(self.model.choice_stamp(spec.kind))})
                });
                let press_stamp=(panel && choice.is_none()).then(|| choice_stamp(self.model.choice_stamp(ChoiceKind::Checkbox)));
                // 只有可切換的選項具有按下狀態。取消搜尋和儲存按鈕的顏色不代表選擇。
                let selected = matches!(c.action, Action::Station(_) | Action::Brand(_) | Action::Surface(_))
                    .then(|| c.selected_in(&self.model.settings.draft));
                json!({"selected":selected,"swatch":c.swatch(t.appearance.mode).map(hex),"key":c.key.raw(),"row":c.row(&self.model).map(|r|r.key),"pressStamp":press_stamp,"chip":c.chip(&self.model).is_some(),"tag":c.tag().map(|t|t.label),"label":c.label,"enabled":c.enabled,"primary":c.variant==ComponentVariant::Primary,"choice":choice,"cells":c.cells,"sort":c.primary_sort(&self.model)})
            }).collect();
            json!({"title":g.title,"details":details,"items":items,"headers":headers,"segmented":segmented})
        };
        // 設定頁按區域傳遞。操作仍由原來的掛載鍵和本輪憑據驗證，網頁無須猜測群組排列。
        let groups = match self.model.screen {
            Screen::Settings => {
                let mut page = self.model.settings_page();
                let preview = page.preview;
                page.brands.controls.insert(0, page.mode);
                json!({
                    "workspace":SettingsPage::WORKSPACE,"geometry":SettingsPage::GEOMETRY,
                    "search":SettingsPage::SEARCH,"hint":SettingsPage::HINT,
                    "stations":project(page.stations),"actions":project(page.actions),
                    "brands":project(page.brands),"materials":project(page.materials),
                    "radius":project(page.radius),"spacing":project(page.spacing),"preview":preview
                })
            }
            Screen::Records => Value::Array(self.model.groups().into_iter().map(project).collect()),
        };
        let prompt=self.model.prompt.as_ref().map(|p|{
            json!({"id":p.id.raw().to_string(),"title":p.title,"message":p.message,"accept":p.accept})
        });
        let summary = (self.model.screen == Screen::Records).then(|| {
            let snapshot = self.model.records.summary();
            let page = self.model.page_size_control().spec();
            let badge = tokens.badge(snapshot.badge.tone);
            json!({
                "stepper":{"min":page.min,"max":page.max,"step":page.step,"value":page.value,
                    "label":page.label,"disabled":!page.operable(),
                    "stamp":choice_stamp(self.model.choice_stamp(ChoiceKind::Checkbox))},
                "badge":snapshot.badge_text(), "page":snapshot.page_text(),
                "background":hex(badge.background),"foreground":hex(badge.foreground),
                "progress":snapshot.progress.map(|p| json!({"label":p.label,"value":p.percent,
                    "color":hex(tokens.badge(p.tone).foreground)})),
                "empty":snapshot.empty.map(|e| json!({"title":e.title,"description":e.description}))
            })
        });
        let mut data = json!({
            "compact": self.layout.compact,
            "pane": self.layout.id.to_string(),
            "record":self.record_info(),
            "commands":self.commands(),"shortcut":bricks_workbench::Palette::shortcut().keys,
            "handoff":handoff,
            "summary":summary,
            "title":self.model.title(),"label":self.model.field_label(),"value":self.model.text(),
            "station":(self.model.screen == Screen::Settings).then(|| self.model.station_query()),
            "stationId":self.model.settings.draft.station_id,
            "pad":s.pad_px,"borderWidth":s.border_width_px,
            "notice":self.model.notice,"error":self.model.error,"groups":groups,"prompt":prompt,
            "publication":revision.0.raw().to_string(),"environment":revision.1.raw().to_string(),"needsAck":needs_ack,
            "colors":[hex(s.canvas_background),hex(s.surface_background),hex(s.text),hex(s.subtext),hex(s.border),
                hex(tokens.button.background),hex(tokens.button.foreground)],
            "radius":s.radius_px,"dark":t.appearance.mode==bricks_tokens::ThemeMode::Dark
        });
        if needs_ack {
            let spec = self
                .visual
                .as_ref()
                .map_or_else(|| self.model.current_spec(), |v| v.spec().clone());
            let request = match reserved {
                Some(id) => id,
                None => self.ids.next_id()?,
            };
            let batch = Batch::new(
                &data,
                &spec,
                request,
                self.visual.is_none(),
                MountId::try_from(self.layout.id)?,
            )?;
            data["tickets"] = json!(batch.tickets());
            self.batch = Some(batch);
        }
        Ok(data)
    }

    /// <summary>單頁各掛載獨立命令序列。同號同內容重送只取得既有結果，無檔案副作用。</summary>
    fn receive(&mut self, envelope: Envelope) -> Result<Value, BricksError> {
        let Envelope {
            page,
            token,
            sequence,
            command,
        } = envelope;
        if page.len() > 20
            || matches!(&command,Command::Layout{mount} | Command::Unmounted{successor:mount,..} if mount.len()>20)
            || matches!(&command,Command::Applied{ticket} | Command::Replace{ticket,..} | Command::Unmounted{ticket,..} if ticket.oversized())
            || matches!(&command,Command::Quick{stamp,operation} if stamp.len()>50 || operation.too_large())
            || matches!(&command,Command::Reply{id,..} if id.len()>20)
            || matches!(&command,Command::Hint{step:tooltip::Step::Observe{ticket,..},..} | Command::Row{operation:detail::Operation::HintObserved{ticket},..} if ticket.len()>20)
            || matches!(&command, Command::Hint{stamp,..} | Command::PageSize{stamp,..} | Command::Choose {stamp,..} | Command::Row{stamp,..} | Command::Press{stamp:Some(stamp),..} if stamp.len()>192)
            || matches!(&command, Command::Edit {value} | Command::StationEdit {value} if value.len()>4096)
        {
            return Err(BricksError::limit_exceeded("bridge.payload"));
        }
        let page = PageId::try_from(number(&page)?)?;
        let sequence = number(&sequence)?;
        let token = decode(&token)?;
        let slot = match &command {
            Command::Layout { .. } | Command::Replace { .. } | Command::Unmounted { .. } => 4,
            Command::Applied { ticket } => match number(&ticket.mount)? {
                1 => 2,
                id if id == self.layout.id => 3,
                _ => return Err(BricksError::invalid("bridge.mount")),
            },
            Command::QuickOpen
            | Command::Hint { .. }
            | Command::Row { .. }
            | Command::Quick { .. }
            | Command::Press { .. }
            | Command::PageSize { .. }
            | Command::Choose { .. }
            | Command::Reply { .. } => 1,
            _ => 0,
        };
        let payload =
            serde_json::to_vec(&command).map_err(|_| BricksError::format("bridge.command"))?;
        let header = BridgeMessageHeader {
            page_id: page,
            page_token: token,
            sequence,
            mount_id: MountId::try_from(slot as u64 + 1)?,
            window_id: self.bridge.window_id(),
            payload_hash: Sha256::digest(&payload),
        };
        if self.bridge.verify_incoming_message(header, &payload)? == MessageAccept::IdempotentReplay
        {
            // 已拒絕也是確定結果。若連拒絕紀錄都不在，不能重跑命令來補一份。
            if let Some(result) = &self.last[slot] {
                return result.clone();
            }
            self.bridge.fail_page(page);
            return Err(BricksError::protocol("bridge.missing_reply"));
        }
        self.last[slot] = None;
        let result = self.apply_command(header, command);
        self.last[slot] = Some(result.clone());
        result
    }

    /// <summary>只在本頁的掛載接受新序號後套用一次。成功與錯誤由同一個出口保存。</summary>
    fn apply_command(
        &mut self,
        header: BridgeMessageHeader,
        command: Command,
    ) -> Result<Value, BricksError> {
        let BridgeMessageHeader {
            page_id: page,
            page_token: token,
            sequence,
            ..
        } = header;
        if let Command::Replace { ticket, compact } = command {
            return self.reserve_pane(&ticket, compact);
        }
        if let Command::Unmounted { ticket, successor } = command {
            return self.replace_pane(page, token, &ticket, &successor);
        }
        if let Command::Applied { ticket } = command {
            if self.layout.retiring() {
                return Err(BricksError::stale("bridge.retiring"));
            }
            let batch = self
                .batch
                .as_mut()
                .ok_or_else(|| BricksError::stale("bridge.no_batch"))?;
            if !batch.applied(&ticket)? {
                let waiting = json!({"stable": false});
                return Ok(waiting);
            }
            self.publish_installed(page, token)?;
            let response = json!({"stable":true, "data": self.projection()?});
            return Ok(response);
        }
        if self.bridge.phase() != TauriBridgePhase::Stable {
            return Err(BricksError::stale("bridge.pending"));
        }
        if let Command::Hint { key, stamp, step } = command {
            // 幾何回覆不重新投影整頁，避免觸發同一個尺寸觀察器。
            let response = self.hint_step(key, &stamp, sequence, step);
            return Ok(response);
        }
        let mut row_focus = None;
        match command {
            Command::Row {
                key,
                stamp,
                operation,
            } => {
                row_focus = self.record_op(key, &stamp, operation);
            }
            Command::QuickOpen => {
                if !self.model.overlay_open() {
                    self.model.open_palette()?;
                }
            }
            Command::Quick { stamp, operation } => self.operate(&stamp, operation)?,
            Command::CheckName => {
                if let Some(check) = self.checking.take() {
                    self.model.cancel_name_check(check);
                }
                self.checking = self.model.begin_name_check()?;
                let response = json!({"request": self.checking.as_ref().map(|check| check.request().raw().to_string())});
                return Ok(response);
            }
            Command::CompleteName { request } => {
                if !self
                    .checking
                    .as_ref()
                    .is_some_and(|check| check.request().raw().to_string() == request)
                {
                    return Err(BricksError::stale("bridge.validation"));
                }
                if let Some(check) = self.checking.take()
                    && !self.model.finish_name_check(check)
                {
                    return Err(BricksError::stale("bridge.validation"));
                }
            }
            Command::Edit { value } => {
                if let Some(check) = self.checking.take() {
                    self.model.cancel_name_check(check);
                }
                self.model.edit(&value);
            }
            Command::StationEdit { value } => {
                self.model.search_station(&value);
            }
            Command::StationStep { forward } => {
                self.model.move_station(forward);
            }
            Command::StationConfirm => {
                self.model.confirm_station();
            }
            Command::PageSize { stamp, value } => {
                // 在原生邊界重驗畫面身分與整數範圍，即使網頁繞過輸入檢查也不能越界。
                if stamp == choice_stamp(self.model.choice_stamp(ChoiceKind::Checkbox))
                    && let Some(action) = self
                        .model
                        .page_size_control()
                        .action(bricks_workbench::NumberStep::Set(value))
                {
                    let probe = if self.smoke {
                        self.pages.step(&self.model, "tauri")
                    } else {
                        None
                    };
                    self.dispatch(action)?;
                    if probe == Some(bricks_workbench::NumberStep::Decrement) {
                        self.pages.step(&self.model, "tauri");
                    }
                }
            }
            Command::Choose {
                key,
                desired,
                shift,
                stamp,
            } => {
                // 頁面只可要求目前畫面允許的下一個值。同一個表頭不能跨翻頁反覆使用。
                let intent = self
                    .model
                    .groups()
                    .into_iter()
                    .flat_map(|g| g.controls)
                    .find(|c| c.key.raw() == u64::from(key))
                    .and_then(|c| c.intent(&self.model));
                if let Some(intent) = intent
                    && intent.change.desired == desired
                    && choice_stamp(intent.stamp) == stamp
                    && let Some(mut action) = self.model.resolve_choice(intent)
                {
                    if let Action::Toggle(row, _) = action {
                        action = Action::Toggle(row, shift);
                    }
                    self.dispatch(action)?;
                }
                // 被新查詢取代時回傳正式狀態，保留輸入與鍵盤焦點。
            }
            Command::Press { key, shift, stamp } => {
                // 舊面板上的移除標籤不可套到清除後再次加入的同一條件。
                let groups = self.model.groups();
                let panel = groups.iter().any(|g| {
                    g.filters() && g.controls.iter().any(|c| c.key.raw() == u64::from(key))
                });
                if panel != stamp.is_some()
                    || stamp.is_some_and(|value| {
                        value != choice_stamp(self.model.choice_stamp(ChoiceKind::Checkbox))
                    })
                {
                    let response = self.projection()?;
                    return Ok(response);
                }
                let action = groups
                    .into_iter()
                    .flat_map(|g| g.controls)
                    .find(|c| {
                        c.enabled
                            && c.key.raw() == u64::from(key)
                            && c.choice(&self.model).is_none()
                    })
                    .ok_or_else(|| BricksError::invalid("bridge.control"))?
                    .action;
                let action = if let Action::SortColumn(col, _) = action {
                    Action::SortColumn(col, shift)
                } else {
                    action
                };
                let restore = self.smoke
                    && action == Action::ClearFilters
                    && self.model.records.scope_counts().matched == 0
                    && self.model.records.scope_counts().hidden == 6
                    && !self.model.filter_panel().expanded;
                self.dispatch(action)?;
                if restore
                    && self.model.table_probe_passed()
                    && self.model.records.filters().is_empty()
                {
                    println!("組合篩選與移除標籤通過");
                }
            }
            Command::Reply { id, accept } => {
                let prompt = self
                    .model
                    .prompt
                    .as_ref()
                    .filter(|p| p.id.raw().to_string() == id)
                    .ok_or_else(|| BricksError::stale("bridge.prompt"))?;
                if self.smoke
                    && !accept
                    && prompt.message.contains("隱藏 6 筆")
                    && self.model.records.scope_counts().hidden == 6
                {
                    println!("條件外六筆確認通過");
                }
                self.dispatch(Action::Reply(prompt.id, accept))?;
            }
            Command::Layout { mount } => {
                if number(&mount)? != self.layout.id || self.model.overlay_open() {
                    return Err(BricksError::stale("bridge.layout"));
                }
                let request = self.ids.next_id()?;
                return self.project_layout(Some(request));
            }
            Command::Applied { .. }
            | Command::Hint { .. }
            | Command::Replace { .. }
            | Command::Unmounted { .. } => {
                return Err(BricksError::invalid("bridge.ack"));
            }
        }
        let mut response = self.projection()?;
        if let Some(key) = row_focus {
            response["rowFocus"] = json!(key);
        }
        Ok(response)
    }
}

/// <summary>使用作業系統隨機源配發一次頁面權杖。</summary>
#[tauri::command]
fn begin(
    window: WebviewWindow,
    state: State<'_, Mutex<ManagedWindow>>,
    observe: tauri::ipc::Channel<installation::Notice>,
    challenge: [u8; 32],
    version: u32,
) -> Result<Value, &'static str> {
    verify(&window)?;
    let mut managed = state.lock().map_err(|_| "bridge.closed")?;
    let mut response = managed.begin_page(challenge, version)?;
    managed.install.connected(observe);
    managed.synchronize(window.app_handle());
    response["probe"] = json!(managed.install.probe);
    response["probeLayout"] = json!(managed.install.probe_layout.is_some());
    if managed.install.probe {
        println!(
            "安裝起點 頁 {} 基準 {} 深色 {}",
            response["page"].as_str().unwrap_or_default(),
            response["data"]["publication"].as_str().unwrap_or_default(),
            response["data"]["dark"]
        );
    }
    Ok(response)
}

/// <summary>確認只對目前頁面有效。一般驗證於重載後成功換色時結束，重排劇本另核對接手和關閉。</summary>
#[tauri::command]
fn send(
    window: WebviewWindow,
    state: State<'_, Mutex<ManagedWindow>>,
    envelope: Envelope,
) -> Result<Value, &'static str> {
    verify(&window)?;
    let mut managed = state.lock().map_err(|_| "bridge.closed")?;
    let probe = managed.install.probe;
    let layout_exit = managed.install.probe_layout;
    let layout = layout_exit.is_some();
    let editor_ack =
        layout && matches!(&envelope.command,Command::Applied{ticket} if ticket.mount=="1");
    let pane_ack =
        layout && matches!(&envelope.command,Command::Applied{ticket} if ticket.mount!="1");
    managed.expire_before_input();
    let was_stable = probe && managed.active()?.bridge.phase() == TauriBridgePhase::Stable;
    let outcome = managed.active()?.receive(envelope);
    if pane_ack && matches!(&outcome, Err(error) if error.code=="bridge.mount") {
        println!(
            "操作區 {} 拒絕已卸載節點的確認",
            managed.active()?.layout.id
        );
    }
    managed.synchronize(window.app_handle());
    let result = outcome.map_err(|e| e.code)?;
    let session = managed.active()?;
    if probe && result["stable"] == true {
        let action = if was_stable { "讀回" } else { "完成" };
        println!(
            "安裝{action} 發布 {} 深色 {}",
            session.model.theme().publication_id.raw(),
            session.model.theme().appearance.mode == bricks_tokens::ThemeMode::Dark
        );
    }
    // 隔離劇本在編輯器已確認、操作區仍待確認時真的縮窗。新區安裝後再回到寬窗。
    let resize = if layout && session.resumed {
        session
            .layout
            .check_resize_probe(editor_ack, &result, session.visual.is_some())
    } else {
        None
    };
    let done = session.smoke
        && session.resumed
        && (!layout || session.layout.id == 4 && !session.layout.compact)
        && result["stable"] == true
        && session.bridge.phase() == TauriBridgePhase::Stable
        && session.model.theme().appearance.mode == bricks_tokens::ThemeMode::Dark;
    let closing =
        layout && session.resumed && result["successor"] == "5" && session.layout.retiring();
    if done && session.model.test_output() && session.model.pending_prompts() == 0 {
        println!("快速命令 {:?} 分組返回與執行通過", session.model.screen);
        println!(
            "網頁提問 {:?} 舊節點隔離與兩次復焦通過",
            session.model.screen
        );
    }
    if done && session.model.test_output() && session.model.table_probe_passed() {
        println!("表格多欄排序與換位通過");
        if session.detail_checked && session.model.detail().is_none() {
            println!("工具提示 tauri 複製按鈕提示位置核對通過，退出後明細保留");
            println!("紀錄明細 tauri PK-2414 停用列查閱、隔離複製與復焦通過");
        }
    }
    // 原生關窗可能同步進入事件處理器，必須先釋放狀態鎖。
    drop(managed);
    if let Some(width) = resize {
        window
            .set_size(tauri::LogicalSize::new(width, 720.0))
            .map_err(|_| "bridge.resize")?;
    }
    if done {
        println!("兩個目標均確認，已確認本機頁面基準及深色發布");
        if layout {
            // 再跨一次分欄門檻，在舊區尚未回覆卸載前由視窗本身請求關閉。
            window
                .set_size(tauri::LogicalSize::new(600.0, 720.0))
                .map_err(|_| "bridge.resize")?;
            return Ok(result);
        }
    }
    if done || closing {
        if closing && layout_exit == Some(LayoutExit::Destroy) {
            // 僅隔離劇本會直接銷毀測試視窗。讓真實銷毀事件負責第一次撤銷，不預先呼叫 request_close。
            window.destroy().map_err(|_| "bridge.destroy")?;
        } else {
            window.close().map_err(|_| "bridge.close")?;
        }
        if closing {
            // 關閉已排入事件迴圈，絕不再將接手許可交給即將離開的舊頁。
            return Err("bridge.closed");
        }
    }
    Ok(result)
}

/// <summary>啟動單一本機視窗，導覽開始即廢止舊頁面與回覆快取。</summary>
pub fn run(screen: Screen) -> Result<(), Box<dyn std::error::Error>> {
    let (host, model) = DesktopWindow::open(screen)?;
    let title = model.title();
    let smoke = std::env::args().any(|arg| arg == "--smoke");
    let probe = smoke && model.test_output() && std::env::args().any(|arg| arg == "--probe-sync");
    let mut owner = ManagedWindow::new(host, model, smoke);
    owner.install.probe = probe;
    if smoke
        && !probe
        && owner.active().is_ok_and(|s| s.model.test_output())
        && std::env::args().any(|arg| arg == "--probe-layout")
    {
        owner.install.probe_layout =
            Some(if std::env::args().any(|arg| arg == "--probe-destroy") {
                LayoutExit::Destroy
            } else {
                LayoutExit::Close
            });
    }
    tauri::Builder::default()
        .manage(Mutex::new(owner))
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            match event {
                tauri::WindowEvent::CloseRequested { .. } => {
                    if let Ok(mut owner) = window.state::<Mutex<ManagedWindow>>().lock() {
                        let pending = owner.pending_layout();
                        owner.request_close();
                        if pending
                            && owner.install.cancelled()
                            && owner.active().is_err()
                            && owner
                                .session
                                .as_ref()
                                .is_some_and(|s| !s.layout.retiring() && s.batch.is_none())
                        {
                            println!("操作區 關閉已撤銷接手、掛載等待與輸入");
                        }
                    }
                }
                tauri::WindowEvent::Destroyed => {
                    let result = window
                        .state::<Mutex<ManagedWindow>>()
                        .lock()
                        .map_err(|_| BricksError::host_failure("bridge.lock"))
                        .and_then(|mut owner| owner.destroyed());
                    if let Err(error) = result {
                        eprintln!("網頁視窗未結案 {}", error.code);
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![begin, send])
        .setup(move |app| {
            tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title(title)
            .inner_size(760., 720.)
            .on_navigation(local)
            .on_page_load(|window, event| {
                if matches!(event.event(), tauri::webview::PageLoadEvent::Started)
                    && let Ok(mut state) = window.state::<Mutex<ManagedWindow>>().lock()
                {
                    state.loading();
                    if state.active().is_ok() {
                        state.install.starting(window.app_handle());
                    }
                }
            })
            .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// <summary>接納封裝首頁的空路徑，拒絕其他來源、子頁、參數與埠。</summary>
    #[test]
    fn local_entry_only() -> Result<(), Box<dyn std::error::Error>> {
        for url in [
            "tauri://localhost",
            "tauri://localhost/",
            "http://tauri.localhost/index.html",
        ] {
            assert!(local(&tauri::Url::parse(url)?));
        }
        for url in [
            "https://example.org/",
            "tauri://localhost/other",
            "http://tauri.localhost:9090/",
            "tauri://localhost/?edit",
            "tauri://user@localhost/",
            "file:///index.html",
        ] {
            assert!(!local(&tauri::Url::parse(url)?));
        }
        Ok(())
    }

    /// <summary>直接進入橋接，驗證越界、舊版重送、重回同值和不同版次的正式狀態。</summary>
    #[test]
    fn numeric_request_revalidates_projection() -> Result<(), BricksError> {
        let mut s = Session::new(
            Workbench::at(Screen::Records, std::path::PathBuf::new())?,
            false,
        )?;
        let init = HandshakeRequest {
            protocol_major: 1,
            protocol_minor: 0,
            frontend_catalog: CatalogVersion { major: 1, minor: 0 },
            client_challenge: [1; 32],
            frontend_has_uncovered_entries: false,
        };
        let page = s.bridge.begin_handshake(init, [2; 32])?;
        let msg = |sequence: u64, command| Envelope {
            page: page.page_id.raw().to_string(),
            token: encoded(&page.page_token),
            sequence: sequence.to_string(),
            command,
        };
        let initial = s.projection()?;
        let tickets = s
            .batch
            .as_ref()
            .ok_or_else(|| BricksError::invalid("test.batch"))?
            .tickets()
            .clone();
        for (index, ticket) in tickets.into_iter().enumerate() {
            s.receive(msg(index as u64 + 1, Command::Applied { ticket }))?;
        }
        let command = |data: &Value, value| Command::PageSize {
            value,
            stamp: data["summary"]["stepper"]["stamp"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        };
        for (i, value) in [0, 7, i32::MIN, i32::MAX].into_iter().enumerate() {
            let reply = s.receive(msg(i as u64 + 3, command(&initial, value)))?;
            assert_eq!(reply["summary"]["stepper"]["value"], 6);
        }
        let next = s.receive(msg(7, command(&initial, 4)))?;
        assert_eq!(next["summary"]["stepper"]["value"], 4);
        assert_eq!(s.receive(msg(7, command(&initial, 4)))?, next);
        let back = s.receive(msg(8, command(&next, 6)))?;
        assert_eq!(back["summary"]["stepper"]["value"], 6);
        assert_ne!(
            back["summary"]["stepper"]["stamp"],
            initial["summary"]["stepper"]["stamp"]
        );
        assert_eq!(
            s.receive(msg(9, command(&initial, 4)))?["summary"]["stepper"]["value"],
            6
        );
        assert_eq!(
            s.receive(msg(10, command(&back, 1)))?["summary"]["stepper"]["value"],
            1
        );
        Ok(())
    }

    /// <summary>LC-22、INV-17。驗證基準確認前禁止動作，同序重試不翻轉兩次，重載後舊頁無法交付。</summary>
    #[test]
    fn reload_and_replay() -> Result<(), BricksError> {
        let mut s = Session::new(
            Workbench::at(Screen::Records, std::path::PathBuf::new())?,
            false,
        )?;
        let init = HandshakeRequest {
            protocol_major: 1,
            protocol_minor: 0,
            frontend_catalog: CatalogVersion { major: 1, minor: 0 },
            client_challenge: [1; 32],
            frontend_has_uncovered_entries: false,
        };
        let page = s.bridge.begin_handshake(init, [2; 32])?;
        let msg = |sequence: u64, command| Envelope {
            page: page.page_id.raw().to_string(),
            token: encoded(&page.page_token),
            sequence: sequence.to_string(),
            command,
        };
        let stamp = choice_stamp(s.model.choice_stamp(ChoiceKind::Switch));
        let mode = || Command::Choose {
            key: 10,
            shift: false,
            desired: true,
            stamp: stamp.clone(),
        };
        let baseline = s.projection()?;
        let receipts = |session: &Session| {
            session
                .batch
                .as_ref()
                .map(|b| b.tickets().clone())
                .ok_or_else(|| BricksError::invalid("test.no_batch"))
        };
        let ack = |ticket: &Receipt| Command::Applied {
            ticket: ticket.clone(),
        };
        let initial = receipts(&s)?;
        assert!(s.receive(msg(1, mode())).is_err());
        assert_eq!(s.receive(msg(2, ack(&initial[0])))?["stable"], false);
        assert_eq!(s.receive(msg(2, ack(&initial[0])))?["stable"], false);
        assert!(s.receive(msg(3, ack(&initial[0]))).is_err());
        assert_eq!(s.bridge.stable_pub(), None);
        assert_eq!(s.receive(msg(4, ack(&initial[1])))?["stable"], true);
        let first = s.receive(msg(5, mode()))?;
        assert_eq!(s.receive(msg(5, mode()))?, first);
        assert_ne!(baseline["publication"], first["publication"]);
        let old = receipts(&s)?;
        s.receive(msg(6, ack(&old[0])))?;
        assert_eq!(
            s.model.theme().appearance.mode,
            bricks_tokens::ThemeMode::Light
        );
        assert!(s.receive(msg(7, mode())).is_err());
        s.loading();
        let next = s.bridge.begin_handshake(
            HandshakeRequest {
                client_challenge: [3; 32],
                ..init
            },
            [4; 32],
        )?;
        let new = |sequence: u64, command| Envelope {
            page: next.page_id.raw().to_string(),
            token: encoded(&next.page_token),
            sequence: sequence.to_string(),
            command,
        };
        assert_eq!(s.bridge.phase(), TauriBridgePhase::Recovering);
        let restored = s.projection()?;
        assert_eq!(s.bridge.phase(), TauriBridgePhase::Recovering);
        assert_eq!(restored["publication"], baseline["publication"]);
        assert_eq!(restored["environment"], baseline["environment"]);
        assert_eq!(restored["colors"], baseline["colors"]);
        let fresh = receipts(&s)?;
        assert_ne!(fresh, initial);
        assert!(s.receive(msg(8, ack(&old[1]))).is_err());
        assert!(s.receive(new(1, ack(&old[1]))).is_err());
        assert!(
            s.receive(msg(
                9,
                Command::Edit {
                    value: "過期".into()
                }
            ))
            .is_err()
        );
        assert_eq!(s.model.text(), "");
        s.receive(new(2, ack(&fresh[1])))?;
        assert_eq!(s.bridge.phase(), TauriBridgePhase::Recovering);
        assert!(s.receive(new(3, mode())).is_err());
        s.receive(new(4, ack(&fresh[0])))?;
        assert_eq!(s.bridge.phase(), TauriBridgePhase::Stable);
        let retry = s.receive(new(5, mode()))?;
        assert_ne!(retry["publication"], first["publication"]);
        let final_pair = receipts(&s)?;
        s.receive(new(6, ack(&final_pair[1])))?;
        let done = s.receive(new(7, ack(&final_pair[0])))?;
        assert_eq!(done["stable"], true);
        assert_eq!(s.receive(new(7, ack(&final_pair[0])))?, done);
        assert_eq!(
            s.model.theme().appearance.mode,
            bricks_tokens::ThemeMode::Dark
        );
        // 在同一頁面切換紀錄頁碼，舊的正確勾選值和最新全選意圖不可互換。
        let stale = choice_stamp(s.model.choice_stamp(ChoiceKind::Checkbox));
        s.receive(new(
            8,
            Command::Press {
                key: 55,
                shift: false,
                stamp: None,
            },
        ))?;
        assert_eq!(s.model.records.page, 1);
        let header = |stamp| Command::Choose {
            key: 53,
            desired: true,
            shift: false,
            stamp,
        };
        let ignored = s.receive(new(9, header(stale)))?;
        assert_eq!(ignored["summary"]["progress"]["value"], 0);
        assert!(
            s.receive(new(
                10,
                Command::Press {
                    key: 53,
                    stamp: None,
                    shift: false
                }
            ))
            .is_err()
        );
        assert_eq!(s.model.records.store.selected_count(), 0);
        let stamp = choice_stamp(s.model.choice_stamp(ChoiceKind::Checkbox));
        let applied = s.receive(new(11, header(stamp)))?;
        assert_eq!(applied["summary"]["progress"]["value"], 100);
        assert!(
            matches!(s.receive(new(12,header("x".repeat(193)))), Err(e) if e.code == "bridge.payload")
        );
        let press_panel = |stamp| Command::Press {
            key: 120,
            shift: false,
            stamp,
        };
        let stale = choice_stamp(s.model.choice_stamp(ChoiceKind::Checkbox));
        s.receive(new(12, press_panel(None)))?;
        assert!(!s.model.filter_panel().expanded);
        s.receive(new(13, press_panel(Some(stale.clone()))))?;
        assert!(s.model.filter_panel().expanded);
        s.receive(new(14, press_panel(Some(stale))))?;
        assert!(s.model.filter_panel().expanded);
        Ok(())
    }

    /// <summary>同一個原生視窗重載多次，上一頁及握手失敗均不能耗盡清理位置。</summary>
    #[test]
    fn reload_retains_exactly_one_current_page() -> Result<(), Box<dyn std::error::Error>> {
        let (host, model) = DesktopWindow::at(Screen::Records, std::path::PathBuf::new())?;
        let mut owner = ManagedWindow::new(host, model, false);
        for n in 1..=32u8 {
            assert_eq!(owner.host.progress()?.resources, 1);
            owner.begin_page([n; 32], 1)?;
            assert_eq!(owner.host.progress()?.resources, 2);
            assert_eq!(owner.begin_page([n; 32], 1), Err("bridge.active"));
            owner.loading();
        }
        owner.destroyed()?;
        owner.destroyed()?;
        assert_eq!(owner.host.progress()?.resources, 0);
        Ok(())
    }

    /// <summary>首次投影無法取得批次識別時撤銷已取得的頁面，重試不需要重開原生視窗。</summary>
    #[test]
    fn failed_projection_revokes_the_new_page() -> Result<(), Box<dyn std::error::Error>> {
        let (host, model) = DesktopWindow::at(Screen::Records, std::path::PathBuf::new())?;
        let mut owner = ManagedWindow::new(host, model, false);
        owner.active()?.ids = IdAllocator::starting_at(u64::MAX, u64::MAX);
        assert!(owner.begin_page([1; 32], 1).is_err());
        assert!(owner.active()?.bridge.active_page_id().is_none());
        assert_eq!(owner.host.progress()?.resources, 1);
        owner.active()?.ids = IdAllocator::new();
        owner.begin_page([2; 32], 1)?;
        owner.destroyed()?;
        Ok(())
    }

    /// <summary>關窗先於另一個目標的確認時拒絕重握手，保留清理責任直到收到原生銷毀。</summary>
    #[test]
    fn closing_window_rejects_handshake_and_late_work() -> Result<(), Box<dyn std::error::Error>> {
        let (host, model) = DesktopWindow::at(Screen::Settings, std::path::PathBuf::new())?;
        let mut owner = ManagedWindow::new(host, model, false);
        owner.begin_page([1; 32], 1)?;
        let session = owner.active()?;
        session.model.edit("即將關閉");
        session.checking = session.model.begin_name_check()?;
        assert!(session.checking.is_some() && session.batch.is_some());
        owner.request_close();
        owner.request_close();
        owner.loading();
        assert!(owner.active().is_err());
        assert_eq!(owner.begin_page([3; 32], 1), Err("bridge.closed"));
        let session = owner.session.as_ref().ok_or("工作台提前釋放")?;
        assert!(session.batch.is_none() && session.checking.is_none());
        assert!(!session.model.settings.form.has_validating_fields());
        assert!(session.bridge.active_page_id().is_none());
        let waiting = owner.host.progress()?;
        assert_eq!((waiting.hosts, waiting.resources), (1, 2));
        assert!(owner.host.finish(false).is_err());
        owner.destroyed()?;
        assert!(owner.active().is_err() && owner.session.is_none());
        assert_eq!(owner.host.progress()?.resources, 0);
        Ok(())
    }

    /// <summary>先取消再重開。舊回覆即使帶當前頁面和新序號也不能還原。重載或兩個目標都確認後才結案。</summary>
    #[test]
    fn reply_requires_the_current_prompt_and_both_acks() -> Result<(), Box<dyn std::error::Error>> {
        for reload in [false, true] {
            let (host, model) = DesktopWindow::at(Screen::Settings, std::path::PathBuf::new())?;
            let mut owner = ManagedWindow::new(host, model, false);
            let start = owner.begin_page([7; 32], 1)?;
            let page = start["page"].as_str().ok_or("無頁面")?;
            let token = start["token"].as_str().ok_or("無權杖")?;
            let msg = |sequence: u64, command| Envelope {
                page: page.into(),
                token: token.into(),
                sequence: sequence.to_string(),
                command,
            };
            let ack = |ticket: &Receipt| Command::Applied {
                ticket: ticket.clone(),
            };
            let discard = || Command::Press {
                key: 40,
                shift: false,
                stamp: None,
            };
            let reply = |id: &str, accept| Command::Reply {
                id: id.into(),
                accept,
            };
            let s = owner.active()?;
            let base = s.batch.as_ref().ok_or("沒有基準")?.tickets().clone();
            s.receive(msg(1, ack(&base[0])))?;
            s.receive(msg(2, ack(&base[1])))?;
            let saved = s.model.text().to_owned();
            s.receive(msg(
                3,
                Command::Edit {
                    value: "繼續修改".into(),
                },
            ))?;
            let first = s.receive(msg(4, discard()))?;
            let old = first["prompt"]["id"].as_str().ok_or("沒有第一次提問")?;
            let close = s.receive(msg(5, reply(old, false)))?;
            assert_eq!(close["handoff"], json!({"id":old,"key":40}));
            assert_eq!(s.receive(msg(5, reply(old, false)))?, close);
            let second = s.receive(msg(6, discard()))?;
            let id = second["prompt"]["id"].as_str().ok_or("沒有第二次提問")?;
            assert_ne!(old, id);
            assert!(matches!(s.receive(msg(7,reply(old,true))),Err(e) if e.code=="bridge.prompt"));
            let trial = s.receive(msg(8, reply(id, true)))?;
            assert_eq!(trial["prompt"]["id"], id);
            assert!(trial["handoff"].is_null());
            let batch = s.batch.as_ref().ok_or("沒有候選")?.tickets().clone();
            assert_eq!(s.receive(msg(9, ack(&batch[0])))?["stable"], false);
            assert_eq!(s.model.text(), "繼續修改");
            assert_eq!(s.model.pending_prompts(), 1);
            if reload {
                owner.loading();
                let next = owner.begin_page([8; 32], 1)?;
                assert_eq!(next["data"]["value"], "繼續修改");
                assert!(next["data"]["handoff"].is_null());
                let s = owner.active()?;
                assert!(s.receive(msg(10, ack(&batch[1]))).is_err());
                assert!(!s.model.settings.publisher.has_pending_preparation());
            } else {
                let done = s.receive(msg(10, ack(&batch[1])))?;
                assert_eq!(done["data"]["value"], saved);
                assert_eq!(done["data"]["handoff"], json!({"id":id,"key":0}));
                assert!(s.projection()?["handoff"].is_null());
            }
            assert_eq!(owner.active()?.model.pending_prompts(), 0);
            owner.destroyed()?;
        }
        Ok(())
    }

    /// <summary>LC-23、INV-22。拒絕也會保存。淘汰舊回覆後重送無效，故障注入移除當前紀錄必須停用本頁。</summary>
    #[test]
    fn pinned_reply_loss_never_reapplies_a_command() -> Result<(), BricksError> {
        let mut s = Session::new(
            Workbench::at(Screen::Records, std::path::PathBuf::new())?,
            false,
        )?;
        let page = s.bridge.begin_handshake(
            HandshakeRequest {
                protocol_major: 1,
                protocol_minor: 0,
                frontend_catalog: CatalogVersion { major: 1, minor: 0 },
                client_challenge: [1; 32],
                frontend_has_uncovered_entries: false,
            },
            [2; 32],
        )?;
        let edit = |n: u64| Envelope {
            page: page.page_id.raw().to_string(),
            token: encoded(&page.page_token),
            sequence: n.to_string(),
            command: Command::Edit {
                value: "不應套用".into(),
            },
        };
        s.projection()?;
        assert_eq!(
            s.receive(edit(1)).map_err(|e| e.code),
            Err("bridge.pending")
        );
        assert_eq!(
            s.receive(edit(1)).map_err(|e| e.code),
            Err("bridge.pending")
        );
        assert_eq!(
            s.receive(edit(2)).map_err(|e| e.code),
            Err("bridge.pending")
        );
        let current = s.bridge.pending_installation(page.page_id);
        assert!(current.is_some());
        assert_eq!(s.bridge.pending_installation(page.page_id), current);
        assert_eq!(
            s.receive(edit(2)).map_err(|e| e.code),
            Err("bridge.pending")
        );
        assert_eq!(
            s.receive(edit(1)).map_err(|e| e.code),
            Err("tauri.sequence_regressed")
        );
        assert_eq!(s.bridge.phase(), TauriBridgePhase::Committing);
        s.last[0] = None;
        assert_eq!(
            s.receive(edit(2)).map_err(|e| e.code),
            Err("bridge.missing_reply")
        );
        assert_eq!(s.bridge.phase(), TauriBridgePhase::Degraded);
        assert!(s.receive(edit(3)).is_err());
        assert_eq!(s.model.text(), "");
        Ok(())
    }

    /// <summary>權杖及識別格式必須正規，序號不能經過浮點數轉換。</summary>
    #[test]
    fn exact_wire_values() -> Result<(), BricksError> {
        for bad in [
            "",
            "0",
            "01",
            "+1",
            "-2",
            "1.0",
            " 1",
            "18446744073709551616",
        ] {
            assert!(number(bad).is_err());
        }
        assert_eq!(number("9007199254740993")?, 9_007_199_254_740_993);
        assert_eq!(number("18446744073709551615")?, u64::MAX);
        assert_eq!(decode(&encoded(&[0xab; 32]))?, [0xab; 32]);
        assert!(decode(&"AB".repeat(32)).is_err());
        assert!(decode(&"海".repeat(22)).is_err());
        Ok(())
    }
}
