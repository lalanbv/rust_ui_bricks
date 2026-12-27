//! GPUI 宿主適配引擎（對應規格 §6，P-01..P-07）。
//!
//! - 持久 `Entity` 世代與弱引用過期幀過濾，避免元素每幀重建造成狀態遺失或釋放後回呼污染（P-01、P-05）。
//! - 文字塑形前瞻路由器：嚴格防止 ASCII 與 Unicode 換行字元進入會 panic 的 `shape_line`，並在字型未就緒時改走核准替代（P-02）。
//! - `UniformList` 等高契約驗證：字型或欄寬改變即標示須重新量測（P-03）。

use bricks_components::{CapabilityRecord, HostKind};
use bricks_tokens::{BricksError, EnvironmentRevision, MountId, WindowId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextShapeRoute {
    SingleLine,
    MultiLine,
    ApprovedFallback,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuiEntityToken {
    pub window: WindowId,
    pub mount: MountId,
    pub entity_generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UniformListGuard {
    pub row_height_px: u32,
    pub env_revision: EnvironmentRevision,
    pub container_width_px: u32,
}

impl UniformListGuard {
    pub const fn is_measurement_valid(
        &self,
        current_env: EnvironmentRevision,
        current_width_px: u32,
    ) -> bool {
        self.row_height_px > 0
            && self.env_revision.raw() == current_env.raw()
            && self.container_width_px == current_width_px
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuiAdapter {
    capabilities: CapabilityRecord,
    window: WindowId,
    alive: bool,
}

impl GpuiAdapter {
    pub const fn new(window: WindowId) -> Self {
        Self {
            capabilities: CapabilityRecord::baseline(HostKind::Gpui),
            window,
            alive: window.is_valid(),
        }
    }

    pub fn try_new(window: WindowId) -> Result<Self, BricksError> {
        if !window.is_valid() {
            return Err(BricksError::invalid("gpui.invalid_window_id"));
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

    /// 單向終態釋放視窗，封裝 `alive` 禁止外部復活已關閉視窗。
    pub fn release_window(&mut self) {
        self.alive = false;
    }

    /// 檢核弱實體幀回呼或背景結果是否仍有效（拒絕無效 ID 與 0 世代，P-05）。
    pub const fn accepts_entity_callback(
        &self,
        expected: GpuiEntityToken,
        incoming: GpuiEntityToken,
    ) -> bool {
        self.alive
            && self.window.is_valid()
            && incoming.window.is_valid()
            && incoming.mount.is_valid()
            && incoming.entity_generation != 0
            && incoming.window.raw() == self.window.raw()
            && expected.window.raw() == incoming.window.raw()
            && expected.mount.raw() == incoming.mount.raw()
            && expected.entity_generation == incoming.entity_generation
    }

    /// GPUI 文字塑形安全路由器（P-02）：攔截所有 ASCII 與 Unicode 換行符（`\n`, `\r`, U+0085, U+2028, U+2029）。
    pub fn route_text_shaping(text: &str, font_ready: bool) -> Result<TextShapeRoute, BricksError> {
        if !font_ready {
            return Ok(TextShapeRoute::ApprovedFallback);
        }
        if text
            .chars()
            .any(|c| matches!(c, '\n' | '\r' | '\u{0085}' | '\u{2028}' | '\u{2029}'))
        {
            Ok(TextShapeRoute::MultiLine)
        } else {
            Ok(TextShapeRoute::SingleLine)
        }
    }

    /// 熱路徑 0GC 跨元件統一投影（保留 GPUI 毛玻璃與 Bento 表面能力，不提前降級）。
    pub fn project_universal(
        &self,
        published: &bricks_resolve::PublishedTheme,
        scope: Option<bricks_tokens::ScopeId>,
        query: bricks_resolve::StyleQuery,
    ) -> crate::projection::UniversalFrameTokens {
        crate::projection::project_universal_tokens(published, scope, self.capabilities, query)
    }
}
