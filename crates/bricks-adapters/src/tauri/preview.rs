//! 原生端核對預覽與指示器。繪製只拿到裝飾圖層資料，不複製來源節點。
use super::{TauriBridge, TauriBridgePhase};
use bricks_behavior::{DropBounds, IndicatorGeometry, ManipulationEngine};
use bricks_resolve::{ComponentVariant, PublishedTheme, StyleQuery};
use bricks_tokens::{
    BricksError, Color, Direction, EnvironmentRevision, GeometryRevision, ManipulationId, PageId,
    PublicationId, ScopeId, WindowId,
};

/// <summary>外觀覆寫僅限顏色，不能改變門檻、資格、幾何或提交條件。</summary>
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DragStylePatch {
    pub indicator: Option<Color>,
    pub handle: Option<Color>,
}

/// <summary>原生側保留的繪圖票，只能經由對應視窗交付。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DragPaint {
    window: WindowId,
    page: PageId,
    publication: PublicationId,
    environment: EnvironmentRevision,
    manipulation: ManipulationId,
    geometry: GeometryRevision,
    epoch: u64,
    visual: DragVisual,
}

/// <summary>只將繪製所需資料交給裝飾圖層。沒有節點識別、輸入事件、焦點或輔助樹掛載。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DragVisual {
    pub surface: Color,
    pub text: Color,
    pub direction: Direction,
    pub line: Color,
    pub handle: Color,
    pub indicator: Option<IndicatorGeometry>,
}

impl<const N: usize> TauriBridge<N> {
    /// <summary>原生視窗可在重載後檢查捕捉與清理狀態。</summary>
    pub fn drag_state(&self) -> &ManipulationEngine {
        &self.drag
    }

    /// <summary>在原生端驗證輸入後取得引擎，每次輸入先使排隊的繪圖失效，包含同一目標上的移動。</summary>
    pub fn drag_input(&mut self, page: PageId) -> Result<&mut ManipulationEngine, BricksError> {
        if self.active_page_id() != Some(page)
            || self.stable_pub.is_none()
            || self.phase != TauriBridgePhase::Stable
        {
            return Err(BricksError::stale("tauri.drag_page"));
        }
        self.retire_paint()?;
        Ok(&mut self.drag)
    }

    /// <summary>換色期間仍允許失焦、卸載與遺失放開立即清理，不接受舊頁代為取消。</summary>
    pub fn cancel_drag(&mut self, page: PageId, id: ManipulationId) -> bool {
        self.active_page_id() == Some(page) && self.drag.cancel(Some(id)).is_some()
    }

    /// <summary>識別耗盡時結束操作，不允許上一張票因回繞而重新可用。</summary>
    fn retire_paint(&mut self) -> Result<(), BricksError> {
        let Some(next) = self.paint_epoch.checked_add(1) else {
            self.drag.cancel(None);
            return Err(BricksError::quota("tauri.drag_paint_exhausted"));
        };
        self.paint_epoch = next;
        Ok(())
    }

    /// <summary>從來源作用域讀取已確認的主題。無目標時仍可預覽，過期目標或錯誤的量測不產生繪圖票。</summary>
    pub fn prepare_drag_paint(
        &mut self,
        id: ManipulationId,
        geometry: GeometryRevision,
        target: Option<(u64, DropBounds)>,
        theme: &PublishedTheme,
        scope: Option<ScopeId>,
        patch: DragStylePatch,
    ) -> Option<DragPaint> {
        let page = self.active_page_id()?;
        if self.phase != TauriBridgePhase::Stable
            || self.stable_pub != Some((theme.publication_id, theme.environment_revision))
            || !self.drag.can_preview(id, geometry)
        {
            return None;
        }
        let indicator = match target {
            Some((key, bounds)) => Some(self.drag.indicator(id, key, bounds)?),
            None if self.drag.drag_target(id, geometry).is_none() => None,
            None => return None,
        };
        let surface = theme.query_surface(scope);
        let mut query = StyleQuery::button(ComponentVariant::Primary);
        query.scope = scope;
        let accent = theme.query_button(query).background;
        self.retire_paint().ok()?;
        Some(DragPaint {
            window: self.window_id,
            page,
            publication: theme.publication_id,
            environment: theme.environment_revision,
            manipulation: id,
            geometry,
            epoch: self.paint_epoch,
            visual: DragVisual {
                surface: surface.surface_background,
                text: surface.text,
                direction: theme.appearance.direction,
                indicator,
                line: patch.indicator.unwrap_or(accent),
                handle: patch.handle.unwrap_or(accent),
            },
        })
    }

    /// <summary>繪製前再核對當前頁、發布、操作及最後一輪輸入。只有最新的票能交付一次。</summary>
    pub fn deliver_drag_paint(&mut self, paint: DragPaint, draw: impl FnOnce(DragVisual)) -> bool {
        if self.phase != TauriBridgePhase::Stable
            || self.window_id != paint.window
            || self.active_page_id() != Some(paint.page)
            || self.stable_pub != Some((paint.publication, paint.environment))
            || self.paint_epoch != paint.epoch
            || !self.drag.can_preview(paint.manipulation, paint.geometry)
            || self.retire_paint().is_err()
        {
            return false;
        }
        draw(paint.visual);
        true
    }
}
