//! 表單狀態、驗證票、部分驗證與提交快照狀態機（INV-26..30）。
//!
//! 整合 Element Plus / Ant Design / Vuetify 欄位註冊與驗證規則，全部熱路徑固定容量零配置。

use bricks_tokens::{ActionId, BricksError, FieldKey, MountId, RequestId};
use core::sync::atomic::{AtomicU64, Ordering};

mod validation;
mod values;
pub use validation::{
    ValidationBatch, ValidationReport, ValidationRule, ValidationSelection, ValidationStatus,
};
use values::ValueLink;
pub use values::{
    ChangeReason, FieldDraft, FieldEffect, FieldOperation, ProposalKey, RuleReport, WarningStage,
};

// 各執行期可以從相同的掛載號開始。首個欄位登錄時取得跨執行期唯一的來源，熱路徑只比較整數。
static NEXT_FORM: AtomicU64 = AtomicU64::new(1);

/// <summary>原表單及該表單的單次凍結世代。應用可保存或比對，不可自行組裝。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubmissionKey {
    owner: u64,
    serial: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldOwnership {
    Controlled,
    Local,
    BorrowedSemantics,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldValidationState {
    Unknown,
    Validating { ticket_rev: u64 },
    Valid,
    Warning { code: &'static str },
    Error { code: &'static str, external: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldMeta {
    pub key: FieldKey,
    pub mount: MountId,
    pub ownership: FieldOwnership,
    pub required: bool,
    pub edit_revision: u64,
    pub validation_revision: u64,
    pub validation: FieldValidationState,
}

/// <summary>非同步驗證票，綁定全部 6 個版本維度，任一過期則零公開效果（INV-26）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidationTicket {
    // 由表單簽發。相同的掛載、請求及版次在另一個視窗中仍不具回填資格。
    owner: u64,
    pub request: RequestId,
    pub form_mount: MountId,
    pub field: FieldKey,
    pub field_mount: MountId,
    pub edit_revision: u64,
    pub rule_revision: u64,
    pub registration_revision: u64,
    pub validation_revision: u64,
}

/// <summary>提交凍結快照，交付前不可變且每動作最多交付一次（INV-28）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubmissionSnapshot {
    pub form_mount: MountId,
    pub action: ActionId,
    pub request: RequestId,
    pub edit_revision: u64,
    pub rule_revision: u64,
    pub registration_revision: u64,
    pub field_count: usize,
}

/// <summary>交付前的驗證證據。只有建立者能修改欄位清單。</summary>
#[derive(Debug)]
pub struct SubmissionReview<const MAX_FIELDS: usize> {
    key: SubmissionKey,
    snapshot: SubmissionSnapshot,
    fields: [Option<FieldMeta>; MAX_FIELDS],
    dispatched: bool,
}

/// <summary>允許帶警告交付，或只接受針對同一份凍結内容的明確確認。錯誤永遠阻擋交付。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningPolicy {
    Allow,
    RequireConfirmation,
}

impl<const N: usize> SubmissionReview<N> {
    /// <summary>將儲存、確認與回覆關聯到同一份候選，不以欄位內容或請求號猜測來源。</summary>
    pub const fn key(&self) -> SubmissionKey {
        self.key
    }

    /// <summary>已交付只表示業務方接手，尚未代表保存或提交成功。</summary>
    pub const fn dispatched(&self) -> bool {
        self.dispatched
    }
}

/// <summary>固定容量零配置表單核心引擎（支援靜態編譯期欄位上限 `MAX_FIELDS`）。</summary>
#[derive(Debug)]
pub struct FormEngine<const MAX_FIELDS: usize> {
    pub form_mount: MountId,
    fields: [Option<FieldMeta>; MAX_FIELDS],
    // 票保留簽發時的規則版次。單欄換規則只撤銷自己的票，整表提交仍核對最新總版次。
    pending_requests: [Option<(RequestId, u64)>; MAX_FIELDS],
    // 視覺導覽順序可與資料順序不同，兩者都以穩定鍵定址。
    data_order: [FieldKey; MAX_FIELDS],
    navigation_revision: u64,
    value_links: [ValueLink; MAX_FIELDS],
    next_link: u64,
    len: usize,
    edit_revision: u64,
    rule_revision: u64,
    registration_revision: u64,
    composing_field: Option<FieldKey>,
    active_submission: Option<SubmissionSnapshot>,
    submission: SubmissionKey,
    review_interrupted: bool,
}

impl<const MAX_FIELDS: usize> FormEngine<MAX_FIELDS> {
    /// <summary>保留常量建構。尚未登錄任何欄位時沒有可供外部回覆的表單身分。</summary>
    pub const fn new(form_mount: MountId) -> Self {
        Self {
            form_mount,
            fields: [None; MAX_FIELDS],
            pending_requests: [None; MAX_FIELDS],
            data_order: [FieldKey::INVALID; MAX_FIELDS],
            navigation_revision: 1,
            value_links: [ValueLink::EMPTY; MAX_FIELDS],
            next_link: 0,
            len: 0,
            edit_revision: 1,
            rule_revision: 1,
            registration_revision: 1,
            composing_field: None,
            active_submission: None,
            review_interrupted: false,
            submission: SubmissionKey {
                owner: 0,
                serial: 0,
            },
        }
    }

    pub const fn edit_revision(&self) -> u64 {
        self.edit_revision
    }

    pub const fn rule_revision(&self) -> u64 {
        self.rule_revision
    }

    pub const fn registration_revision(&self) -> u64 {
        self.registration_revision
    }

    pub const fn field_count(&self) -> usize {
        self.len
    }

    /// 註冊穩定鍵欄位，重複鍵或滿載拒絕；成功後推進 `RegistrationRevision`（INV-29）。
    pub fn register_field(
        &mut self,
        key: FieldKey,
        mount: MountId,
        ownership: FieldOwnership,
        required: bool,
    ) -> Result<(), BricksError> {
        if !self.form_mount.is_valid() || !key.is_valid() || !mount.is_valid() {
            return Err(BricksError::invalid("form.invalid_registration"));
        }
        if self.find_index(key).is_some() {
            return Err(BricksError::invalid("form.duplicate_field_key"));
        }
        if self.len >= MAX_FIELDS {
            return Err(BricksError::quota("form.max_fields"));
        }
        if self.submission.owner == 0 {
            self.submission.owner = NEXT_FORM
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
                .map_err(|_| BricksError::quota("form.owner_exhausted"))?;
        }
        self.fields[self.len] = Some(FieldMeta {
            key,
            mount,
            ownership,
            required,
            edit_revision: self.edit_revision,
            validation_revision: 1,
            validation: FieldValidationState::Unknown,
        });
        self.data_order[self.len] = key;
        self.navigation_revision = self.navigation_revision.saturating_add(1);
        self.len += 1;
        self.registration_changed();
        Ok(())
    }

    /// 解除註冊動態條件欄位並回收槽位，推進 `RegistrationRevision` 使舊驗證票失效（INV-29）。
    pub fn unregister_field(&mut self, key: FieldKey) -> bool {
        let Some(idx) = self.find_index(key) else {
            return false;
        };
        if self.composing_field == Some(key) {
            self.composing_field = None;
        }
        for i in idx..self.len - 1 {
            self.fields[i] = self.fields[i + 1];
            self.value_links[i] = self.value_links[i + 1];
        }
        if let Some(pos) = self.data_order().iter().position(|&k| k == key) {
            self.data_order.copy_within(pos + 1..self.len, pos);
        }
        self.len -= 1;
        self.data_order[self.len] = FieldKey::INVALID;
        self.navigation_revision = self.navigation_revision.saturating_add(1);
        self.fields[self.len] = None;
        self.value_links[self.len] = ValueLink::EMPTY;
        self.registration_changed();
        true
    }

    /// 欄位重掛：取得新 `MountId` 並作廢所有舊驗證票（INV-29）。
    pub fn remount_field(&mut self, key: FieldKey, new_mount: MountId) -> Result<(), BricksError> {
        let idx = self
            .find_index(key)
            .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
        if !new_mount.is_valid() {
            return Err(BricksError::invalid("form.invalid_mount"));
        }
        if let Some(f) = &mut self.fields[idx] {
            self.value_links[idx] = ValueLink::EMPTY;
            f.mount = new_mount;
            f.validation_revision = f.validation_revision.saturating_add(1);
            f.validation = FieldValidationState::Unknown;
            if self.composing_field == Some(key) {
                self.composing_field = None;
            }
            self.registration_changed();
        }
        Ok(())
    }

    pub fn field(&self, key: FieldKey) -> Option<&FieldMeta> {
        let idx = self.find_index(key)?;
        self.fields[idx].as_ref()
    }

    /// IME 組字開始／結束：組字期間阻擋過早提交與驗證干擾。
    pub fn set_composing(&mut self, field: Option<FieldKey>) {
        // 過期欄位的組字事件不能鎖死目前表單或取消另一個正組字的欄位。
        if field.is_none_or(|key| self.find_index(key).is_some()) {
            // 已凍結的候選一旦經過組字便過期。組字取消或正式值相同也不能復用舊確認。
            self.review_interrupted |= field.is_some() && self.active_submission.is_some();
            self.composing_field = field;
        }
    }

    /// <summary>只有原先開始組字的欄位能結束該次組字，跨欄位的遲到事件無效。</summary>
    pub fn finish_composing(&mut self, field: FieldKey) -> bool {
        if self.composing_field != Some(field) {
            return false;
        }
        self.composing_field = None;
        true
    }

    pub const fn is_composing(&self) -> bool {
        self.composing_field.is_some()
    }

    /// 記錄正式使用者編輯：推進表單與該欄位 `EditRevision`，同時作廢外部錯誤與舊驗證票。
    pub fn record_edit(&mut self, key: FieldKey) -> Result<u64, BricksError> {
        let idx = self
            .find_index(key)
            .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
        self.edit_revision = self
            .edit_revision
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("form.edit_exhausted"))?;
        // 直接由應用寫入時，之前借出的值與提議不能再宣稱代表目前狀態。
        self.value_links[idx] = ValueLink::EMPTY;
        self.pending_requests[idx] = None;
        if let Some(f) = &mut self.fields[idx] {
            f.edit_revision = self.edit_revision;
            f.validation_revision = f.validation_revision.saturating_add(1);
            f.validation = FieldValidationState::Unknown;
        }
        Ok(self.edit_revision)
    }

    /// 推進規則版次（例如動態切換必填規則），所有舊驗證票自然失效並重置在途 `Validating` 外觀。
    pub fn bump_rules(&mut self) -> u64 {
        self.rule_revision = self.rule_revision.saturating_add(1);
        self.invalidate_pending();
        // 完成的本機規則也屬於舊版本。伺服器錯誤按值生效，借用的回饋由應用更新。
        for field in self.fields[..self.len].iter_mut().flatten() {
            if field.ownership != FieldOwnership::BorrowedSemantics
                && !matches!(
                    field.validation,
                    FieldValidationState::Error { external: true, .. }
                )
            {
                field.validation = FieldValidationState::Unknown;
            }
        }
        self.rule_revision
    }

    /// <summary>變更一欄規則。提供請求即排入該欄重驗，未提供則等下次明確驗證。先核對容量再改寫，其他欄位的票保持有效。</summary>
    pub fn revise_field_rules(
        &mut self,
        key: FieldKey,
        required: bool,
        recheck: Option<RequestId>,
    ) -> Result<Option<ValidationTicket>, BricksError> {
        let idx = self
            .find_index(key)
            .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
        let f = self.fields[idx]
            .as_mut()
            .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
        if f.ownership == FieldOwnership::BorrowedSemantics
            || recheck.is_some_and(|r| !r.is_valid())
        {
            return Err(BricksError::invalid("form.invalid_rule_update"));
        }
        let next = self
            .rule_revision
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("form.rules_exhausted"))?;
        let external = matches!(
            f.validation,
            FieldValidationState::Error { external: true, .. }
        );
        if !external && recheck.is_some() && f.validation_revision == u64::MAX {
            return Err(BricksError::quota("form.validation_exhausted"));
        }
        self.rule_revision = next;
        f.required = required;
        self.pending_requests[idx] = None;
        if external {
            // 規則更新不是伺服器撤銷。只有改值或明確清除才可解除阻擋。
            return Ok(None);
        }
        f.validation = FieldValidationState::Unknown;
        recheck
            .map(|request| self.begin_field_validation(key, request))
            .transpose()
    }

    /// <summary>註冊版次屬於整張表單，改變後其他欄位的舊票也無法再結案。</summary>
    fn registration_changed(&mut self) {
        self.registration_revision = self.registration_revision.saturating_add(1);
        self.invalidate_pending();
    }

    /// <summary>撤銷全部在途驗證，保留已結案的警告與外部錯誤。</summary>
    pub fn invalidate_pending(&mut self) {
        self.pending_requests.fill(None);
        for slot in &mut self.fields[..self.len] {
            if let Some(f) = slot
                && matches!(f.validation, FieldValidationState::Validating { .. })
            {
                f.validation = FieldValidationState::Unknown;
            }
        }
    }

    /// 清除指定欄位回饋外觀：不改 `EditRevision`，但必使該目標舊驗證票失效（INV-30）。
    pub fn clear_feedback(&mut self, key: FieldKey) -> Result<(), BricksError> {
        let idx = self
            .find_index(key)
            .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
        self.pending_requests[idx] = None;
        if let Some(f) = &mut self.fields[idx] {
            f.validation_revision = f.validation_revision.saturating_add(1);
            f.validation = FieldValidationState::Unknown;
        }
        Ok(())
    }

    /// 設定外部伺服器錯誤，標記 `external = true`，避免被晚到規則結果無聲覆蓋（INV-30）。
    pub fn set_external_error(
        &mut self,
        key: FieldKey,
        code: &'static str,
    ) -> Result<(), BricksError> {
        let idx = self
            .find_index(key)
            .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
        self.pending_requests[idx] = None;
        if let Some(f) = &mut self.fields[idx] {
            f.validation_revision = f.validation_revision.saturating_add(1);
            f.validation = FieldValidationState::Error {
                code,
                external: true,
            };
        }
        Ok(())
    }

    /// 發起單一欄位的部分驗證票（未選欄位狀態完全保留，INV-27）。
    pub fn begin_field_validation(
        &mut self,
        key: FieldKey,
        request: RequestId,
    ) -> Result<ValidationTicket, BricksError> {
        if !request.is_valid() {
            return Err(BricksError::invalid("form.invalid_request"));
        }
        let idx = self
            .find_index(key)
            .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
        let f = self.fields[idx]
            .as_mut()
            .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
        // 即使同號驗證重試，耗盡後也不可重新發出與舊票相同的版次。
        let rev = f
            .validation_revision
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("form.validation_exhausted"))?;
        f.validation_revision = rev;
        f.validation = FieldValidationState::Validating { ticket_rev: rev };
        self.pending_requests[idx] = Some((request, self.rule_revision));
        Ok(ValidationTicket {
            owner: self.submission.owner,
            request,
            form_mount: self.form_mount,
            field: f.key,
            field_mount: f.mount,
            edit_revision: f.edit_revision,
            rule_revision: self.rule_revision,
            registration_revision: self.registration_revision,
            validation_revision: rev,
        })
    }

    /// <summary>套用驗證結果時，來源、掛載、版本與請求須完全相符，且每張驗證票只能結案一次（INV-26、INV-30）。</summary>
    pub fn apply_validation(
        &mut self,
        ticket: ValidationTicket,
        outcome: FieldValidationState,
    ) -> bool {
        let Some(idx) = self.validation_index(ticket) else {
            return false;
        };
        if matches!(outcome, FieldValidationState::Validating { .. }) {
            return false;
        }
        let Some(f) = &mut self.fields[idx] else {
            return false;
        };
        self.pending_requests[idx] = None;
        f.validation = outcome;
        true
    }

    /// <summary>單欄與跨欄共用完全相同的核對，只有整批通過後才能寫入回饋。</summary>
    fn validation_index(&self, ticket: ValidationTicket) -> Option<usize> {
        if ticket.owner != self.submission.owner
            || ticket.form_mount != self.form_mount
            || ticket.registration_revision != self.registration_revision
        {
            return None;
        }
        let idx = self.find_index(ticket.field)?;
        let f = self.fields[idx].as_ref()?;
        if f.mount != ticket.field_mount
            || self.pending_requests[idx] != Some((ticket.request, ticket.rule_revision))
            || f.edit_revision != ticket.edit_revision
            || f.validation_revision != ticket.validation_revision
        {
            return None;
        }
        // 僅接受與目前在途驗證票完全匹配之單次結案，杜絕重放覆寫或覆蓋外部錯誤
        if f.validation
            != (FieldValidationState::Validating {
                ticket_rev: ticket.validation_revision,
            })
        {
            return None;
        }
        Some(idx)
    }

    /// 是否有欄位仍在非同步驗證中。
    pub fn has_validating_fields(&self) -> bool {
        self.fields[..self.len]
            .iter()
            .flatten()
            .any(|f| matches!(f.validation, FieldValidationState::Validating { .. }))
    }

    /// 取得第一個含錯誤的欄位鍵（用於提交失敗後自動聚焦第一個可修正欄位）。
    pub fn first_error_field(&self) -> Option<FieldKey> {
        self.fields[..self.len]
            .iter()
            .flatten()
            .find(|f| matches!(f.validation, FieldValidationState::Error { .. }))
            .map(|f| f.key)
    }

    /// <summary>只調整導覽順序。先核對完整排列再替換兩張表，保留驗證票及提交版次。</summary>
    pub fn reorder(&mut self, keys: &[FieldKey]) -> Result<(), BricksError> {
        if keys.len() != self.len {
            return Err(BricksError::invalid("form.incomplete_order"));
        }
        if self.fields[..self.len]
            .iter()
            .flatten()
            .map(|f| f.key)
            .eq(keys.iter().copied())
        {
            return Ok(());
        }
        let mut fields = [None; MAX_FIELDS];
        let mut requests = [None; MAX_FIELDS];
        let mut links = [ValueLink::EMPTY; MAX_FIELDS];
        for (i, key) in keys.iter().enumerate() {
            if keys[..i].contains(key) {
                return Err(BricksError::invalid("form.duplicate_order"));
            }
            let from = self
                .find_index(*key)
                .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
            fields[i] = self.fields[from];
            requests[i] = self.pending_requests[from];
            links[i] = self.value_links[from];
        }
        self.navigation_revision = self
            .navigation_revision
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("form.navigation_exhausted"))?;
        self.fields = fields;
        self.pending_requests = requests;
        self.value_links = links;
        Ok(())
    }

    /// <summary>視覺順序只供導覽與通知，不能取代資料順序。</summary>
    pub const fn navigation_revision(&self) -> u64 {
        self.navigation_revision
    }

    /// <summary>依業務順序取得目前的穩定欄位鍵。</summary>
    pub fn data_order(&self) -> &[FieldKey] {
        &self.data_order[..self.len]
    }

    /// <summary>資料順序具有業務意義時重新核對完整排列。變更路徑後取消舊驗證，保留原值與鍵盤導覽順序。</summary>
    pub fn reorder_data(&mut self, keys: &[FieldKey]) -> Result<bool, BricksError> {
        if keys == self.data_order() {
            return Ok(false);
        }
        if keys.len() != self.len
            || keys
                .iter()
                .enumerate()
                .any(|(i, key)| keys[..i].contains(key) || self.find_index(*key).is_none())
        {
            return Err(BricksError::invalid("form.invalid_data_order"));
        }
        if self.registration_revision == u64::MAX {
            return Err(BricksError::quota("form.registration_exhausted"));
        }
        self.data_order[..self.len].copy_from_slice(keys);
        self.registration_changed();
        // 已完成的本地跨列規則可能依賴順序，不能沿用。借用回饋與外部錯誤由原提供者持有。
        for field in self.fields[..self.len].iter_mut().flatten() {
            if field.ownership != FieldOwnership::BorrowedSemantics
                && !matches!(
                    field.validation,
                    FieldValidationState::Error { external: true, .. }
                )
            {
                field.validation = FieldValidationState::Unknown;
            }
        }
        Ok(true)
    }

    /// <summary>按當前導覽順序提供警告，不改動凍結的欄位值或驗證結果。</summary>
    pub fn warnings(&self) -> impl Iterator<Item = (FieldKey, &'static str)> + '_ {
        self.fields[..self.len]
            .iter()
            .flatten()
            .filter_map(|field| {
                if let FieldValidationState::Warning { code } = field.validation {
                    return Some((field.key, code));
                }
                None
            })
    }

    /// <summary>取得值與全部驗證版次的凍結記錄。業務值由呼叫端以同一提交票保存。</summary>
    pub fn freeze(
        &mut self,
        action: ActionId,
        request: RequestId,
    ) -> Result<SubmissionReview<MAX_FIELDS>, BricksError> {
        let snapshot = self.begin_submission(action, request)?;
        Ok(SubmissionReview {
            key: self.submission,
            snapshot,
            fields: self.fields,
            dispatched: false,
        })
    }

    /// <summary>核對完整凍結資料並一次性交付。應用在成功回傳後才移交同一份值，不應在確認之前發出業務請求。</summary>
    pub fn dispatch_review(
        &self,
        review: &mut SubmissionReview<MAX_FIELDS>,
        policy: WarningPolicy,
        confirmed: Option<SubmissionKey>,
    ) -> Result<SubmissionSnapshot, BricksError> {
        if review.dispatched {
            return Err(BricksError::stale("form.already_dispatched"));
        }
        self.check_review(review)?;
        if policy == WarningPolicy::RequireConfirmation
            && self.warnings().next().is_some()
            && confirmed != Some(review.key)
        {
            return Err(BricksError::invalid("form.confirm_warnings"));
        }
        review.dispatched = true;
        Ok(review.snapshot)
    }

    /// <summary>交付前依鍵核對，不以陣列位置判斷資格。單純排序不會使值失效。</summary>
    pub fn check_review(&self, review: &SubmissionReview<MAX_FIELDS>) -> Result<(), BricksError> {
        let s = review.snapshot;
        if self.submission != review.key
            || self.active_submission != Some(s)
            || self.form_mount != s.form_mount
        {
            return Err(BricksError::stale("form.stale_submission"));
        }
        if self.registration_revision != s.registration_revision {
            return Err(BricksError::stale("form.registration_changed"));
        }
        if self.rule_revision != s.rule_revision {
            return Err(BricksError::stale("form.rules_changed"));
        }
        if self.edit_revision != s.edit_revision {
            return Err(BricksError::stale("form.edited"));
        }
        if self.review_interrupted
            || self.is_composing()
            || review
                .fields
                .iter()
                .flatten()
                .any(|f| self.field(f.key) != Some(f))
        {
            return Err(BricksError::stale("form.feedback_changed"));
        }
        Ok(())
    }

    /// 凍結唯一提交快照：組字中、尚有驗證在途、有錯誤或在途重複提交一律阻擋（INV-28）。
    pub fn begin_submission(
        &mut self,
        action: ActionId,
        request: RequestId,
    ) -> Result<SubmissionSnapshot, BricksError> {
        if !self.form_mount.is_valid() || !action.is_valid() || !request.is_valid() {
            return Err(BricksError::invalid("form.invalid_submission"));
        }
        if self.is_composing() {
            return Err(BricksError::invalid("form.composing"));
        }
        if self.active_submission.is_some() {
            return Err(BricksError::action_busy("form.submission_in_flight"));
        }
        if self.value_links[..self.len].iter().any(|link| link.pending) {
            return Err(BricksError::action_busy("form.value_pending"));
        }
        if self.has_validating_fields() {
            return Err(BricksError::action_busy("form.validation_in_flight"));
        }
        if self.first_error_field().is_some() {
            return Err(BricksError::invalid("form.has_errors"));
        }
        // 登錄具體值的欄位必須完成本輪驗證。舊式只登錄中繼資料的應用仍可自行執行同步規則。
        if self.fields[..self.len]
            .iter()
            .zip(&self.value_links)
            .any(|(field, link)| {
                link.is_bound()
                    && field.is_some_and(|f| f.validation == FieldValidationState::Unknown)
            })
        {
            return Err(BricksError::invalid("form.not_validated"));
        }
        if self.len == 0 {
            return Err(BricksError::invalid("form.empty"));
        }
        // 每次成功凍結才前進。取消後以相同動作與請求重試，原確認內容也不能復用。
        self.submission.serial = self
            .submission
            .serial
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("form.submission_exhausted"))?;
        let snap = SubmissionSnapshot {
            form_mount: self.form_mount,
            action,
            request,
            edit_revision: self.edit_revision,
            rule_revision: self.rule_revision,
            registration_revision: self.registration_revision,
            field_count: self.len,
        };
        self.review_interrupted = false;
        self.active_submission = Some(snap);
        Ok(snap)
    }

    /// <summary>跨回合使用凍結識別結案。後續編輯不影響已交付的寫入，但舊提交不再有權解鎖新提交。</summary>
    pub fn complete_review(&mut self, key: SubmissionKey) -> Result<bool, BricksError> {
        let active = self
            .active_submission
            .filter(|_| self.submission == key)
            .ok_or_else(|| BricksError::stale("form.stale_submission"))?;
        self.complete_submission(active.request)
    }

    /// <summary>只撤回原來一輪，拒絕誤送到新候選或其他表單的取消。</summary>
    pub fn abort_review(&mut self, key: SubmissionKey) -> bool {
        self.submission == key && self.abort_submission()
    }

    /// <summary>同一表單同步結案，回傳 `Ok(is_draft_still_fresh)`，同時核對編輯、規則與註冊三個版次。跨回合請用 `complete_review`。</summary>
    pub fn complete_submission(&mut self, request: RequestId) -> Result<bool, BricksError> {
        let Some(active) = self.active_submission else {
            return Err(BricksError::stale("form.no_active_submission"));
        };
        if active.request != request {
            return Err(BricksError::stale("form.stale_submission"));
        }
        self.active_submission = None;
        let still_clean = active.edit_revision == self.edit_revision
            && active.rule_revision == self.rule_revision
            && active.registration_revision == self.registration_revision;
        Ok(still_clean)
    }

    /// 卸載或取消在途提交（不觸發業務成功副作用）。
    pub fn abort_submission(&mut self) -> bool {
        self.active_submission.take().is_some()
    }

    fn find_index(&self, key: FieldKey) -> Option<usize> {
        self.fields[..self.len]
            .iter()
            .position(|slot| matches!(slot, Some(f) if f.key == key))
    }
}
