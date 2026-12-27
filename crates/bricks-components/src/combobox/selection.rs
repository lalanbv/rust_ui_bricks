//! 受控值與搜尋共用輸入狀態。權威目錄和當頁都是不可變借用，不以鍵零、標籤或列號代表空值。
use super::{
    ComboboxAction as Action, ComboboxDecision, ComboboxOption, ComboboxPage, ComboboxState,
    EditError, EditStamp, Proposal, fmt,
};
use bricks_tokens::{BricksError, CollectionId, MountId, RowIncarnation};

/// <summary>業務鍵可以是零。同鍵重加時，資料來源必須分配新世代。</summary>
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ChoiceIdentity {
    pub collection: CollectionId,
    pub key: u64,
    pub generation: RowIncarnation,
}

impl fmt::Debug for ChoiceIdentity {
    /// <summary>不將業務鍵或世代寫入一般紀錄。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ChoiceIdentity(..)")
    }
}

/// <summary>由應用提供一次不可變發布。查詢結果只決定顯示順序，不能改寫此處的資格。</summary>
#[derive(Clone, Copy)]
pub struct ComboboxCatalog<'a> {
    collection: CollectionId,
    rows: &'a [ComboboxOption<'a>],
    generations: &'a [RowIncarnation],
    order: &'a [usize],
}

impl<'a> ComboboxCatalog<'a> {
    /// <summary>一次核對完整目錄。升序的列號索引由呼叫方提供，允許空目錄及同名異鍵，不接受重鍵。</summary>
    pub fn new(
        collection: CollectionId,
        rows: &'a [ComboboxOption<'a>],
        generations: &'a [RowIncarnation],
        order: &'a [usize],
    ) -> Result<Self, BricksError> {
        if !collection.is_valid()
            || generations.len() != rows.len()
            || generations.iter().any(|g| !g.is_valid())
            || order.len()!=rows.len()
            || order.iter().any(|&i| i>=rows.len())
            // 等長且鍵嚴格遞增，同時排除漏列、重複索引及重複鍵。
            || order.windows(2).any(|p| rows[p[0]].id>=rows[p[1]].id)
        {
            return Err(BricksError::invalid("combobox.catalog"));
        }
        Ok(Self {
            collection,
            rows,
            generations,
            order,
        })
    }

    /// <summary>動態目錄借用應用的固定緩衝建立索引，不改變原始顯示順序。</summary>
    pub fn indexed(
        collection: CollectionId,
        rows: &'a [ComboboxOption<'a>],
        generations: &'a [RowIncarnation],
        scratch: &'a mut [usize],
    ) -> Result<Self, BricksError> {
        let order = scratch
            .get_mut(..rows.len())
            .ok_or_else(|| BricksError::quota("combobox.index"))?;
        for (index, slot) in order.iter_mut().enumerate() {
            *slot = index;
        }
        order.sort_unstable_by_key(|&i| rows[i].id);
        Self::new(collection, rows, generations, order)
    }

    /// <summary>由鍵二分查找，外部頁的逐列核對不必反覆掃描完整目錄。</summary>
    fn index(self, key: u64) -> Option<usize> {
        let i = self
            .order
            .binary_search_by_key(&key, |&index| self.rows[index].id)
            .ok()?;
        Some(self.order[i])
    }

    /// <summary>只在此版本中定位可用的列，從相同索引讀取世代和摘要。</summary>
    fn find(self, key: u64) -> Option<(ChoiceIdentity, ComboboxOption<'a>)> {
        let index = self.index(key).filter(|&i| self.rows[i].enabled)?;
        Some((
            ChoiceIdentity {
                collection: self.collection,
                key,
                generation: self.generations[index],
            },
            self.rows[index],
        ))
    }

    /// <summary>獨立設值或初始掛載時捕捉完整身分。</summary>
    pub fn identity(self, key: u64) -> Option<ChoiceIdentity> {
        self.find(key).map(|r| r.0)
    }

    /// <summary>只有完整身分仍然相同才讀取新標籤。</summary>
    fn summary(self, id: ChoiceIdentity) -> Option<ComboboxOption<'a>> {
        self.find(id.key).filter(|r| r.0 == id).map(|r| r.1)
    }
}

/// <summary>只由欄位發出的單次提議。舊值與待選值均可為空。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChoiceProposal {
    ticket: EditStamp,
    previous: Option<ChoiceIdentity>,
    target: Option<ChoiceIdentity>,
}

impl ChoiceProposal {
    /// <summary>供應用核對提議當下的正式值。</summary>
    pub const fn previous(self) -> Option<ChoiceIdentity> {
        self.previous
    }

    /// <summary>空目標只來自明確清除。</summary>
    pub const fn target(self) -> Option<ChoiceIdentity> {
        self.target
    }
}

/// <summary>凍結後只能消耗一次。提交世代與業務值版次分開，復原草稿不能復活舊票。</summary>
#[derive(Debug)]
pub struct ChoiceReview {
    guard: EditStamp,
    value: Option<ChoiceIdentity>,
    required: bool,
}

/// <summary>提交阻擋和失效回饋均獨立於搜尋結果頁。</summary>
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChoiceIssue {
    Disabled,
    Composing,
    Pending,
    Unresolved,
    Detached,
    Required,
    Stale,
}

impl ChoiceIssue {
    /// <summary>共用的可見錯誤，不帶查詢、鍵或內部錯誤訊息。</summary>
    pub const fn message(self) -> &'static str {
        match self {
            Self::Disabled => "欄位已停用",
            Self::Composing => "請先完成輸入",
            Self::Pending => "等待確認",
            Self::Unresolved => "請選擇項目或恢復原值",
            Self::Detached => "原選項已失效，請重新選擇或清除",
            Self::Required => "此欄為必填",
            Self::Stale => "內容已變更，請重新送出",
        }
    }
}

/// <summary>適配原有搜尋框的受控入口。文字可借用，也可由桌面編輯器持有。</summary>
pub struct ControlledCombobox<'a, T> {
    field: ComboboxState<T>,
    catalog: ComboboxCatalog<'a>,
    page: &'a [ComboboxOption<'a>],
    value: Option<ChoiceIdentity>,
    summary: Option<ComboboxOption<'a>>,
    pending: Option<ChoiceProposal>,
    reason: Option<&'static str>,
    revision: u64,
    guard: EditStamp,
    composing: bool,
}

impl<'a, T: Default + AsRef<str>> ControlledCombobox<'a, T> {
    /// <summary>同一掛載不得重用。初值須在完整目錄中有效，非必填可從空值開始。</summary>
    pub fn new(
        mount: MountId,
        catalog: ComboboxCatalog<'a>,
        value: Option<ChoiceIdentity>,
    ) -> Result<Self, BricksError> {
        let summary = value.and_then(|id| catalog.summary(id));
        if value.is_some() && summary.is_none() {
            return Err(BricksError::invalid("combobox.initial"));
        }
        let key = value.map(|id| id.key);
        // 底層非空引擎在空值時只負責導覽。所有值判定與投影一律讀取可空身分。
        let mut field = ComboboxState::new(mount, key.unwrap_or_default())?;
        field.selected = key;
        Ok(Self {
            guard: field.stamp(),
            field,
            catalog,
            page: &[],
            value,
            summary,
            pending: None,
            reason: None,
            revision: 0,
            composing: false,
        })
    }

    /// <summary>外部模式由應用交付搜尋頁。所有頁面都受本次目錄發布的限制。</summary>
    pub fn remote(
        mount: MountId,
        catalog: ComboboxCatalog<'a>,
        value: Option<ChoiceIdentity>,
    ) -> Result<Self, BricksError> {
        let mut state = Self::new(mount, catalog, value)?;
        state.field.remote = true;
        Ok(state)
    }

    /// <summary>原生投影只取得唯讀狀態。正式值請使用 value，摘要請使用 summary。</summary>
    pub const fn field(&self) -> &ComboboxState<T> {
        &self.field
    }

    /// <summary>外部頁在查詢中或失敗時不向宿主交付任何舊候選。</summary>
    pub fn rows(&self) -> &'a [ComboboxOption<'a>] {
        if !self.field.remote {
            self.catalog.rows
        } else if matches!(
            self.field.page,
            ComboboxPage::Ready | ComboboxPage::AllDisabled
        ) {
            self.page
        } else {
            &[]
        }
    }

    /// <summary>失效時保留原身分供修正。正式送出必須核對凍結票。</summary>
    pub const fn value(&self) -> Option<ChoiceIdentity> {
        self.value
    }

    /// <summary>失效仍可顯示之前的站名與副標題。</summary>
    pub const fn summary(&self) -> Option<ComboboxOption<'a>> {
        self.summary
    }

    /// <summary>只在完整值變更時前進。</summary>
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// <summary>供外觀呈現應用拒絕的固定文字。清除被拒時仍顯示原摘要。</summary>
    pub const fn reason(&self) -> Option<&'static str> {
        self.reason
    }

    /// <summary>查詢回覆先核票。僅允許目錄中同一列、標籤與資格的子集或重排。</summary>
    pub fn resolve(
        &mut self,
        reply: Proposal<Option<&'a [ComboboxOption<'a>]>>,
        scratch: &mut [u64],
    ) -> Result<ComboboxPage, EditError> {
        let mut rows = self.field.checked_reply(reply)?;
        if rows.is_some_and(|page| {
            page.len() <= scratch.len()
                && page.iter().any(|row| {
                    self.catalog.index(row.id).map(|i| &self.catalog.rows[i]) != Some(row)
                })
        }) {
            rows = None;
        }
        self.field.publish_page(rows, &mut self.page, scratch)
    }

    /// <summary>從已核對的畫面輸入進入唯一提議槽。純失焦不會撤回提議，改字或退出會撤回。</summary>
    pub fn update(
        &mut self,
        input: Proposal<Action<T>>,
    ) -> Result<Option<ChoiceProposal>, EditError> {
        let action = self.field.model.check(input)?;
        if self.composing
            || (self.pending.is_some()
                && !matches!(action, Action::Blur | Action::Input(_) | Action::Cancel))
        {
            return Err(EditError::Invalid);
        }
        let edit = matches!(action, Action::Input(_));
        let cancel = matches!(action, Action::Cancel);
        let decision = self.field.apply(action, self.rows(), true)?;
        if let ComboboxDecision::Accepted { option_id } = decision {
            // 列只能來自本次已核對的不可變目錄或其子集。
            let target = self.catalog.identity(option_id).ok_or(EditError::Invalid)?;
            return Ok(Some(self.propose(Some(target))));
        }
        if edit || cancel {
            self.pending = None;
            self.reason = None;
            self.guard = self.field.stamp();
        }
        Ok(None)
    }

    /// <summary>只有明確操作可以提出空值。清空查詢文字仍屬未解草稿。</summary>
    pub fn clear(&mut self, source: EditStamp) -> Result<ChoiceProposal, EditError> {
        self.field.model.check(source.propose(()))?;
        if self.composing || self.pending.is_some() {
            return Err(EditError::Invalid);
        }
        let mut next = *self.field.model.value();
        next.on_edit();
        next.blur();
        self.field.model.replace(next)?;
        self.field.page = ComboboxPage::Idle;
        Ok(self.propose(None))
    }

    /// <summary>提議沿用剛取得的新版本。即使目標等於原值，已有的未交付提交仍需作廢。</summary>
    fn propose(&mut self, target: Option<ChoiceIdentity>) -> ChoiceProposal {
        self.guard = self.field.stamp();
        let choice = ChoiceProposal {
            ticket: self.guard,
            previous: self.value,
            target,
        };
        self.pending = Some(choice);
        self.reason = None;
        choice
    }

    /// <summary>核對唯一待答提議及當前權威目錄。回傳是否真的改變業務值。</summary>
    pub fn accept(&mut self, choice: ChoiceProposal) -> Result<bool, EditError> {
        if self.pending != Some(choice) {
            return Err(EditError::Stale);
        }
        self.reset(choice.target)
    }

    /// <summary>選取被拒可保留草稿。清除被拒則回復正式值，兩者都顯示可理解的原因。</summary>
    pub fn reject(
        &mut self,
        choice: ChoiceProposal,
        reason: &'static str,
    ) -> Result<(), EditError> {
        if self.pending != Some(choice) {
            return Err(EditError::Stale);
        }
        if reason.trim().is_empty() {
            return Err(EditError::Invalid);
        }
        if choice.target.is_none() {
            self.field.apply(Action::Cancel, &[], false)?;
        } else {
            self.field.model.invalidate()?;
        }
        self.pending = None;
        self.reason = Some(reason);
        Ok(())
    }

    /// <summary>程式設值與表單重設共用一次發布。相同值仍撤銷待答、查詢、組字及舊提交。</summary>
    pub fn reset(&mut self, value: Option<ChoiceIdentity>) -> Result<bool, EditError> {
        let summary = value.and_then(|id| self.catalog.summary(id));
        if value.is_some() && summary.is_none() {
            return Err(EditError::Invalid);
        }
        let changed = self.value != value;
        let revision = self
            .revision
            .checked_add(u64::from(changed))
            .ok_or(EditError::Exhausted)?;
        let key = value.map(|id| id.key);
        self.field.reset(key.unwrap_or_default())?;
        self.field.selected = key;
        self.value = value;
        self.summary = summary;
        self.revision = revision;
        self.pending = None;
        self.reason = None;
        self.composing = false;
        self.guard = self.field.stamp();
        Ok(changed)
    }

    /// <summary>改語言或換目錄都撤銷舊頁與提議。原值消失時保留摘要，重加也不自動恢復資格。</summary>
    pub fn publish(&mut self, catalog: ComboboxCatalog<'a>) -> Result<(), EditError> {
        let mut model = *self.field.model.value();
        if self.field.expanded() {
            model.open();
        }
        self.field.model.replace(model)?;
        if self.field.remote && self.field.expanded() {
            self.field.page = ComboboxPage::Loading;
        }
        self.page = &[];
        self.catalog = catalog;
        self.pending = None;
        if let Some(value) = self.value
            && !self.field.detached
        {
            if let Some(row) = catalog.summary(value) {
                self.summary = Some(row);
            } else {
                self.field.detached = true;
                self.guard = self.field.stamp();
            }
        }
        Ok(())
    }

    /// <summary>由宿主在組字開始和結束時通知。預編輯文字不進查詢，取消也不復活舊提交。</summary>
    pub fn set_composing(&mut self, active: bool) -> Result<(), EditError> {
        if active != self.composing {
            let mut model = *self.field.model.value();
            model.set_composing(active);
            self.field.model.replace(model)?;
            self.field.page = ComboboxPage::Idle;
            self.guard = self.field.stamp();
            self.pending = None;
            self.composing = active;
        }
        Ok(())
    }

    /// <summary>停用同時失效所有舊票，重新啟用後可繼續修正草稿。</summary>
    pub fn set_enabled(&mut self, enabled: bool) -> Result<(), EditError> {
        if self.field.enabled() != enabled {
            self.field.set_enabled(enabled)?;
            self.guard = self.field.stamp();
            self.pending = None;
            self.composing = false;
        }
        Ok(())
    }

    /// <summary>穩定空值另跑必填規則。單純展開查詢不能改寫業務值。</summary>
    pub fn freeze(&self, required: bool) -> Result<ChoiceReview, ChoiceIssue> {
        if !self.field.enabled() {
            return Err(ChoiceIssue::Disabled);
        }
        if self.composing {
            return Err(ChoiceIssue::Composing);
        }
        if self.pending.is_some() {
            return Err(ChoiceIssue::Pending);
        }
        if self.field.detached {
            return Err(ChoiceIssue::Detached);
        }
        if !self.field.can_submit() {
            return Err(ChoiceIssue::Unresolved);
        }
        if required && self.value.is_none() {
            return Err(ChoiceIssue::Required);
        }
        Ok(ChoiceReview {
            guard: self.guard,
            value: self.value,
            required,
        })
    }

    /// <summary>交付前消耗原票，再檢查掛載、提交世代和目前的可送出性。</summary>
    pub fn deliver(&self, review: ChoiceReview) -> Result<Option<ChoiceIdentity>, ChoiceIssue> {
        if review.guard != self.guard || review.value != self.value {
            return Err(ChoiceIssue::Stale);
        }
        Ok(self.freeze(review.required)?.value)
    }
}

impl fmt::Debug for ComboboxCatalog<'_> {
    /// <summary>只公開列數，不記錄鍵和站名。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComboboxCatalog")
            .field("len", &self.rows.len())
            .finish_non_exhaustive()
    }
}
impl<T> fmt::Debug for ControlledCombobox<'_, T> {
    /// <summary>只公開狀態，排除查詢、目錄內容、已選值和應用拒絕原因。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ControlledCombobox")
            .field("field", &self.field)
            .field("pending", &self.pending.is_some())
            .field("revision", &self.revision)
            .finish_non_exhaustive()
    }
}
