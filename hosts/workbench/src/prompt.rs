//! 工作台只允許一個業務提問，同一筆操作可在不同宿主上以原生視窗或畫面內模態呈現。
//! 這裡管理回覆資格。宿主負責顯示時機、實體捲動鎖、原生焦點及退場清理。
use super::*;
use bricks_behavior::{
    DismissPolicy, DismissReason, FocusScope, LayerClass, Modality, OpenOverlayRequest,
    OverlayKind, ScrollPolicy,
    overlay::dialog::{
        Content, DialogDismiss, DialogTicket, DismissOutcome, DismissReport, FocusChoices, Origin,
        OverlayStack, ReleaseRoute, Restore,
    },
};
use bricks_tokens::{GeometryRevision, MountId, OverlayId};

/// <summary>完整識別包含工作台及這次開啟世代。僅在已綁定視窗的傳輸通道使用局部編號。</summary>
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PromptId(DialogTicket);

impl PromptId {
    /// <summary>給同一視窗的原生控制項和網頁投影使用。不同工作台允許具有相同局部編號。</summary>
    pub fn raw(self) -> u64 {
        self.0.open().overlay_id.raw()
    }
}

/// <summary>目標已按最新工作台核對。宿主須另外確認實體目標尚可互動。</summary>
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PromptTarget {
    Control(MountId),
    Field,
}

/// <summary>延遲輸入帶上視窗、最近一次提問和開關狀態，取消後也不能重播開啟前的事件。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InputStamp {
    instance: u64,
    generation: u64,
    modal: bool,
}

impl PromptTarget {
    /// <summary>供桌面範例在實際讀回目標後輸出證據，讓驗證器核對操作與次序。</summary>
    pub fn trace_probe(self, host: &str, accepted: bool) {
        let answer = if accepted { "確認" } else { "取消" };
        match self {
            Self::Control(id) => println!("提問復焦 {host} {answer} 掛載 {}", id.raw()),
            Self::Field => println!("提問復焦 {host} {answer} 主欄位"),
        }
    }
}

#[derive(Debug)]
pub(super) struct Prompts {
    stack: OverlayStack<bool, 1>,
    handoff: Option<(PromptId, MountId)>,
    positive: bool,
    generation: u64,
}

impl Prompts {
    /// <summary>每個工作台擁有獨立的單一提問位置，禁止拿另一扇視窗的同號票來回覆。</summary>
    pub(super) fn new() -> Result<Self, BricksError> {
        Ok(Self {
            stack: OverlayStack::new()?,
            handoff: None,
            positive: false,
            generation: 0,
        })
    }

    /// <summary>建立一次提問的業務識別與預設取消選項。原生宿主另有各自的可見性與資源生命週期。</summary>
    pub(super) fn open(
        &mut self,
        overlay_id: OverlayId,
        origin: u64,
    ) -> Result<PromptId, BricksError> {
        let geometry = GeometryRevision::try_from(1)?;
        let source = MountId::try_from(origin)?;
        // 提問在來源控制項所在的原生範圍內呈現，不另建第二個互動堆疊。
        let ticket = self.stack.prepare_overlay(
            OpenOverlayRequest {
                overlay_id,
                trigger_mount: Some(source),
                source_scope: None,
                kind: OverlayKind::Dialog,
                modality: Modality::Modal,
                focus_scope: FocusScope::Trap,
                dismiss: DismissPolicy {
                    escape: true,
                    outside_pointer: false,
                    interceptable: false,
                },
                scroll: ScrollPolicy::Ignore,
                layer: LayerClass::Dialog,
                opening_input: None,
                geometry_revision: geometry,
            },
            Origin::native(source, source),
            Content::Interactive,
        )?;
        if !self.stack.positioned(ticket, geometry) || !self.stack.activate(ticket) {
            self.stack.force(ticket);
            self.stack.released(ticket, ReleaseRoute::Forced);
            return Err(BricksError::stale("prompt.activation"));
        }
        self.positive = false;
        self.handoff = None;
        self.generation = overlay_id.raw();
        Ok(PromptId(ticket))
    }

    /// <summary>業務回覆先凍結並取出一次，關閉業務模態後才交給寫檔或還原流程。</summary>
    pub(super) fn finish(&mut self, id: PromptId, answer: bool) -> Result<(), BricksError> {
        let key = id.0;
        let input = DialogDismiss {
            reason: if answer {
                DismissReason::Programmatic
            } else {
                DismissReason::Cancel
            },
            input: None,
            pointer: None,
            geometry: GeometryRevision::try_from(1)?,
            composing: false,
        };
        if self.stack.request_checked(key, input, answer)?
            != DismissReport::Current(DismissOutcome::Accepted)
            || self
                .stack
                .take_intent(key)
                .is_none_or(|intent| intent.value != answer)
            || !self.stack.handoff(key)
        {
            return Err(BricksError::stale("prompt.stale"));
        }
        self.handoff = match self
            .stack
            .restore_focus(key, true, true, FocusChoices::default())
        {
            Restore::Target(target) => Some((id, target)),
            _ => None,
        };
        self.stack.released(key, ReleaseRoute::Exit);
        self.positive = false;
        Ok(())
    }

    /// <summary>關窗或卸載時清理尚未取得答覆的業務提問，不代替使用者作選擇。</summary>
    pub(super) fn retire(&mut self) {
        self.handoff = None;
        self.positive = false;
        if let Some(ticket) = self.stack.top() {
            self.stack.force(ticket);
            self.stack.released(ticket, ReleaseRoute::Forced);
        }
    }

    /// <summary>明細、命令面板和業務提問共用視窗內的編號來源。三類都必須令先前背景事件失效。</summary>
    pub(super) fn begin_overlay(&mut self, id: OverlayId) {
        self.generation = id.raw();
        self.handoff = None;
    }

    /// <summary>以完整視窗及世代確認公開模型仍然對應當前業務提問。</summary>
    pub(super) fn accepts(&self, id: PromptId) -> bool {
        self.stack.accepts(id.0)
    }
}

impl Workbench {
    /// <summary>實體控制項和鍵盤訂閱在建構時取樣，回呼在改焦點或文字前重新核對。</summary>
    pub fn input_stamp(&self) -> InputStamp {
        InputStamp {
            instance: self.instance,
            generation: self.prompts.generation,
            modal: self.overlay_open(),
        }
    }
    /// <summary>新的背景輸入優先於未取走的舊復焦。</summary>
    pub(super) fn resume_input(&mut self) {
        self.prompts.handoff = None;
    }
    /// <summary>選項傳輸只需增加局部世代，原協定已包含工作台識別。</summary>
    pub(super) fn prompt_generation(&self) -> u64 {
        self.prompts.generation
    }

    /// <summary>只在目前提問內切換兩個動作。組字中及過期按鍵不改動新提問。</summary>
    pub fn prompt_tab(&mut self, id: PromptId) -> bool {
        if !self.enabled(Action::Reply(id, false)) || self.settings.form.is_composing() {
            return false;
        }
        self.prompts.positive = !self.prompts.positive;
        true
    }

    /// <summary>用於自行管理鍵盤導覽的宿主，舊提問不會得到新視窗的選擇。</summary>
    pub fn prompt_positive(&self, id: PromptId) -> Option<bool> {
        self.enabled(Action::Reply(id, false))
            .then_some(self.prompts.positive)
    }

    /// <summary>已回覆時才交接一次。原觸發掛載在作答後可能停用，這時回到主要編輯器。</summary>
    pub fn take_prompt_target(&mut self, id: PromptId, owned: bool) -> Option<PromptTarget> {
        let (_, origin) = self.prompts.handoff.filter(|(key, _)| *key == id)?;
        self.prompts.handoff = None;
        if !owned || !self.accepts_input() || self.prompt.is_some() {
            return None;
        }
        let enabled = self
            .groups()
            .into_iter()
            .flat_map(|g| g.controls)
            .any(|c| c.key == origin && c.enabled);
        Some(if enabled {
            PromptTarget::Control(origin)
        } else {
            PromptTarget::Field
        })
    }

    /// <summary>關窗及頁面重載取消未結提問與延遲焦點，禁止再次使用舊匯出票。</summary>
    pub fn retire_prompt(&mut self) {
        if self.prompt.is_some() || self.closing {
            self.clear_visual();
        }
        self.palette = None;
        self.detail = None;
        self.prompts.retire();
        self.prompt = None;
        self.export_ticket = None;
    }

    /// <summary>已結案時應為零，不包含宿主尚待回收的實體物件。</summary>
    pub fn pending_prompts(&self) -> usize {
        self.prompts.stack.occupied()
    }
}
