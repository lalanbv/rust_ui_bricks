//! 與離線紀錄原型共用的印件預約資訊。只按編號關聯，不能用排序後的列索引定位。
use crate::apps::{PrintRecord, RecordsModel, STATIONS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickupStatus {
    Pending,
    Collected,
    Cancelled,
}

impl PickupStatus {
    /// <summary>明細和檔案採用相同的業務狀態。</summary>
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pending => "待取件",
            Self::Collected => "已取件",
            Self::Cancelled => "已取消",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordInfo {
    pub row: PrintRecord,
    pub code: &'static str,
    pub station: &'static str,
    pub district: &'static str,
    pub appointment: &'static str,
    pub status: PickupStatus,
}

impl PrintRecord {
    /// <summary>取件站以業務鍵區分同名站。未知或資格不符的資料不產生猜測值。</summary>
    pub fn info(self) -> Option<RecordInfo> {
        use PickupStatus::*;
        let (code, appointment, status) = match self.id {
            2418 => ("PK-2418", "12/24 16:30", Pending),
            2417 => ("PK-2417", "12/24 14:15", Collected),
            2416 => ("PK-2416", "12/24 10:20", Pending),
            2415 => ("PK-2415", "12/23 18:00", Collected),
            2414 => ("PK-2414", "12/23 15:45", Cancelled),
            2413 => ("PK-2413", "12/23 11:10", Collected),
            2412 => ("PK-2412", "12/22 17:20", Pending),
            2411 => ("PK-2411", "12/22 13:00", Pending),
            2410 => ("PK-2410", "12/22 11:40", Collected),
            2409 => ("PK-2409", "12/21 18:30", Collected),
            2408 => ("PK-2408", "12/21 16:20", Collected),
            2407 => ("PK-2407", "12/21 12:30", Cancelled),
            2406 => ("PK-2406", "12/20 14:10", Collected),
            2405 => ("PK-2405", "12/20 09:00", Collected),
            _ => return None,
        };
        if self.eligible == (status == Cancelled) {
            return None;
        }
        let site = STATIONS.iter().find(|s| s.id == self.station_id)?;
        Some(RecordInfo {
            row: self,
            code,
            station: site.label,
            district: site.secondary,
            appointment,
            status,
        })
    }
}

impl RecordsModel {
    /// <summary>本頁內查閱的資格與匯出分開，已取消仍可開啟明細。</summary>
    pub fn page_info(&self, key: u32) -> Option<RecordInfo> {
        self.current_page_slice()
            .0
            .iter()
            .find(|r| r.id == key)?
            .info()
    }

    /// <summary>截斷跨頁的範圍。搜尋及排序由順序發布清除錨點，同頁才沿用既有範圍。</summary>
    pub fn toggle_on_page(&mut self, key: u32, extend: bool) -> bool {
        let (rows, len) = self.current_page_slice();
        if !rows.iter().any(|r| r.id == key && r.eligible) {
            return false;
        }
        let keys = self.current_page_keys();
        self.store.toggle_in_scope(key, extend, &keys[..len])
    }
}
