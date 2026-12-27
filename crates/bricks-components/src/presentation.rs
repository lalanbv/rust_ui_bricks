//! 設定中心的四種呈現接法。業務值只由 SettingsPresenter 接受及保存。
//! 這裡的投影含擁有的字串，可跨一次繪製回合保留，成本另計。
use crate::apps::{SaveTicket, SettingsPresenter, WorkspaceSettings};
use bricks_behavior::{FieldOwnership, TextField, TextQueue, TextStamp};
use bricks_tokens::{BricksError, IdAllocator, MountId, RequestId, ThemeMode};

/// <summary>同一回合的摘要和編輯器共讀一份快照，避免半輪混讀。</summary>
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsProjection {
    pub mount: MountId,
    pub name: String,
    pub baseline: String,
    pub revision: u64,
    pub dirty: bool,
    pub can_save: bool,
    pub busy: bool,
    pub mode: ThemeMode,
    pub error: Option<&'static str>,
}

/// <summary>訊息中的提議、驗證、業務完成都帶原票。程式設值走獨立入口。</summary>
#[derive(Debug, Clone, Copy)]
pub enum SettingsMessage<'a> {
    Edit(&'a str),
    Resolve(TextStamp, bool),
    Fill(&'a str),
    Save(RequestId),
    Validated(SaveTicket, bool),
    Finished(SaveTicket, bool),
    Theme(ThemeMode),
    Close,
}

/// <summary>業務寫入只在驗證通過、交付票最後核對成功後才出現。</summary>
#[derive(Debug, PartialEq, Eq)]
pub enum SettingsEffect {
    None,
    Proposal(TextStamp, String),
    Validate(SaveTicket),
    Persist(SaveTicket, WorkspaceSettings),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusRequest {
    stamp: TextStamp,
    serial: RequestId,
}

/// <summary>設定名稱的控制式輸入，支援延遲裁決與慢儲存。關閉後以新掛載建立新實例。</summary>
#[derive(Debug)]
pub struct SettingsFlow {
    model: SettingsPresenter,
    editor: TextField,
    validating: Option<(SaveTicket, RequestId)>,
    saving: Option<RequestId>,
    focus: Option<FocusRequest>,
    error: Option<&'static str>,
    closed: bool,
}

impl SettingsFlow {
    /// <summary>呼叫者在同一執行期共用識別配置器，每次掛載都配發新票。</summary>
    pub fn mount(ids: &mut IdAllocator, initial: &str) -> Result<Self, BricksError> {
        WorkspaceSettings::validate_name(initial)?;
        let form = ids.next_id()?;
        let field = ids.next_id()?;
        let mut model =
            SettingsPresenter::new(form, field, ids.next_id()?, ids.next_id()?, ids.next_id()?)?;
        model.baseline.name = initial.to_owned();
        model.draft.name = initial.to_owned();
        let editor = TextField::new(field, FieldOwnership::Controlled, initial)?;
        Ok(Self {
            model,
            editor,
            validating: None,
            saving: None,
            focus: None,
            error: None,
            closed: false,
        })
    }

    /// <summary>MVC 控制器可在每輪起點取得一次不可變投影，後續輸入不改變本輪已讀值。</summary>
    pub fn projection(&self) -> Option<SettingsProjection> {
        if self.closed {
            return None;
        }
        let busy = self.model.save_slot.is_busy();
        let dirty = self.model.is_dirty();
        Some(SettingsProjection {
            mount: self.editor.stamp().mount(),
            name: self.model.draft.name.clone(),
            baseline: self.model.baseline.name.clone(),
            revision: self.editor.stamp().revision(),
            dirty,
            can_save: dirty && !busy && self.editor.can_submit() && self.error.is_none(),
            busy,
            mode: self.model.draft.mode,
            error: self.error,
        })
    }

    /// <summary>MVU 的單一更新入口。四種接法都在這裡裁決輸入，發出至多一個擁有資料的效果。</summary>
    pub fn update(&mut self, message: SettingsMessage<'_>) -> Result<SettingsEffect, BricksError> {
        use SettingsMessage::*;
        if self.closed {
            return Ok(SettingsEffect::None);
        }
        match message {
            Edit(value) => {
                let mut queue = TextQueue::<1>::default();
                let edit = self.editor.edit(self.editor.stamp(), value, &mut queue);
                self.focus = None;
                if self.editor.blocked().is_some() || queue.pending() > 0 {
                    self.expire_validation();
                }
                edit?;
                if let Some(notice) = queue.pop() {
                    return Ok(SettingsEffect::Proposal(
                        notice.stamp,
                        notice.text().to_owned(),
                    ));
                }
            }
            Resolve(stamp, accept) => {
                if self.editor.resolve(stamp, accept)? {
                    self.model.edit_name(self.editor.value())?;
                    self.error = None;
                }
            }
            Fill(value) => {
                if self.editor.reset(self.editor.stamp(), value)? {
                    self.expire_validation();
                    self.model.edit_name(value)?;
                    self.error = None;
                }
                self.focus = None;
            }
            Save(request) => {
                if self.model.save_slot.is_busy()
                    || !self.editor.can_submit()
                    || !self.model.is_dirty()
                    || self.error.is_some()
                {
                    return Ok(SettingsEffect::None);
                }
                if let Err(error) = WorkspaceSettings::validate_name(&self.model.draft.name) {
                    self.show_error(request, error.code);
                    return Ok(SettingsEffect::None);
                }
                let ticket = self.model.freeze_save(request)?;
                self.validating = Some((ticket, request));
                return Ok(SettingsEffect::Validate(ticket));
            }
            Validated(ticket, valid) => {
                let Some((pending, request)) = self.validating else {
                    return Ok(SettingsEffect::None);
                };
                if pending != ticket {
                    return Ok(SettingsEffect::None);
                }
                self.validating = None;
                if !valid {
                    self.model.cancel_save(request);
                    self.show_error(request, "settings.validation_failed");
                } else {
                    let snapshot = self.model.deliver_save(ticket, false)?;
                    self.saving = Some(request);
                    return Ok(SettingsEffect::Persist(ticket, snapshot));
                }
            }
            Finished(ticket, ok) => {
                if self.saving.is_some() && self.model.settle_save(ticket, ok).is_ok() {
                    self.saving = None;
                }
            }
            Theme(mode) => {
                if self.model.draft.mode != mode {
                    self.model.preview_mode(mode)?;
                    self.expire_validation();
                }
            }
            Close => {
                self.expire_validation();
                if let Some(id) = self.saving.take() {
                    self.model.cancel_save(id);
                }
                self.focus = None;
                self.closed = true;
            }
        }
        Ok(SettingsEffect::None)
    }

    /// <summary>只撤銷尚未交付的候選，先前交付給應用的慢儲存仍可正常結案。</summary>
    fn expire_validation(&mut self) {
        if let Some((_, id)) = self.validating.take() {
            self.model.cancel_save(id);
        }
    }

    /// <summary>一次性焦點與持久錯誤分離，只有原請求及原編輯器均存活時才允許執行。</summary>
    fn show_error(&mut self, request: RequestId, code: &'static str) {
        self.error = Some(code);
        self.focus = Some(FocusRequest {
            stamp: self.editor.stamp(),
            serial: request,
        });
    }

    /// <summary>MVP 在本輪借用被動視圖。先投影，再提示及關聯說明，最後才回傳焦點請求。</summary>
    pub fn present(&self, view: &mut dyn SettingsView) -> Option<FocusRequest> {
        let projection = self.projection()?;
        view.render(&projection);
        if let Some(error) = self.error {
            view.show_error(error);
            view.describe(projection.mount, error);
        }
        self.focus
    }

    /// <summary>在宿主真正要操作焦點時消耗請求，重複、過期與卸載後皆無效。</summary>
    pub fn focus(&mut self, request: FocusRequest, view: &mut dyn SettingsView) -> bool {
        if self.closed || self.focus != Some(request) || request.stamp != self.editor.stamp() {
            return false;
        }
        self.focus = None;
        view.focus(request.stamp.mount());
        true
    }
}

/// <summary>被動視圖沒有業務寫入權，呈現器不保存視圖引用。</summary>
pub trait SettingsView {
    /// <summary>顯示本輪正式值及資格。</summary>
    fn render(&mut self, projection: &SettingsProjection);
    /// <summary>先顯示錯誤訊息。</summary>
    fn show_error(&mut self, code: &'static str);
    /// <summary>將說明與指定輸入欄關聯。</summary>
    fn describe(&mut self, field: MountId, code: &'static str);
    /// <summary>只對仍有效的欄位移動焦點。</summary>
    fn focus(&mut self, field: MountId);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Property {
    Summary,
    SaveEnabled,
}

/// <summary>MVVM 單向繫結。每種屬性一個訂閱位置，批次結束時按上一輪實際值去重。</summary>
#[derive(Debug, Default)]
pub struct SettingsBindings {
    mount: Option<MountId>,
    summary: Option<String>,
    enabled: Option<bool>,
}

impl SettingsBindings {
    /// <summary>在第一次掛接時提供完整初值，後續重新啟用個別屬性只通知該屬性。</summary>
    pub fn bind(
        &mut self,
        property: Property,
        flow: &SettingsFlow,
        mut notify: impl FnMut(Property, &SettingsProjection),
    ) {
        let Some(current) = flow.projection() else {
            return;
        };
        if self.mount.is_some_and(|id| id != current.mount) {
            *self = Self::default();
        }
        self.mount = Some(current.mount);
        match property {
            Property::Summary if self.summary.is_none() => {
                self.summary = Some(current.name.clone());
            }
            Property::SaveEnabled if self.enabled.is_none() => {
                self.enabled = Some(current.can_save);
            }
            _ => {
                return;
            }
        }
        notify(property, &current);
    }

    /// <summary>解除訂閱即停止通知，最後一個解除時歸還投影。</summary>
    pub fn unbind(&mut self, property: Property) {
        match property {
            Property::Summary => self.summary = None,
            Property::SaveEnabled => self.enabled = None,
        }
        if self.enabled.is_none() && self.summary.is_none() {
            self.mount = None;
        }
    }

    /// <summary>每輪每個受影響屬性最多通知一次，關窗時清空訂閱。</summary>
    pub fn flush(
        &mut self,
        flow: &SettingsFlow,
        mut notify: impl FnMut(Property, &SettingsProjection),
    ) {
        let Some(id) = self.mount else {
            return;
        };
        let Some(current) = flow.projection() else {
            *self = Self::default();
            return;
        };
        if id != current.mount {
            *self = Self::default();
            return;
        }
        if let Some(name) = &mut self.summary
            && *name != current.name
        {
            name.clone_from(&current.name);
            notify(Property::Summary, &current);
        }
        if let Some(enabled) = &mut self.enabled
            && *enabled != current.can_save
        {
            *enabled = current.can_save;
            notify(Property::SaveEnabled, &current);
        }
    }
}

/// <summary>只含擁有資料的回呼命令，不保留宿主編輯器或外部字串借用。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeferredCommand {
    Theme(ThemeMode),
    Close,
    Save(RequestId),
}

/// <summary>MVC 控制器在輪次邊界才替換投影。接收器只能向下一輪提出有限命令。</summary>
#[derive(Debug)]
pub struct SettingsController {
    frame: Option<SettingsProjection>,
    queue: std::collections::VecDeque<(MountId, DeferredCommand)>,
    limit: usize,
}

impl SettingsController {
    /// <summary>捕捉首次投影並預留命令佇列。</summary>
    pub fn new(flow: &SettingsFlow, limit: usize) -> Result<Self, BricksError> {
        let mut queue = std::collections::VecDeque::new();
        queue
            .try_reserve_exact(limit)
            .map_err(|_| BricksError::quota("settings.commands"))?;
        Ok(Self {
            frame: flow.projection(),
            queue,
            limit,
        })
    }

    /// <summary>摘要與輸入視圖在同一輪借用同一份已發布快照。</summary>
    pub fn read(&self) -> Option<&SettingsProjection> {
        self.frame.as_ref()
    }

    /// <summary>只儲存命令，保留當前來源掛載以拒絕重掛之後的舊命令。</summary>
    pub fn defer(&mut self, command: DeferredCommand) -> Result<(), BricksError> {
        let frame = self
            .frame
            .as_ref()
            .ok_or_else(|| BricksError::stale("settings.closed"))?;
        if self.queue.len() >= self.limit {
            return Err(BricksError::quota("settings.commands"));
        }
        self.queue.push_back((frame.mount, command));
        Ok(())
    }

    /// <summary>按原次序取出本輪命令。應用只收到擁有資料的結果，關閉後的啟動不再生效。</summary>
    pub fn advance(
        &mut self,
        flow: &mut SettingsFlow,
        mut receive: impl FnMut(DeferredCommand, Result<SettingsEffect, BricksError>),
    ) {
        for _ in 0..self.queue.len() {
            let Some((mount, command)) = self.queue.pop_front() else {
                break;
            };
            let outcome = if flow.closed || mount != flow.editor.stamp().mount() {
                Err(BricksError::stale("settings.closed"))
            } else {
                let message = match command {
                    DeferredCommand::Theme(mode) => SettingsMessage::Theme(mode),
                    DeferredCommand::Close => SettingsMessage::Close,
                    DeferredCommand::Save(id) => SettingsMessage::Save(id),
                };
                flow.update(message)
            };
            receive(command, outcome);
        }
        self.frame = flow.projection();
    }
}
