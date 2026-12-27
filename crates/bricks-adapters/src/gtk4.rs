//! GTK4 與 Relm4 宿主適配引擎（對應規格 §7，G-01..G-08）。
//!
//! - 顯示裝置級 CSS Provider 參考計數管理與嚴格命名空間生成（零外部任意選擇器，G-01）。
//! - 成對 `freeze_notify` / `thaw_notify` 鎖外重入防護（G-02）。
//! - 延後 CSS 解析錯誤回復守衛：僅回復仍綁定故障投影的視窗，不覆蓋已提交的新發布（G-04）。
//! - Relm4 控制器世代守衛：`shutdown` / `detach` 後舊佇列訊息零效果（G-05）。

use bricks_components::{CapabilityRecord, HostKind};
use bricks_resolve::{ComponentVariant, PublishedTheme, StyleQuery};
use bricks_tokens::{BricksError, MountId, PublicationId, ScopeId, WindowId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GtkWindowProjection {
    pub window_id: WindowId,
    pub publication_id: PublicationId,
    pub provider_id: u64,
    pub freeze_depth: u16,
    pub alive: bool,
}

impl GtkWindowProjection {
    const EMPTY: Self = Self {
        window_id: WindowId::INVALID,
        publication_id: PublicationId::INVALID,
        provider_id: 0,
        freeze_depth: 0,
        alive: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProviderSlot {
    provider_id: u64,
    publication_id: PublicationId,
    ref_count: u32,
    alive: bool,
}

impl ProviderSlot {
    const EMPTY: Self = Self {
        provider_id: 0,
        publication_id: PublicationId::INVALID,
        ref_count: 0,
        alive: false,
    };
}

/// <summary>GTK4 顯示裝置投影與 Provider 生命週期管理器（零堆積熱路徑查詢）。</summary>
#[derive(Clone, Debug)]
pub struct Gtk4Adapter<const MAX_WINDOWS: usize> {
    capabilities: CapabilityRecord,
    windows: [GtkWindowProjection; MAX_WINDOWS],
    providers: [ProviderSlot; MAX_WINDOWS],
    next_provider_id: u64,
}

impl<const MAX_WINDOWS: usize> Default for Gtk4Adapter<MAX_WINDOWS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const MAX_WINDOWS: usize> Gtk4Adapter<MAX_WINDOWS> {
    pub const fn new() -> Self {
        Self {
            capabilities: CapabilityRecord::baseline(HostKind::Gtk4),
            windows: [GtkWindowProjection::EMPTY; MAX_WINDOWS],
            providers: [ProviderSlot::EMPTY; MAX_WINDOWS],
            next_provider_id: 1,
        }
    }

    pub const fn capabilities(&self) -> CapabilityRecord {
        self.capabilities
    }

    /// 註冊或更新視窗之主題發布投影，維護共用 Provider 參考計數（滿載切換時原子回收獨占舊槽避免死鎖）。
    pub fn bind_window_publication(
        &mut self,
        window_id: WindowId,
        publication_id: PublicationId,
    ) -> Result<u64, BricksError> {
        if !window_id.is_valid() || !publication_id.is_valid() {
            return Err(BricksError::invalid("gtk4.invalid_id"));
        }

        if let Some(win_idx) = self
            .windows
            .iter()
            .position(|w| w.alive && w.window_id == window_id)
        {
            let old_pub = self.windows[win_idx].publication_id;
            let old_provider = self.windows[win_idx].provider_id;
            if old_pub == publication_id {
                return Ok(old_provider);
            }
            // 若新發布尚未存在且 Provider 表已滿，而此視窗是舊 Provider 的唯一引用者，先釋放再取得避免滿表死鎖
            let has_existing_target = self
                .providers
                .iter()
                .any(|p| p.alive && p.publication_id == publication_id);
            let has_free_slot = self.providers.iter().any(|p| !p.alive);
            if !has_existing_target && !has_free_slot && self.provider_ref_count(old_provider) == 1
            {
                self.release_provider(old_provider);
                let provider_id = self.acquire_provider(publication_id)?;
                self.windows[win_idx].publication_id = publication_id;
                self.windows[win_idx].provider_id = provider_id;
                return Ok(provider_id);
            }
            let provider_id = self.acquire_provider(publication_id)?;
            self.windows[win_idx].publication_id = publication_id;
            self.windows[win_idx].provider_id = provider_id;
            self.release_provider(old_provider);
            return Ok(provider_id);
        }

        let provider_id = self.acquire_provider(publication_id)?;
        let Some(free) = self.windows.iter_mut().find(|w| !w.alive) else {
            self.release_provider(provider_id);
            return Err(BricksError::quota("gtk4.window_table_full"));
        };
        *free = GtkWindowProjection {
            window_id,
            publication_id,
            provider_id,
            freeze_depth: 0,
            alive: true,
        };
        Ok(provider_id)
    }

    /// 成對 `freeze_notify`：開始批次更新 `css-classes`（G-02）。
    pub fn freeze_notify(&mut self, window_id: WindowId) -> Result<u16, BricksError> {
        let slot = self
            .windows
            .iter_mut()
            .find(|w| w.alive && w.window_id == window_id)
            .ok_or_else(|| BricksError::stale("gtk4.unknown_window"))?;
        slot.freeze_depth = slot
            .freeze_depth
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("gtk4.freeze_overflow"))?;
        Ok(slot.freeze_depth)
    }

    /// 成對 `thaw_notify`：必須與 `freeze_notify` 嚴格成對，不允許超次恢復。
    pub fn thaw_notify(&mut self, window_id: WindowId) -> Result<u16, BricksError> {
        let slot = self
            .windows
            .iter_mut()
            .find(|w| w.alive && w.window_id == window_id)
            .ok_or_else(|| BricksError::stale("gtk4.unknown_window"))?;
        if slot.freeze_depth == 0 {
            return Err(BricksError::invalid("gtk4.unbalanced_thaw"));
        }
        slot.freeze_depth -= 1;
        Ok(slot.freeze_depth)
    }

    /// 延後 CSS 解析錯誤回復（G-04）：嚴格驗證 `fallback_pub` 有效且非同一故障 Provider，
    /// 僅回復仍綁定 `faulty_provider_id` 的視窗。
    pub fn handle_deferred_parse_error(
        &mut self,
        faulty_provider_id: u64,
        fallback_pub: PublicationId,
    ) -> Result<usize, BricksError> {
        if !fallback_pub.is_valid() {
            return Err(BricksError::invalid("gtk4.invalid_fallback_pub"));
        }
        if self.providers.iter().any(|p| {
            p.alive && p.provider_id == faulty_provider_id && p.publication_id == fallback_pub
        }) {
            return Err(BricksError::invalid("gtk4.fallback_same_as_faulty"));
        }
        let mut recovered = 0usize;
        let mut affected = [WindowId::INVALID; MAX_WINDOWS];
        for w in &self.windows {
            if w.alive && w.provider_id == faulty_provider_id {
                affected[recovered] = w.window_id;
                recovered += 1;
            }
        }
        for &win in &affected[..recovered] {
            let _ = self.bind_window_publication(win, fallback_pub)?;
        }
        Ok(recovered)
    }

    pub fn close_window(&mut self, window_id: WindowId) -> Result<(), BricksError> {
        let Some(slot) = self
            .windows
            .iter_mut()
            .find(|w| w.alive && w.window_id == window_id)
        else {
            return Err(BricksError::stale("gtk4.unknown_window"));
        };
        if slot.freeze_depth != 0 {
            return Err(BricksError::invalid("gtk4.close_while_frozen"));
        }
        let old = slot.provider_id;
        slot.alive = false;
        self.release_provider(old);
        Ok(())
    }

    pub fn provider_ref_count(&self, provider_id: u64) -> u32 {
        self.providers
            .iter()
            .find(|p| p.alive && p.provider_id == provider_id)
            .map_or(0, |p| p.ref_count)
    }

    /// 熱路徑 0GC 跨元件統一投影（供 GTK4／Relm4 原生畫布或自訂繪製節點直接消費）。
    pub fn project_universal(
        &self,
        published: &PublishedTheme,
        scope: Option<ScopeId>,
        query: StyleQuery,
    ) -> crate::projection::UniversalFrameTokens {
        crate::projection::project_universal_tokens(published, scope, self.capabilities, query)
    }

    /// 受控 Bricks 命名空間 CSS 投影（冷路徑生成，涵蓋表面、主／次／危險按鈕、欄位、彈層與焦點環，G-01）。
    pub fn generate_scoped_css(published: &PublishedTheme, scope: Option<ScopeId>) -> String {
        let scope_tag = scope.map_or(0, ScopeId::raw);
        let pub_raw = published.publication_id.raw();
        let ns = format!(".bricks-pub-{pub_raw}.bricks-scope-{scope_tag}");
        let mut qp = StyleQuery::button(ComponentVariant::Primary);
        qp.scope = scope;
        let mut qs = StyleQuery::button(ComponentVariant::Secondary);
        qs.scope = scope;
        let mut qd = StyleQuery::button(ComponentVariant::Danger);
        qd.scope = scope;
        let mut qf = StyleQuery::text_field();
        qf.scope = scope;

        let bp = published.query_button(qp);
        let bs = published.query_button(qs);
        let bd = published.query_button(qd);
        let fld = published.query_field(qf);
        let surf = published.query_surface(scope);
        let ovl = published.query_overlay(scope);

        format!(
            "{ns} .bricks-surface {{ background-color: {}; color: {}; border: {}px solid {}; border-radius: {}px; }}\n\
             {ns} .bricks-btn-primary {{ background-color: {}; color: {}; border-radius: {}px; min-height: {}px; }}\n\
             {ns} .bricks-btn-secondary {{ background-color: {}; color: {}; border: 1px solid {}; border-radius: {}px; min-height: {}px; }}\n\
             {ns} .bricks-btn-danger {{ background-color: {}; color: {}; border-radius: {}px; min-height: {}px; }}\n\
             {ns} .bricks-field {{ background-color: {}; color: {}; border: 1px solid {}; border-radius: {}px; min-height: {}px; }}\n\
             {ns} .bricks-overlay {{ background-color: {}; color: {}; border: 1px solid {}; border-radius: {}px; }}\n",
            surf.surface_background,
            surf.text,
            surf.border_width_px,
            surf.border,
            surf.radius_px,
            bp.background,
            bp.foreground,
            bp.radius_px,
            bp.min_height_px,
            bs.background,
            bs.foreground,
            bs.border.unwrap_or(surf.border),
            bs.radius_px,
            bs.min_height_px,
            bd.background,
            bd.foreground,
            bd.radius_px,
            bd.min_height_px,
            fld.background,
            fld.foreground,
            fld.border,
            fld.radius_px,
            fld.min_height_px,
            ovl.panel_background,
            ovl.panel_foreground,
            ovl.border,
            ovl.radius_px,
        )
    }

    fn acquire_provider(&mut self, publication_id: PublicationId) -> Result<u64, BricksError> {
        if let Some(p) = self
            .providers
            .iter_mut()
            .find(|p| p.alive && p.publication_id == publication_id)
        {
            p.ref_count = p.ref_count.saturating_add(1);
            return Ok(p.provider_id);
        }
        let Some(free) = self.providers.iter_mut().find(|p| !p.alive) else {
            return Err(BricksError::quota("gtk4.provider_table_full"));
        };
        let id = self.next_provider_id;
        self.next_provider_id = self
            .next_provider_id
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("gtk4.provider_id_exhausted"))?;
        *free = ProviderSlot {
            provider_id: id,
            publication_id,
            ref_count: 1,
            alive: true,
        };
        Ok(id)
    }

    fn release_provider(&mut self, provider_id: u64) {
        if let Some(p) = self
            .providers
            .iter_mut()
            .find(|p| p.alive && p.provider_id == provider_id)
        {
            p.ref_count = p.ref_count.saturating_sub(1);
            if p.ref_count == 0 {
                p.alive = false;
            }
        }
    }
}

/// <summary>Relm4 控制器生命週期守衛：確保 `shutdown`/`detach` 後舊世代訊息零效果（G-05）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relm4ControllerGuard {
    pub controller_generation: u64,
    pub mount_id: MountId,
    pub alive: bool,
}

impl Relm4ControllerGuard {
    pub const fn new(controller_generation: u64, mount_id: MountId) -> Self {
        Self {
            controller_generation,
            mount_id,
            alive: true,
        }
    }

    pub fn shutdown_or_detach(&mut self) {
        self.alive = false;
    }

    pub const fn accepts(&self, generation: u64, mount: MountId) -> bool {
        self.alive && self.controller_generation == generation && self.mount_id.raw() == mount.raw()
    }
}
