//! 列表狀態留在原生端。重載只接續已發布的資料，舊頁的核准、動作與查詢權限全部撤回。
use super::{TauriBridge, TauriBridgePhase};
use crate::list::{RowPublication, publish};
use bricks_components::list::ListStore;
use bricks_tokens::{
    BricksError, CollectionId, EnvironmentRevision, MountId, PageId, PublicationId, WindowId,
};

/// <summary>頁面憑據由現有橋接層核對。長期保存的列表不持有憑據或前端的選取副本。</summary>
#[derive(Debug)]
pub struct PageList<const N: usize> {
    window: WindowId,
    lineage: u64,
    page: PageId,
    mount: MountId,
    instance: u64,
    store: ListStore<u64, N>,
    sequence: u64,
    pending: Option<PageRow>,
}

/// <summary>原生端保留一份最後送出且尚未確認的列。每份確認只結束一次呈現，不代表伺服器回覆或業務交付。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageRow {
    pub page: PageId,
    pub mount: MountId,
    pub instance: u64,
    pub sequence: u64,
    pub appearance: (PublicationId, EnvironmentRevision),
    pub publication: RowPublication,
}

impl<const M: usize> TauriBridge<M> {
    /// <summary>只在首份基準完成後建立列表，跨執行期同號頁面由獨立掛載序號區分。</summary>
    pub fn mount_list<const N: usize>(
        &mut self,
        page: PageId,
        mount: MountId,
        collection: CollectionId,
    ) -> Result<PageList<N>, BricksError> {
        self.list_ready(page)?;
        if !mount.is_valid() || !collection.is_valid() {
            return Err(BricksError::invalid("list.invalid_mount"));
        }
        let mut store = ListStore::new(collection);
        let instance = store.remount()?;
        let lineage = *self.list_lineage.get_or_insert(instance);
        Ok(PageList {
            window: self.window_id,
            lineage,
            page,
            mount,
            instance,
            store,
            sequence: 0,
            pending: None,
        })
    }
    /// <summary>只准同一橋接器接續自身的穩定資料，原頁重播不會重新取得新權限。</summary>
    pub fn restore_list<const N: usize>(
        &self,
        page: PageId,
        list: &mut PageList<N>,
    ) -> Result<(), BricksError> {
        self.list_ready(page)?;
        if list.window != self.window_id
            || Some(list.lineage) != self.list_lineage
            || page == list.page
        {
            return Err(BricksError::stale("tauri.list_page"));
        }
        list.instance = list.store.remount()?;
        list.page = page;
        list.sequence = 0;
        list.pending = None;
        Ok(())
    }
    /// <summary>外部輸入須先經既有訊息標頭、序號及內容核對。借用期間不能重載，新輸入使尚未確認的畫面失效。</summary>
    pub fn list_input<'a, const N: usize>(
        &'a self,
        page: PageId,
        list: &'a mut PageList<N>,
    ) -> Result<&'a mut ListStore<u64, N>, BricksError> {
        self.list_page(page, list)?;
        list.pending = None;
        Ok(&mut list.store)
    }
    /// <summary>同一掛載只保留最新一次待確認呈現。失敗不消耗序號。</summary>
    pub fn publish_row<const N: usize>(
        &self,
        page: PageId,
        list: &mut PageList<N>,
        key: u64,
    ) -> Result<PageRow, BricksError> {
        let appearance = self.list_page(page, list)?;
        let publication = publish(&list.store, key)?;
        let sequence = list
            .sequence
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("list.sequence_exhausted"))?;
        let row = PageRow {
            page,
            mount: list.mount,
            instance: list.instance,
            sequence,
            appearance,
            publication,
        };
        list.sequence = sequence;
        list.pending = Some(row);
        Ok(row)
    }
    /// <summary>確認必須同時對應當前頁面、掛載、外觀與原生端未結案的版本。不以確認推進資料版次。</summary>
    pub fn accept_row_ack<const N: usize>(
        &self,
        list: &mut PageList<N>,
        token: [u8; 32],
        row: PageRow,
    ) -> Result<(), BricksError> {
        self.verify_page_auth(row.page, token)?;
        let appearance = self.list_page(row.page, list)?;
        if appearance != row.appearance || list.pending != Some(row) {
            return Err(BricksError::stale("tauri.list_ack"));
        }
        list.pending = None;
        Ok(())
    }
    /// <summary>檢查視窗與執行期，不單用可能相同的頁碼判定。</summary>
    fn list_page<const N: usize>(
        &self,
        page: PageId,
        list: &PageList<N>,
    ) -> Result<(PublicationId, EnvironmentRevision), BricksError> {
        if list.window != self.window_id
            || Some(list.lineage) != self.list_lineage
            || page != list.page
        {
            return Err(BricksError::stale("tauri.list_page"));
        }
        self.list_ready(page)
    }
    /// <summary>外觀尚在過渡時暫停輸入和確認，已撤銷的頁面永久失效。</summary>
    fn list_ready(
        &self,
        page: PageId,
    ) -> Result<(PublicationId, EnvironmentRevision), BricksError> {
        if self.active_page_id() != Some(page) || self.phase == TauriBridgePhase::Degraded {
            return Err(BricksError::stale("tauri.list_page"));
        }
        if self.phase != TauriBridgePhase::Stable {
            return Err(BricksError::action_busy("tauri.list_publish"));
        }
        self.stable_pub
            .ok_or_else(|| BricksError::action_busy("tauri.list_publish"))
    }
}
