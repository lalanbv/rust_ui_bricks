//! 表單狀態、驗證票、部分驗證與提交快照狀態機（INV-26..30）。
//!
//! 整合 Element Plus / Ant Design / Vuetify 欄位註冊與驗證規則，全部熱路徑固定容量零配置。

use bricks_tokens::{ActionId, BricksError, FieldKey, MountId, RequestId};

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
    snapshot: SubmissionSnapshot,
    fields: [Option<FieldMeta>; MAX_FIELDS],
}

/// <summary>固定容量零配置表單核心引擎（支援靜態編譯期欄位上限 `MAX_FIELDS`）。</summary>
#[derive(Debug)]
pub struct FormEngine<const MAX_FIELDS: usize> {
    pub form_mount: MountId,
    fields: [Option<FieldMeta>; MAX_FIELDS],
    pending_requests: [Option<RequestId>; MAX_FIELDS],
    len: usize,
    edit_revision: u64,
    rule_revision: u64,
    registration_revision: u64,
    composing_field: Option<FieldKey>,
    active_submission: Option<SubmissionSnapshot>,
}

impl<const MAX_FIELDS: usize> FormEngine<MAX_FIELDS> {
    pub const fn new(form_mount: MountId) -> Self {
        Self {
            form_mount,
            fields: [None; MAX_FIELDS],
            pending_requests: [None; MAX_FIELDS],
            len: 0,
            edit_revision: 1,
            rule_revision: 1,
            registration_revision: 1,
            composing_field: None,
            active_submission: None,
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
        self.fields[self.len] = Some(FieldMeta {
            key,
            mount,
            ownership,
            required,
            edit_revision: self.edit_revision,
            validation_revision: 1,
            validation: FieldValidationState::Unknown,
        });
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
        }
        self.len -= 1;
        self.fields[self.len] = None;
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
        self.edit_revision = self.edit_revision.saturating_add(1);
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
        self.rule_revision
    }

    /// <summary>註冊版次屬於整張表單，改變後其他欄位的舊票也無法再結案。</summary>
    fn registration_changed(&mut self) {
        self.registration_revision = self.registration_revision.saturating_add(1);
        self.invalidate_pending();
    }

    /// <summary>撤銷全部在途驗證，保留已結案的警告與外部錯誤。</summary>
    fn invalidate_pending(&mut self) {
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
        f.validation_revision = f.validation_revision.saturating_add(1);
        let rev = f.validation_revision;
        f.validation = FieldValidationState::Validating { ticket_rev: rev };
        self.pending_requests[idx] = Some(request);
        Ok(ValidationTicket {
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

    /// 套用驗證結果：必須 6 個維度完全相符、處於對應 `Validating` 票且單次消耗防重放（INV-26、INV-30）。
    pub fn apply_validation(
        &mut self,
        ticket: ValidationTicket,
        outcome: FieldValidationState,
    ) -> bool {
        if ticket.form_mount != self.form_mount
            || ticket.rule_revision != self.rule_revision
            || ticket.registration_revision != self.registration_revision
        {
            return false;
        }
        let Some(idx) = self.find_index(ticket.field) else {
            return false;
        };
        let Some(f) = &mut self.fields[idx] else {
            return false;
        };
        if f.mount != ticket.field_mount
            || self.pending_requests[idx] != Some(ticket.request)
            || matches!(outcome, FieldValidationState::Validating { .. })
            || f.edit_revision != ticket.edit_revision
            || f.validation_revision != ticket.validation_revision
        {
            return false;
        }
        // 僅接受與目前在途驗證票完全匹配之單次結案，杜絕重放覆寫或覆蓋外部錯誤
        if f.validation
            != (FieldValidationState::Validating {
                ticket_rev: ticket.validation_revision,
            })
        {
            return false;
        }
        self.pending_requests[idx] = None;
        f.validation = outcome;
        true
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
        let mut fields = [None; MAX_FIELDS];
        let mut requests = [None; MAX_FIELDS];
        for (i, key) in keys.iter().enumerate() {
            if keys[..i].contains(key) {
                return Err(BricksError::invalid("form.duplicate_order"));
            }
            let from = self
                .find_index(*key)
                .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
            fields[i] = self.fields[from];
            requests[i] = self.pending_requests[from];
        }
        self.fields = fields;
        self.pending_requests = requests;
        Ok(())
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
            snapshot,
            fields: self.fields,
        })
    }

    /// <summary>交付前依鍵核對，不以陣列位置判斷資格。單純排序不會使值失效。</summary>
    pub fn check_review(&self, review: &SubmissionReview<MAX_FIELDS>) -> Result<(), BricksError> {
        let s = review.snapshot;
        if self.active_submission != Some(s) || self.form_mount != s.form_mount {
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
        if self.is_composing()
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
        if self.has_validating_fields() {
            return Err(BricksError::action_busy("form.validation_in_flight"));
        }
        if self.first_error_field().is_some() {
            return Err(BricksError::invalid("form.has_errors"));
        }
        let snap = SubmissionSnapshot {
            form_mount: self.form_mount,
            action,
            request,
            edit_revision: self.edit_revision,
            rule_revision: self.rule_revision,
            registration_revision: self.registration_revision,
            field_count: self.len,
        };
        self.active_submission = Some(snap);
        Ok(snap)
    }

    /// 結案提交：回傳 `Ok(is_draft_still_fresh)`，同時核對編輯、規則與註冊三個版次。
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
