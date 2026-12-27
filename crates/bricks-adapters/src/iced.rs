//! iced 宿主適配引擎（對應規格 §5，I-01..I-07）。
//!
//! - 單一仲裁點驗證 `(WindowId, MountId, RequestId)` 並按掛載槽位獨立追蹤請求序號（避免跨掛載誤拒，I-01、I-05）。
//! - 統一指標／鍵盤／輔助技術按鈕啟動守門點，補足固定版 `iced_widget::Button` 鍵盤缺口（I-02）。

use bricks_behavior::{ActionSlot, ButtonState, resolve_button};
use bricks_components::{CapabilityRecord, HostKind};
use bricks_tokens::{ActionId, BricksError, MountId, RequestId, WindowId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationSource {
    PointerReleaseInside,
    PointerReleaseOutside,
    KeyboardEnterOrSpace,
    AssistivePress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArbitratedEnvelope {
    pub window: WindowId,
    pub mount: MountId,
    pub request: RequestId,
    pub action: ActionId,
}

const ICED_MOUNT_WATERMARK_SLOTS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MountRequestWatermark {
    mount: MountId,
    last_request: u64,
    used: bool,
}

impl MountRequestWatermark {
    const EMPTY: Self = Self {
        mount: MountId::INVALID,
        last_request: 0,
        used: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IcedAdapter {
    capabilities: CapabilityRecord,
    window: WindowId,
    alive: bool,
    mount_watermarks: [MountRequestWatermark; ICED_MOUNT_WATERMARK_SLOTS],
    retired_through: u64,
}

impl IcedAdapter {
    pub const fn new(window: WindowId) -> Self {
        Self {
            capabilities: CapabilityRecord::baseline(HostKind::Iced),
            window,
            alive: window.is_valid(),
            mount_watermarks: [MountRequestWatermark::EMPTY; ICED_MOUNT_WATERMARK_SLOTS],
            retired_through: 0,
        }
    }

    pub fn try_new(window: WindowId) -> Result<Self, BricksError> {
        if !window.is_valid() {
            return Err(BricksError::invalid("iced.invalid_window_id"));
        }
        Ok(Self::new(window))
    }

    pub const fn window_id(&self) -> WindowId {
        self.window
    }

    pub const fn is_alive(&self) -> bool {
        self.alive
    }

    pub const fn capabilities(&self) -> CapabilityRecord {
        self.capabilities
    }

    pub fn close_window(&mut self) {
        self.alive = false;
    }

    /// <summary>批次卸載已結束的掛載前綴，僅在宿主確認該區間已全部終止後呼叫。</summary>
    pub fn retire_through(&mut self, last: MountId) -> Result<(), BricksError> {
        if !self.alive || !last.is_valid() || last.raw() <= self.retired_through {
            return Err(BricksError::stale("iced.retired_mount"));
        }
        self.retired_through = last.raw();
        for slot in &mut self.mount_watermarks {
            if slot.used && slot.mount.raw() <= self.retired_through {
                *slot = MountRequestWatermark::EMPTY;
            }
        }
        Ok(())
    }

    /// 統一啟動守門點（I-02）：指標區外放開取消，鍵盤／輔助／區內放開皆經同一 `ActionSlot` 資格檢查。
    /// 請求序號嚴格按 `MountId` 獨立單調遞增，不跨掛載誤拒合法並發請求。
    pub fn arbitrate_button_activation(
        &mut self,
        slot: &mut ActionSlot,
        window: WindowId,
        request: RequestId,
        source: ActivationSource,
        disabled: bool,
        modal_blocked: bool,
    ) -> Result<Option<ArbitratedEnvelope>, BricksError> {
        if !self.alive || !self.window.is_valid() || window != self.window {
            return Err(BricksError::stale("iced.window_closed_or_mismatch"));
        }
        if !slot.mount.is_valid() || !request.is_valid() {
            return Err(BricksError::stale("iced.invalid_mount_or_request"));
        }
        if slot.mount.raw() <= self.retired_through {
            return Err(BricksError::stale("iced.retired_mount"));
        }
        let mount_idx = self
            .mount_watermarks
            .iter()
            .position(|w| w.used && w.mount == slot.mount);
        if let Some(idx) = mount_idx
            && request.raw() <= self.mount_watermarks[idx].last_request
        {
            return Err(BricksError::stale("iced.stale_request"));
        }
        if modal_blocked || source == ActivationSource::PointerReleaseOutside {
            return Ok(None);
        }
        let plan = resolve_button(ButtonState {
            disabled,
            busy: slot.is_busy(),
            pressed: false,
            hovered: false,
            focus_visible: source == ActivationSource::KeyboardEnterOrSpace,
        });
        if !plan.can_activate {
            return Ok(None);
        }
        // 容量不足時不可驅逐仍存活的掛載，否則重播舊序號可以再次觸發動作。
        // 先保證有儲存空間，再啟動動作，避免留下無法結案的在途槽。
        let index = mount_idx
            .or_else(|| self.mount_watermarks.iter().position(|w| !w.used))
            .ok_or_else(|| BricksError::quota("iced.mount_table_full"))?;
        slot.activate(disabled, request)?;
        self.mount_watermarks[index] = MountRequestWatermark {
            mount: slot.mount,
            last_request: request.raw(),
            used: true,
        };
        Ok(Some(ArbitratedEnvelope {
            window,
            mount: slot.mount,
            request,
            action: slot.action,
        }))
    }

    /// 熱路徑 0GC 跨元件統一投影（供 iced 自訂 `widget::Style` 閉包零配置讀取）。
    pub fn project_universal(
        &self,
        published: &bricks_resolve::PublishedTheme,
        scope: Option<bricks_tokens::ScopeId>,
        query: bricks_resolve::StyleQuery,
    ) -> crate::projection::UniversalFrameTokens {
        crate::projection::project_universal_tokens(published, scope, self.capabilities, query)
    }
}
