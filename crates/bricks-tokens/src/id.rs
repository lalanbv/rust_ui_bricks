//! 嚴格遞增、永不回繞的執行期識別新型別與配置器（INV-01）。
//!
//! 每個識別型別皆保留 `0`（無效值）與 `u64::MAX`（測試哨兵），到達上限即回傳
//! `BricksError::QuotaExhausted`，確保既有讀取、取消與關閉不受影響。

use crate::error::BricksError;

/// <summary>所有 27 種不可回繞執行期識別型別共用之型別安全契約。</summary>
pub trait BricksId: Copy + Eq + Ord + core::hash::Hash + core::fmt::Debug {
    const INVALID: Self;
    const SENTINEL: Self;
    fn from_raw_checked(raw: u64) -> Option<Self>;
    fn raw_id(self) -> u64;
    fn is_valid_id(self) -> bool {
        let r = self.raw_id();
        r != 0 && r != u64::MAX
    }
}

macro_rules! define_id {
    ($name:ident, $doc:expr) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(u64);

        impl $name {
            /// 無效保留值（零）。
            pub const INVALID: Self = Self(0);
            /// 哨兵保留值（最大值，不分配給正常實例）。
            pub const SENTINEL: Self = Self(u64::MAX);
            /// 允許分配的最大有效值。
            pub const MAX_VALID: u64 = u64::MAX - 1;

            /// 從原始整數建立有效識別，拒絕零與最大值哨兵。
            pub const fn from_raw(raw: u64) -> Option<Self> {
                if raw == 0 || raw == u64::MAX {
                    None
                } else {
                    Some(Self(raw))
                }
            }

            /// 取得底層整數值（僅用於排序、雜湊與診斷）。
            pub const fn raw(self) -> u64 {
                self.0
            }

            /// 判斷是否為有效已分配識別。
            pub const fn is_valid(self) -> bool {
                self.0 != 0 && self.0 != u64::MAX
            }
        }

        impl BricksId for $name {
            const INVALID: Self = Self::INVALID;
            const SENTINEL: Self = Self::SENTINEL;
            fn from_raw_checked(raw: u64) -> Option<Self> {
                Self::from_raw(raw)
            }
            fn raw_id(self) -> u64 {
                self.0
            }
        }

        impl From<$name> for u64 {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl TryFrom<u64> for $name {
            type Error = BricksError;
            fn try_from(raw: u64) -> Result<Self, Self::Error> {
                Self::from_raw(raw).ok_or_else(|| BricksError::invalid("id.invalid_raw"))
            }
        }

        impl core::fmt::Display for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                write!(f, "{}({})", stringify!($name), self.0)
            }
        }
    };
}

define_id!(RuntimeId, "程序內區分不同 Bricks 執行期的識別。");
define_id!(WindowId, "每個宿主視窗一次掛載的識別，關閉後永不重用。");
define_id!(MountId, "每個邏輯元件或作用域一次生命週期的識別。");
define_id!(ScopeId, "每個主題子樹一次掛載的作用域識別。");
define_id!(PublicationId, "每個視窗每次新內容發布或回復的識別。");
define_id!(EnvironmentRevision, "每個視窗每次外觀環境觀察變更的版次。");
define_id!(RequestId, "每個非同步請求或橋接請求的識別。");
define_id!(PageId, "每次 WebView 文件頁載入的識別。");
define_id!(ActionId, "應用宣告的穩定業務動作鍵。");
define_id!(CollectionId, "資料集合的穩定邏輯識別。");
define_id!(RowIncarnation, "資料列於移除後同鍵重加的世代識別。");
define_id!(OverlayId, "單一視窗內的公開彈層實例識別。");
define_id!(OpenIncarnation, "單一彈層每次開啟的世代識別。");
define_id!(GeometryRevision, "單一開啟世代的幾何版次。");
define_id!(DismissGeneration, "單一開啟內已接受關閉判斷輪次。");
define_id!(InputId, "單一視窗內輸入事件或合併鏈的識別。");
define_id!(PointerSerial, "單一作用中指標手勢的序號。");
define_id!(ManipulationId, "單一視窗內一次直接操作會話的識別。");
define_id!(FieldKey, "單一表單內穩定邏輯欄位鍵（不可用陣列索引取代）。");
define_id!(
    NotificationId,
    "單一視窗內非阻塞通知（Toast / Notification）實例識別。"
);
define_id!(CollectionRevision, "資料集合的單調遞增版次識別。");
define_id!(ImageAssetId, "經過安全驗證的靜態或本機圖片資產識別。");
define_id!(ZoneId, "自定義版面分區（Zone / Region）的穩定邏輯識別。");
define_id!(BlockId, "自定義區塊（Block / Widget）的穩定邏輯識別。");
define_id!(LayoutRevision, "自定義分區與區塊拓撲變更的單調遞增版次。");
define_id!(CommandId, "命令面板（cmdk）單一命令項之穩定邏輯識別。");
define_id!(
    UploadFileId,
    "拖放上傳佇列（Dropzone）單一檔案工作項目之唯一識別。"
);

/// <summary>應用擁有的拖曳酬載控制代碼，僅在單一直接操作期間有效。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PayloadHandle {
    pub manipulation: ManipulationId,
    pub slot: u32,
}

/// <summary>檢查遞增、永不回繞的識別配置器（INV-01）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdAllocator {
    next: u64,
    limit: u64,
}

impl IdAllocator {
    /// 建立預設上限（`u64::MAX - 1`）的配置器。
    pub const fn new() -> Self {
        Self {
            next: 1,
            limit: u64::MAX - 1,
        }
    }

    /// 建立具自訂上限的配置器（用於邊界配額測試，自動裁切至有效範圍）。
    pub const fn with_limit(limit: u64) -> Self {
        let clamped = if limit == u64::MAX {
            u64::MAX - 1
        } else {
            limit
        };
        Self {
            next: 1,
            limit: clamped,
        }
    }

    /// 建立已接近上限的配置器（專供配額耗盡不變量測試）。
    pub const fn starting_at(start: u64, limit: u64) -> Self {
        let clamped_limit = if limit == u64::MAX {
            u64::MAX - 1
        } else {
            limit
        };
        let safe_start = if start == 0 { 1 } else { start };
        Self {
            next: safe_start,
            limit: clamped_limit,
        }
    }

    /// <summary>接續其他寫入者已使用的編號，不回退也不改變原上限。到達保留值時仍由 next_raw 回報耗盡。</summary>
    pub fn advance_past<T: BricksId>(&mut self, last: T) {
        if last.is_valid_id() {
            self.next = self.next.max(last.raw_id().saturating_add(1));
        }
    }

    /// 取得下一個嚴格遞增的非零識別整數；到達上限後永遠回傳 `QuotaExhausted`。
    pub fn next_raw(&mut self) -> Result<u64, BricksError> {
        if self.next == 0 || self.next > self.limit || self.next == u64::MAX {
            return Err(BricksError::quota("id.exhausted"));
        }
        let allocated = self.next;
        self.next = allocated.saturating_add(1);
        Ok(allocated)
    }

    /// 型別安全取得下一個嚴格遞增識別（0GC）。
    pub fn next_id<T: BricksId>(&mut self) -> Result<T, BricksError> {
        let raw = self.next_raw()?;
        T::from_raw_checked(raw).ok_or_else(|| BricksError::quota("id.exhausted"))
    }

    /// 是否已達配額上限。
    pub const fn is_exhausted(&self) -> bool {
        self.next == 0 || self.next > self.limit || self.next == u64::MAX
    }

    /// 尚可分配的剩餘數量。
    pub const fn remaining(&self) -> u64 {
        if self.is_exhausted() {
            0
        } else {
            self.limit - self.next + 1
        }
    }
}

impl Default for IdAllocator {
    fn default() -> Self {
        Self::new()
    }
}
