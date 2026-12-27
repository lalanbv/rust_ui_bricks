//! 頁面原生端擁有一個互動堆疊。每頁最多八個在途世代，業務值只保存原生端的動作識別。
use super::{BricksError, PageId, TauriBridge, TauriBridgePhase};
use bricks_behavior::overlay::dialog::OverlayStack;

pub type PageOverlays = OverlayStack<u64, 8>;

impl<const N: usize> TauriBridge<N> {
    /// <summary>由原生端在訊息來源核對後呼叫。每次重新借用皆核對頁面和基準，借用期間不允許重載。</summary>
    pub fn page_overlays(&mut self, page: PageId) -> Result<&mut PageOverlays, BricksError> {
        if self.active_page_id() != Some(page)
            || self.phase != TauriBridgePhase::Stable
            || self.stable_pub.is_none()
        {
            return Err(BricksError::stale("tauri.overlay_page"));
        }
        if self.overlay_page != Some(page) {
            if self.overlays.as_ref().is_some_and(|s| s.occupied() != 0) {
                return Err(BricksError::action_busy("tauri.overlay_retiring"));
            }
            self.overlays = Some(PageOverlays::new()?);
            self.overlay_page = Some(page);
        }
        self.overlays
            .as_mut()
            .ok_or_else(|| BricksError::stale("tauri.overlay_missing"))
    }

    /// <summary>僅原生清理流程可借用封存中的舊堆疊。取回已核准的動作一次，不能重新開啟、聚焦或向新頁重送。</summary>
    pub fn retired_overlays(&mut self) -> Option<&mut PageOverlays> {
        if self.overlay_page.is_some() {
            return None;
        }
        self.overlays.as_mut()
    }
}
