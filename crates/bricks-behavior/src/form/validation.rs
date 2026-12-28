//! 部分驗證以穩定欄位鍵指定讀取與輸出。應用在表單借用以外求值，回填前一次核對所有參與欄位。
use super::*;

/// <summary>明確空選取不代表全部。借用回饋的欄位可作為依賴，但不能接收本機規則輸出。</summary>
#[derive(Debug, Clone, Copy)]
pub enum ValidationSelection<'a> {
    All,
    Explicit(&'a [FieldKey]),
}

/// <summary>單條靜態依賴。選取任一輸入即涵蓋該規則的全部輸出，輸出不會遞迴觸發其他規則。</summary>
#[derive(Debug, Clone, Copy)]
pub struct ValidationRule<'a> {
    pub inputs: &'a [FieldKey],
    pub outputs: &'a [FieldKey],
}

/// <summary>整張表單的當前結果。保留獨立的驗證中數量，即使其他欄位已出錯。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationStatus {
    Blocked,
    Validating,
    Indeterminate,
    PassedWithWarnings,
    Passed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ValidationReport {
    pub selected: usize,
    pub updated: usize,
    pub passed: usize,
    pub warnings: usize,
    pub errors: usize,
    pub validating: usize,
    pub unknown: usize,
    pub excluded: usize,
}
impl ValidationReport {
    /// <summary>沒有主動欄位或尚未完整判定，不得推論為整表通過。</summary>
    pub const fn status(&self) -> ValidationStatus {
        if self.errors > 0 {
            ValidationStatus::Blocked
        } else if self.validating > 0 {
            ValidationStatus::Validating
        } else if self.unknown > 0 || (self.warnings == 0 && self.passed == 0) {
            ValidationStatus::Indeterminate
        } else if self.warnings > 0 {
            ValidationStatus::PassedWithWarnings
        } else {
            ValidationStatus::Passed
        }
    }
}

/// <summary>呼叫端保存本輪選取、讀取版次與各輸出票。只保存識別，不保存應用值或回呼。</summary>
#[must_use = "完成驗證後交回結果，放棄請呼叫 cancel_validation_batch"]
#[derive(Debug)]
pub struct ValidationBatch<const N: usize> {
    selected: [Option<FieldKey>; N],
    dependencies: [Option<(FieldKey, u64)>; N],
    outputs: [Option<ValidationTicket>; N],
}
impl<const N: usize> ValidationBatch<N> {
    /// <summary>列出應用最初選定的欄位。</summary>
    pub fn selected(&self) -> impl Iterator<Item = FieldKey> + '_ {
        self.selected.iter().flatten().copied()
    }
    /// <summary>列出實際需要回報結果的欄位。每個穩定鍵最多出現一次。</summary>
    pub fn outputs(&self) -> impl Iterator<Item = FieldKey> + '_ {
        self.outputs.iter().flatten().map(|t| t.field)
    }
}
impl<const N: usize> FormEngine<N> {
    /// <summary>不啟動新驗證，直接彙整各欄最新公開狀態。</summary>
    pub fn validation_report(&self) -> ValidationReport {
        let mut report = ValidationReport::default();
        for field in self.fields[..self.len].iter().flatten() {
            if field.ownership == FieldOwnership::BorrowedSemantics {
                report.excluded += 1;
                continue;
            }
            match field.validation {
                FieldValidationState::Valid => report.passed += 1,
                FieldValidationState::Error { .. } => report.errors += 1,
                FieldValidationState::Warning { .. } => report.warnings += 1,
                FieldValidationState::Unknown => report.unknown += 1,
                FieldValidationState::Validating { .. } => report.validating += 1,
            }
        }
        report
    }

    /// <summary>只接受有界、已登錄的鍵與規則。預檢所有額度和版次後，才一次把覆蓋欄位轉入驗證中。</summary>
    pub fn begin_validation_batch(
        &mut self,
        selection: ValidationSelection<'_>,
        rules: &[ValidationRule<'_>],
        request: RequestId,
    ) -> Result<ValidationBatch<N>, BricksError> {
        if matches!(selection, ValidationSelection::Explicit([])) {
            return Err(BricksError::invalid("form.empty_selection"));
        }
        if !request.is_valid() {
            return Err(BricksError::invalid("form.invalid_request"));
        }
        if self.is_composing() {
            return Err(BricksError::action_busy("form.composing"));
        }
        if rules.len() > N {
            return Err(BricksError::quota("form.max_rules"));
        }
        let mut batch = ValidationBatch {
            selected: [None; N],
            dependencies: [None; N],
            outputs: [None; N],
        };
        let check = |key| {
            self.find_index(key)
                .ok_or_else(|| BricksError::stale("form.field_not_found"))
        };
        match selection {
            ValidationSelection::All => {
                for (i, f) in self.fields[..self.len].iter().flatten().enumerate() {
                    if f.ownership != FieldOwnership::BorrowedSemantics {
                        batch.selected[i] = Some(f.key);
                    }
                }
            }
            ValidationSelection::Explicit(keys) => {
                if keys.len() > N {
                    return Err(BricksError::quota("form.max_fields"));
                }
                for &key in keys {
                    batch.selected[check(key)?] = Some(key);
                }
            }
        }
        let mut covered = batch.selected;
        for rule in rules {
            if rule.inputs.is_empty()
                || rule.outputs.is_empty()
                || rule.inputs.len() > N
                || rule.outputs.len() > N
            {
                return Err(BricksError::invalid("form.invalid_rule"));
            }
            let mut applies = false;
            for &key in rule.inputs {
                applies |= batch.selected[check(key)?].is_some();
            }
            for &key in rule.outputs {
                let index = check(key)?;
                if applies {
                    covered[index] = Some(key);
                }
            }
            if applies {
                for &key in rule.inputs {
                    let index = check(key)?;
                    let field = self.fields[index]
                        .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
                    batch.dependencies[index] = Some((key, field.edit_revision));
                }
            }
        }
        if !covered.iter().any(Option::is_some) {
            return Err(BricksError::invalid("form.no_active_fields"));
        }
        for &key in covered.iter().flatten() {
            let field = self
                .field(key)
                .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
            if field.ownership == FieldOwnership::BorrowedSemantics {
                return Err(BricksError::invalid("form.borrowed_feedback"));
            }
            // 伺服器錯誤仍綁定同一值，必須先編輯或明確清除，不能以開始本機驗證覆蓋。
            if matches!(
                field.validation,
                FieldValidationState::Error { external: true, .. }
            ) {
                return Err(BricksError::invalid("form.external_feedback"));
            }
            if field.validation_revision == u64::MAX {
                return Err(BricksError::quota("form.validation_exhausted"));
            }
        }
        for (i, key) in covered.into_iter().enumerate() {
            if let Some(key) = key {
                batch.outputs[i] = Some(self.begin_field_validation(key, request)?);
            }
        }
        Ok(batch)
    }

    /// <summary>撤回仍屬於該輪的票，其他輪次已取代的回饋不得改寫。</summary>
    pub fn cancel_validation_batch(&mut self, batch: &ValidationBatch<N>) -> usize {
        let mut cancelled = 0;
        for &ticket in batch.outputs.iter().flatten() {
            if self.apply_validation(ticket, FieldValidationState::Unknown) {
                cancelled += 1;
            }
        }
        cancelled
    }

    /// <summary>輸出集合完整且所有依賴仍然有效才發布。格式有誤可修正後再送，過期只撤回本輪仍在途的輸出。</summary>
    pub fn apply_validation_batch(
        &mut self,
        batch: &ValidationBatch<N>,
        results: &[(FieldKey, FieldValidationState)],
    ) -> Result<ValidationReport, BricksError> {
        if results.len() != batch.outputs().count()
            || results.iter().enumerate().any(|(i, (key, state))| {
                matches!(
                    state,
                    FieldValidationState::Validating { .. }
                        | FieldValidationState::Unknown
                        | FieldValidationState::Error { external: true, .. }
                ) || results[..i].iter().any(|(k, _)| k == key)
                    || !batch.outputs().any(|k| k == *key)
            })
        {
            return Err(BricksError::invalid("form.invalid_results"));
        }
        let mut indices = [0; N];
        let stale = batch
            .dependencies
            .iter()
            .flatten()
            .any(|&(key, rev)| self.field(key).is_none_or(|f| f.edit_revision != rev))
            || batch.outputs.iter().flatten().any(|ticket| {
                self.validation_index(*ticket).is_none()
                    || ticket.rule_revision != self.rule_revision
            });
        if stale {
            self.cancel_validation_batch(batch);
            return Err(BricksError::stale("form.stale_batch"));
        }
        for (i, (key, _)) in results.iter().enumerate() {
            indices[i] = self
                .find_index(*key)
                .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
        }
        for (&idx, &(_, outcome)) in indices.iter().zip(results) {
            self.pending_requests[idx] = None;
            if let Some(f) = &mut self.fields[idx] {
                f.validation = outcome;
            }
        }
        Ok(ValidationReport {
            selected: batch.selected().count(),
            updated: results.len(),
            ..self.validation_report()
        })
    }
}
