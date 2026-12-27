//! 表單與驗證工作屬於一次頁面掛載。重新整理時撤銷畫面權限，已交付的業務仍由應用持有。
use super::{TauriBridge, TauriBridgePhase};
use bricks_behavior::FormEngine;
use bricks_tokens::{BricksError, MountId, PageId, WindowId};
use core::fmt;
use core::sync::atomic::{AtomicU64, Ordering};

// 不同視窗執行期的首個頁面可能同號。冷掛載共用單調序號，輸入只比對整數。
static NEXT_FORM_PAGE: AtomicU64 = AtomicU64::new(1);

/// <summary>原生端持有的頁面表單。欄位狀態只能經目前視窗和頁面借用，不能靠相同的欄位鍵重新連接舊資料。</summary>
pub struct PageForm<const N: usize> {
    window: WindowId,
    page: PageId,
    engine: FormEngine<N>,
    epoch: u64,
}

impl<const N: usize> fmt::Debug for PageForm<N> {
    /// <summary>只輸出掛載範圍，不輸出驗證資料或頁面憑據。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PageForm")
            .field("window", &self.window)
            .field("page", &self.page)
            .field("mount", &self.engine.form_mount)
            .finish_non_exhaustive()
    }
}

impl<const M: usize> TauriBridge<M> {
    /// <summary>只在頁面首次基準已確認後建立表單。重載必須重新建立，保留舊工作僅供歸還應用資源。</summary>
    pub fn mount_form<const N: usize>(
        &mut self,
        page: PageId,
        mount: MountId,
    ) -> Result<PageForm<N>, BricksError> {
        if !mount.is_valid() {
            return Err(BricksError::invalid("form.invalid_mount"));
        }
        self.form_page(page)?;
        let epoch = match self.form_epoch {
            Some(id) => id,
            None => {
                let id = NEXT_FORM_PAGE
                    .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
                    .map_err(|_| BricksError::quota("tauri.form_epoch_exhausted"))?;
                self.form_epoch = Some(id);
                id
            }
        };
        Ok(PageForm {
            window: self.window_id,
            page,
            epoch,
            engine: FormEngine::new(mount),
        })
    }

    /// <summary>在原生端核對過輸入後使用。讀取、驗證回覆與交付使用相同的頁面範圍，借用期間不得重載。換色過渡中先保留結果，穩定後再試。</summary>
    pub fn form_input<'a, const N: usize>(
        &'a self,
        page: PageId,
        form: &'a mut PageForm<N>,
    ) -> Result<&'a mut FormEngine<N>, BricksError> {
        if form.window != self.window_id || form.page != page || self.form_epoch != Some(form.epoch)
        {
            return Err(BricksError::stale("tauri.form_page"));
        }
        self.form_page(page)?;
        Ok(&mut form.engine)
    }

    /// <summary>先檢查本次掛載，將可稍後重試的外觀過渡與永久失效的舊頁分開。</summary>
    fn form_page(&self, page: PageId) -> Result<(), BricksError> {
        if self.active_page_id() != Some(page) || self.phase == TauriBridgePhase::Degraded {
            return Err(BricksError::stale("tauri.form_page"));
        }
        if self.phase != TauriBridgePhase::Stable || self.stable_pub.is_none() {
            return Err(BricksError::action_busy("tauri.form_publish"));
        }
        Ok(())
    }
}
