//! 搜尋單選的草稿與結果版次。核心不持有宿主清單或非同步任務。
use crate::{ComboboxSpec, Control, EditError, EditStamp, Proposal};
use bricks_behavior::{ComboboxDecision, ComboboxEngine, ComboboxOption, ComboboxPhase};
use bricks_tokens::{BricksError, MountId};
use core::fmt;
mod selection;
pub use selection::{
    ChoiceIdentity, ChoiceIssue, ChoiceProposal, ChoiceReview, ComboboxCatalog, ControlledCombobox,
};
#[cfg(feature = "full")]
mod jobs;
#[cfg(feature = "full")]
pub use jobs::{ComboboxJobs, SearchJob};

/// <summary>文字由應用選擇儲存型別。所有候選均傳資料鍵，不傳篩選後列號。</summary>
#[derive(Clone, PartialEq, Eq)]
pub enum ComboboxAction<T> {
    Open,
    Input(T),
    Next,
    Previous,
    Confirm,
    Choose(u64),
    Cancel,
    Blur,
}

/// <summary>外部單頁搜尋的狀態。只有成功頁面能參與導覽，損壞的頁面不會取代上一份資料。</summary>
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ComboboxPage {
    #[default]
    Idle,
    Loading,
    Ready,
    Empty,
    AllDisabled,
    Failed,
    OverCapacity,
    DuplicateKey,
    /// <summary>舊版任意容器入口。清單和鍵的有效性由呼叫端自行核對。</summary>
    CallerValidated,
}

impl ComboboxPage {
    /// <summary>這三種終態都保留使用者草稿。再次展開會簽發新請求，不能重用舊票。</summary>
    pub const fn retryable(self) -> bool {
        matches!(self, Self::Failed | Self::OverCapacity | Self::DuplicateKey)
    }

    /// <summary>欄位已展開但沒有可選目標時，方向鍵和確認鍵只由搜尋框消費。</summary>
    pub const fn blocks_selection(self) -> bool {
        self.retryable() || matches!(self, Self::Loading | Self::Empty | Self::AllDisabled)
    }

    /// <summary>共用搜尋狀態文字。全部停用時保留各列副標，不以空清單代替。</summary>
    pub const fn message(self) -> &'static str {
        match self {
            Self::Loading => "查詢中…",
            Self::Failed => "查詢失敗",
            Self::OverCapacity => "結果超過容量，請縮小搜尋範圍",
            Self::DuplicateKey => "結果含重複識別，無法顯示",
            Self::AllDisabled => "目前沒有可選的項目",
            _ => "沒有符合的選項",
        }
    }

    /// <summary>先檢查容量，再以呼叫端提供的暫存空間排序鍵。原始順序、標籤和副標題保持不變。</summary>
    fn inspect(rows: &[ComboboxOption<'_>], scratch: &mut [u64]) -> Self {
        if rows.is_empty() {
            return Self::Empty;
        }
        let Some(keys) = scratch.get_mut(..rows.len()) else {
            return Self::OverCapacity;
        };
        let mut enabled = false;
        for (key, row) in keys.iter_mut().zip(rows) {
            *key = row.id;
            enabled |= row.enabled;
        }
        // 不穩定排序只處理暫存鍵，不配置堆積空間。跨停用列的重鍵也必須拒絕整頁。
        keys.sort_unstable();
        if keys.windows(2).any(|pair| pair[0] == pair[1]) {
            Self::DuplicateKey
        } else if enabled {
            Self::Ready
        } else {
            Self::AllDisabled
        }
    }
}

/// <summary>每個掛載持有一份。傳入借用字串時不需要配置器，原生介面可使用 String。</summary>
pub struct ComboboxState<T> {
    model: Control<ComboboxEngine>,
    draft: T,
    remote: bool,
    page: ComboboxPage,
    // 空值和失效值均不可反白。傳統必填入口在建立與重設時永遠有值。
    selected: Option<u64>,
    detached: bool,
}

impl<T> fmt::Debug for ComboboxState<T> {
    /// <summary>診斷只保留版次與等待狀態，避免記錄查詢或已選資料。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComboboxState")
            .field("model", &self.model)
            .field("page", &self.page)
            .finish_non_exhaustive()
    }
}

impl<T> fmt::Debug for ComboboxAction<T> {
    /// <summary>動作的診斷名稱不包含輸入文字與資料鍵。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Open => "Open",
            Self::Input(_) => "Input",
            Self::Next => "Next",
            Self::Previous => "Previous",
            Self::Confirm => "Confirm",
            Self::Choose(_) => "Choose",
            Self::Cancel => "Cancel",
            Self::Blur => "Blur",
        })
    }
}

impl<T: Default + AsRef<str>> ComboboxState<T> {
    /// <summary>本機模式在名稱和副標題中查找文字，英文字母不分大小寫。</summary>
    pub fn new(mount: MountId, confirmed: u64) -> Result<Self, BricksError> {
        Ok(Self {
            model: Control::new(mount, ComboboxEngine::new(confirmed))?,
            draft: T::default(),
            remote: false,
            page: ComboboxPage::Idle,
            selected: Some(confirmed),
            detached: false,
        })
    }

    /// <summary>外部查詢模式。只有當前請求能替換候選，等待期間不顯示上一批結果。</summary>
    pub fn remote(mount: MountId, confirmed: u64) -> Result<Self, BricksError> {
        Ok(Self {
            remote: true,
            ..Self::new(mount, confirmed)?
        })
    }

    /// <summary>建立本輪輸入訊息時即取得版次，處理遲到回覆時不能重新取得。</summary>
    pub const fn stamp(&self) -> EditStamp {
        self.model.stamp()
    }

    /// <summary>讀取已確認鍵。尚未完成的查詢不會改寫正式值。</summary>
    pub const fn confirmed(&self) -> u64 {
        self.model.value().confirmed_id()
    }

    /// <summary>供兩種原生投影共用。可空欄位必須使用本入口，失效時原值僅留在受控摘要中。</summary>
    pub const fn confirmed_key(&self) -> Option<u64> {
        if self.detached { None } else { self.selected }
    }

    /// <summary>查詢文字不包含輸入法的未確認文字。</summary>
    pub fn query(&self) -> &str {
        self.draft.as_ref()
    }

    /// <summary>當前鍵盤活動項。選項重新排序時仍以資料鍵標示。</summary>
    pub const fn active_key(&self) -> Option<u64> {
        self.model.value().active_key()
    }

    /// <summary>只在展開時接受候選操作。</summary>
    pub fn expanded(&self) -> bool {
        self.model.value().phase() == ComboboxPhase::Open
    }

    /// <summary>提交時由應用另行比對完整資料的有效性，外部查詢結果可能只有部分清單。</summary>
    pub const fn can_submit(&self) -> bool {
        self.enabled()
            && !self.detached
            && self.model.value().can_submit()
            && !matches!(self.page, ComboboxPage::Loading)
    }

    /// <summary>停用時也要移除候選操作並阻擋提交。</summary>
    pub const fn enabled(&self) -> bool {
        self.model.enabled()
    }

    /// <summary>停用會使舊輸入與查詢失效，保留未確認草稿供再次啟用時修正。</summary>
    pub fn set_enabled(&mut self, enabled: bool) -> Result<(), EditError> {
        if enabled != self.enabled() {
            let mut next = *self.model.value();
            next.blur();
            self.model.replace_enabled(next, enabled)?;
            self.page = ComboboxPage::Idle;
        }
        Ok(())
    }

    /// <summary>權威資料回填，即使鍵相同也作廢未決輸入和外部請求。</summary>
    pub fn reset(&mut self, confirmed: u64) -> Result<(), EditError> {
        self.model.replace(ComboboxEngine::new(confirmed))?;
        self.selected = Some(confirmed);
        self.detached = false;
        self.draft = T::default();
        self.page = ComboboxPage::Idle;
        Ok(())
    }

    /// <summary>正式值摘要由應用提供，取消後可以還原結果清單以外的項目。</summary>
    pub fn spec<'a>(&'a self, label: &'a str, summary: &'a str) -> ComboboxSpec<'a> {
        ComboboxSpec {
            mount: self.stamp().mount(),
            label,
            confirmed_summary: summary,
            input_text: self.query(),
            expanded: self.expanded(),
            unresolved: self.model.value().is_unresolved(),
        }
    }

    /// <summary>只對新的版次啟動一次外部查詢。重繪不會推進版次。</summary>
    pub fn request(&self) -> Option<(EditStamp, &str)> {
        matches!(self.page, ComboboxPage::Loading).then(|| (self.stamp(), self.query()))
    }

    /// <summary>讀取外部查詢的本輪狀態。重繪、錯票與重複回覆不會推進狀態。</summary>
    pub const fn page(&self) -> ComboboxPage {
        self.page
    }

    /// <summary>所有外部完成路徑都先驗證來源與等待狀態。過期回覆甚至不能寫入暫存鍵。</summary>
    fn checked_reply<R>(&self, reply: Proposal<R>) -> Result<R, EditError> {
        let rows = self.model.check(reply)?;
        if self.page != ComboboxPage::Loading {
            return Err(EditError::Invalid);
        }
        Ok(rows)
    }

    /// <summary>整頁接收外部候選。空頁用 Some 表示，供應者失敗傳 None。暫存鍵數量就是本次容量。</summary>
    /// <remarks>回傳 Ok 表示已消耗請求票，仍須按頁面狀態顯示提示。僅成功時替換 current。
    /// 外部資料必須在這次發布後保持不變，換頁請重新查詢。應用持有的容器可能有自己的析構成本。</remarks>
    pub fn resolve_page<'a, R: AsRef<[ComboboxOption<'a>]>>(
        &mut self,
        reply: Proposal<Option<R>>,
        current: &mut R,
        scratch: &mut [u64],
    ) -> Result<ComboboxPage, EditError> {
        let rows = self.checked_reply(reply)?;
        self.publish_page(rows, current, scratch)
    }

    /// <summary>兩種入口都只在核對原票後發布。受控入口另檢查候選來自相同的權威目錄。</summary>
    fn publish_page<'a, R: AsRef<[ComboboxOption<'a>]>>(
        &mut self,
        rows: Option<R>,
        current: &mut R,
        scratch: &mut [u64],
    ) -> Result<ComboboxPage, EditError> {
        let page = match &rows {
            Some(rows) => ComboboxPage::inspect(rows.as_ref(), scratch),
            None => ComboboxPage::Failed,
        };
        // 先確保版次能前進，才消耗請求。錯頁不替換舊資料，且原有候選不能重新參與輸入。
        self.model.invalidate()?;
        self.page = page;
        if let Some(rows) = rows.filter(|_| !page.retryable()) {
            *current = rows;
        }
        Ok(page)
    }

    /// <remarks>此入口供應用已驗證的任意容器使用。外部候選建議改用 resolve_page 核對整頁。</remarks>
    /// <summary>先核對掛載和版次，成功才原地替換應用的結果。遲到、重複或跨欄回覆不會清空現有清單。</summary>
    pub fn resolve<R>(&mut self, reply: Proposal<R>, current: &mut R) -> Result<(), EditError> {
        let rows = self.checked_reply(reply)?;
        self.model.invalidate()?;
        self.page = ComboboxPage::CallerValidated;
        *current = rows;
        Ok(())
    }

    /// <summary>清單、鍵盤與點擊共用相同篩選條件。外部模式信任本輪查詢的結果次序與比對規則。</summary>
    pub fn visible(&self, item: &ComboboxOption<'_>) -> bool {
        if !self.expanded()
            || self.page == ComboboxPage::Loading
            || self.page.retryable()
            || self.page == ComboboxPage::Empty
        {
            return false;
        }
        let text = self.query().trim().as_bytes();
        let matches = |label: &str| {
            label
                .as_bytes()
                .windows(text.len())
                .any(|s| s.eq_ignore_ascii_case(text))
        };
        self.remote || text.is_empty() || matches(item.label) || matches(item.secondary)
    }

    /// <summary>候選先作用在引擎副本。驗證及版次推進成功後，才更新正式狀態與草稿。</summary>
    pub fn update(
        &mut self,
        proposal: Proposal<ComboboxAction<T>>,
        rows: &[ComboboxOption<'_>],
    ) -> Result<ComboboxDecision, EditError> {
        let action = self.model.check(proposal)?;
        self.apply(action, rows, false)
    }

    /// <summary>兩個入口共用鍵盤、點擊和整頁驗證。受控提議只收合並鎖住提交，等待應用核准。</summary>
    fn apply(
        &mut self,
        action: ComboboxAction<T>,
        rows: &[ComboboxOption<'_>],
        defer: bool,
    ) -> Result<ComboboxDecision, EditError> {
        use ComboboxAction as Action;
        let mut next = *self.model.value();
        let mut page = self.page;
        let mut draft = None;
        let decision = match action {
            Action::Open if !self.expanded() || self.page.retryable() => {
                if self.remote {
                    page = ComboboxPage::Loading;
                }
                next.open()
            }
            Action::Input(text) => {
                if self.remote {
                    page = ComboboxPage::Loading;
                }
                draft = Some(text);
                next.on_edit()
            }
            Action::Cancel => next.escape(),
            Action::Blur => next.blur(),
            _ if !self.expanded() || self.page.blocks_selection() => {
                return Err(EditError::Invalid);
            }
            Action::Next | Action::Previous => {
                next.move_visible(rows, matches!(action, Action::Next), |row| {
                    self.visible(row)
                })
            }
            Action::Choose(key) => {
                let i = rows
                    .iter()
                    .position(|row| row.id == key && self.visible(row))
                    .ok_or(EditError::Invalid)?;
                next.select_index(rows, i)
            }
            Action::Confirm => {
                if !next
                    .active_index()
                    .and_then(|i| rows.get(i))
                    .is_some_and(|row| self.visible(row))
                {
                    return Err(EditError::Invalid);
                }
                next.confirm_active(rows)
            }
            Action::Open => return Err(EditError::Unchanged),
        };
        if matches!(
            decision,
            ComboboxDecision::BlockedDisabledOrEmpty | ComboboxDecision::Ignored
        ) {
            return Err(EditError::Invalid);
        }
        if let ComboboxDecision::Accepted { option_id } = decision {
            if defer {
                next = *self.model.value();
                next.on_edit();
                next.blur();
            } else {
                self.model.replace(next)?;
                self.selected = Some(option_id);
                self.draft = T::default();
                self.page = ComboboxPage::Idle;
                return Ok(decision);
            }
        }
        self.model.replace(next)?;
        self.page = if self.expanded() {
            page
        } else {
            ComboboxPage::Idle
        };
        if !next.is_unresolved() {
            self.draft = T::default();
        } else if let Some(text) = draft {
            self.draft = text;
        }
        Ok(decision)
    }
}
