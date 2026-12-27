//! egui 宿主適配投影引擎（對應規格 §4，E-01..E-07）。
//!
//! - 區域品牌作用域嚴格採 LIFO 堆疊（`push_scope` / `pop_scope`），離開區域自動還原不污染全域（E-04）。
//! - 缺乏毛玻璃能力時依 `CapabilityRecord::fallback_glass_to_flat` 確定性降級為平實高對比表面。
//! - 所有每幀查詢與投影完全零堆積配置（0GC）。

use bricks_components::{CapabilityRecord, HostKind};
use bricks_resolve::{AssembledStyle, PublishedTheme, StyleQuery};
use bricks_tokens::{
    BricksError, Color, EnvironmentRevision, PublicationId, ScopeId, SurfaceStyle,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EguiStyleProjection {
    pub publication_id: PublicationId,
    pub environment_revision: EnvironmentRevision,
    pub effective_surface: SurfaceStyle,
    pub background: Color,
    pub foreground: Color,
    pub border: Option<Color>,
    pub focus_ring: Option<Color>,
    pub rounding_px: u16,
    pub min_height_px: u16,
}

#[derive(Clone, Debug)]
pub struct EguiAdapter<const MAX_SCOPE_DEPTH: usize> {
    capabilities: CapabilityRecord,
    scope_stack: [Option<ScopeId>; MAX_SCOPE_DEPTH],
    depth: usize,
    alive: bool,
}

impl<const MAX_SCOPE_DEPTH: usize> Default for EguiAdapter<MAX_SCOPE_DEPTH> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const MAX_SCOPE_DEPTH: usize> EguiAdapter<MAX_SCOPE_DEPTH> {
    pub const fn new() -> Self {
        Self {
            capabilities: CapabilityRecord::baseline(HostKind::Egui),
            scope_stack: [None; MAX_SCOPE_DEPTH],
            depth: 0,
            alive: true,
        }
    }

    pub const fn is_alive(&self) -> bool {
        self.alive
    }

    /// 視窗關閉時立即進入單一終態並清空殘留作用域堆疊（E-05）。
    pub fn close_window(&mut self) {
        self.alive = false;
        self.scope_stack.fill(None);
        self.depth = 0;
    }

    /// 檢查異步回呼是否仍可交付（視窗關閉後拒收，E-05）。
    pub const fn accepts_callback(&self, mount: bricks_tokens::MountId) -> bool {
        self.alive && mount.is_valid()
    }

    pub const fn capabilities(&self) -> CapabilityRecord {
        self.capabilities
    }

    pub const fn current_scope(&self) -> Option<ScopeId> {
        if self.depth == 0 {
            None
        } else {
            self.scope_stack[self.depth - 1]
        }
    }

    pub const fn scope_depth(&self) -> usize {
        self.depth
    }

    /// 進入區域品牌作用域（對應 `Ui::set_style` 邊界，E-04）。
    pub fn push_scope(&mut self, scope: ScopeId) -> Result<(), BricksError> {
        if !scope.is_valid() {
            return Err(BricksError::invalid("egui.invalid_scope"));
        }
        if self.depth >= MAX_SCOPE_DEPTH {
            return Err(BricksError::quota("egui.scope_stack_overflow"));
        }
        self.scope_stack[self.depth] = Some(scope);
        self.depth += 1;
        Ok(())
    }

    /// 離開區域品牌作用域並精確還原上一層作用域（LIFO 不變量）。
    pub fn pop_scope(&mut self, expected: ScopeId) -> Result<(), BricksError> {
        if self.depth == 0 {
            return Err(BricksError::invalid("egui.scope_stack_underflow"));
        }
        if self.scope_stack[self.depth - 1] != Some(expected) {
            return Err(BricksError::invalid("egui.scope_pop_mismatch"));
        }
        self.depth -= 1;
        self.scope_stack[self.depth] = None;
        Ok(())
    }

    /// 熱路徑 0GC 樣式投影：自動套用目前區域作用域與 `fallback_glass_to_flat` 降級策略。
    pub fn project_button(
        &self,
        published: &PublishedTheme,
        mut query: StyleQuery,
    ) -> EguiStyleProjection {
        if query.scope.is_none() {
            query.scope = self.current_scope();
        }
        let assembled: AssembledStyle = published.query(query);
        let surface = if assembled.surface_style == SurfaceStyle::Glass
            && self.capabilities.fallback_glass_to_flat
        {
            SurfaceStyle::Flat
        } else {
            assembled.surface_style
        };
        EguiStyleProjection {
            publication_id: published.publication_id,
            environment_revision: published.environment_revision,
            effective_surface: surface,
            background: assembled.button.background,
            foreground: assembled.button.foreground,
            border: assembled.button.border,
            focus_ring: assembled.button.focus_ring,
            rounding_px: assembled.button.radius_px,
            min_height_px: assembled.button.min_height_px,
        }
    }

    /// 熱路徑 0GC 跨元件統一投影（自動套用目前 LIFO 區域作用域與降級策略）。
    pub fn project_universal(
        &self,
        published: &PublishedTheme,
        query: StyleQuery,
    ) -> crate::projection::UniversalFrameTokens {
        crate::projection::project_universal_tokens(
            published,
            self.current_scope(),
            self.capabilities,
            query,
        )
    }
}
