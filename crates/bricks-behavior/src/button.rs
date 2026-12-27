//! 按鈕外觀狀態正規化與單一在途 UI 動作槽（INV-05、INV-06）。
//!
//! 整合 Ant Design / Arco / Naive UI / shadcn 共同規約：
//! `Disabled > Busy > Pressed > Hover > Idle`，忙碌時保留焦點與尺寸並阻擋重複啟動。

use crate::{ComponentIntent, Runtime};
use bricks_tokens::{ActionId, BricksError, InputId, MountId, RequestId, WindowId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonAppearance {
    Idle,
    Hovered,
    Pressed,
    Busy,
    Disabled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonState {
    pub disabled: bool,
    pub busy: bool,
    pub pressed: bool,
    pub hovered: bool,
    pub focus_visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonPlan {
    pub appearance: ButtonAppearance,
    pub focus_ring: bool,
    pub show_progress: bool,
    pub can_activate: bool,
}

/// <summary>純函式正規化按鈕外觀與啟動資格（0GC）。</summary>
pub const fn resolve_button(state: ButtonState) -> ButtonPlan {
    let appearance = if state.disabled {
        ButtonAppearance::Disabled
    } else if state.busy {
        ButtonAppearance::Busy
    } else if state.pressed {
        ButtonAppearance::Pressed
    } else if state.hovered {
        ButtonAppearance::Hovered
    } else {
        ButtonAppearance::Idle
    };
    ButtonPlan {
        appearance,
        focus_ring: state.focus_visible && !state.disabled,
        show_progress: state.busy && !state.disabled,
        can_activate: !state.disabled && !state.busy,
    }
}

/// <summary>UI 動作槽生命週期：`Free → Reserved → InFlight → Releasing → Free`。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionSlotState {
    Free,
    Reserved { request: RequestId },
    InFlight { request: RequestId },
    Releasing { request: RequestId },
}

/// <summary>確保單一掛載、單一 `ActionId` 同時最多一個在途 UI 操作（INV-06）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionSlot {
    pub mount: MountId,
    pub action: ActionId,
    state: ActionSlotState,
    pointer_pressed: bool,
}

impl ActionSlot {
    pub const fn new(mount: MountId, action: ActionId) -> Self {
        Self {
            mount,
            action,
            state: ActionSlotState::Free,
            pointer_pressed: false,
        }
    }

    pub const fn state(&self) -> ActionSlotState {
        self.state
    }

    pub const fn is_busy(&self) -> bool {
        !matches!(self.state, ActionSlotState::Free)
    }

    /// 指標按下開始：若目前停用或忙碌則拒絕建立按壓手勢。
    pub fn pointer_down(&mut self, disabled: bool) -> bool {
        if disabled || self.is_busy() {
            self.pointer_pressed = false;
            return false;
        }
        self.pointer_pressed = true;
        true
    }

    /// 失焦、停用、模態遮斷或取消手勢時清除按壓，防止延後放開誤觸啟動。
    pub fn cancel_press(&mut self) {
        self.pointer_pressed = false;
    }

    /// 指標放開於有效命中區內：只由同一有效手勢進入共用啟動守門點。
    pub fn pointer_up_activate(
        &mut self,
        inside_hit_box: bool,
        disabled: bool,
        request: RequestId,
    ) -> Result<RequestId, BricksError> {
        let was_pressed = self.pointer_pressed;
        self.pointer_pressed = false;
        if !was_pressed || !inside_hit_box {
            return Err(BricksError::invalid("button.press_cancelled"));
        }
        self.activate(disabled, request)
    }

    /// 鍵盤、輔助技術或驗證通過的指標放開共用單一啟動守門點。
    pub fn activate(
        &mut self,
        disabled: bool,
        request: RequestId,
    ) -> Result<RequestId, BricksError> {
        self.pointer_pressed = false;
        if !self.mount.is_valid() || !self.action.is_valid() || !request.is_valid() {
            return Err(BricksError::invalid("button.invalid_id"));
        }
        if disabled {
            return Err(BricksError::invalid("button.disabled"));
        }
        if self.is_busy() {
            return Err(BricksError::action_busy("button.action_in_flight"));
        }
        self.state = ActionSlotState::InFlight { request };
        Ok(request)
    }

    /// 結案在途動作：僅相符 `RequestId` 可釋放槽位，重複或過期完成零效果（INV-05）。
    pub fn complete(&mut self, request: RequestId) -> bool {
        match self.state {
            ActionSlotState::InFlight { request: current }
            | ActionSlotState::Reserved { request: current }
                if current == request =>
            {
                self.state = ActionSlotState::Free;
                true
            }
            _ => false,
        }
    }

    /// 卸載或顯式取消在途動作：釋放槽位並清除殘留按壓狀態。
    pub fn cancel(&mut self) {
        self.state = ActionSlotState::Free;
        self.pointer_pressed = false;
    }
}

/// <summary>在原始輸入捕捉處取得，同一操作不同宿主通知必須沿用這張票。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActivationTicket {
    instance: u64,
    window: WindowId,
    mount: MountId,
    input: InputId,
}

/// <summary>每個掛載唯一的按鈕擁有者，使用宿主按捕捉順序配發的輸入識別。</summary>
#[derive(Debug)]
pub struct ButtonBinding {
    instance: u64,
    window: WindowId,
    slot: ActionSlot,
    latest: InputId,
    captured: bool,
}

impl ButtonBinding {
    /// <summary>建立新掛載和唯一動作槽，不接受從另一個按鈕複製動作狀態。</summary>
    pub fn mount(
        runtime: &mut Runtime,
        window: WindowId,
        action: ActionId,
    ) -> Result<Self, BricksError> {
        if !action.is_valid() {
            return Err(BricksError::invalid("button.invalid_id"));
        }
        let mount = runtime.mount(window, None)?;
        Ok(Self {
            window,
            instance: runtime.instance,
            slot: ActionSlot::new(mount, action),
            latest: InputId::INVALID,
            captured: false,
        })
    }

    /// <summary>取得當前掛載，供宿主路由事件及卸載。</summary>
    pub const fn mount_id(&self) -> MountId {
        self.slot.mount
    }

    /// <summary>同一掛載最多一條有效輸入鏈。忙碌或停用期間的輸入不可延到下一次啟用才觸發。</summary>
    pub fn capture(
        &mut self,
        input: InputId,
        disabled: bool,
    ) -> Result<ActivationTicket, BricksError> {
        if !input.is_valid() || input <= self.latest {
            return Err(BricksError::stale("button.stale_input"));
        }
        self.latest = input;
        self.captured = false;
        if disabled {
            return Err(BricksError::invalid("button.disabled"));
        }
        if self.slot.is_busy() {
            return Err(BricksError::action_busy("button.action_in_flight"));
        }
        self.captured = true;
        Ok(ActivationTicket {
            instance: self.instance,
            window: self.window,
            mount: self.slot.mount,
            input,
        })
    }

    /// <summary>失焦、停用、模態遮斷或離開後撤銷等待放開的輸入，已接受的意圖仍會交付。</summary>
    pub fn cancel_input(&mut self) {
        self.captured = false;
    }

    /// <summary>消耗原輸入並再次檢查資格。在複本上預留動作，只有意圖入列成功才正式佔用動作槽。</summary>
    pub fn activate(
        &mut self,
        runtime: &mut Runtime,
        ticket: ActivationTicket,
        disabled: bool,
    ) -> Result<RequestId, BricksError> {
        if runtime.instance != self.instance
            || ticket.instance != self.instance
            || !self.captured
            || ticket.window != self.window
            || ticket.mount != self.slot.mount
            || ticket.input != self.latest
        {
            return Err(BricksError::stale("button.stale_input"));
        }
        self.captured = false;
        if disabled {
            return Err(BricksError::invalid("button.disabled"));
        }
        let request = runtime.next_request_id()?;
        let mut next = self.slot;
        next.activate(false, request)?;
        let session = runtime
            .window_mut(self.window)
            .ok_or_else(|| BricksError::stale("window.not_found"))?;
        session.enqueue_intent(ComponentIntent::ButtonActivated {
            window: self.window,
            mount: next.mount,
            action: next.action,
            request,
        })?;
        self.slot = next;
        Ok(request)
    }

    /// <summary>只有當前請求能完成或取消，舊的完成通知不會解鎖新動作。</summary>
    pub fn settle(&mut self, request: RequestId) -> bool {
        self.slot.complete(request)
    }

    /// <summary>查詢是否有已取得交付保障的在途動作。</summary>
    pub const fn is_busy(&self) -> bool {
        self.slot.is_busy()
    }
}
