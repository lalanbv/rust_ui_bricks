//! 應用保留具體型別的值，表單只持有固定容量的連結。識別只在登錄與提議時推進。
use super::{FieldOwnership, FieldValidationState, FormEngine};
use bricks_tokens::{BricksError, FieldKey, MountId, RequestId};
use core::fmt;

#[derive(Clone, Copy, Debug)]
pub(super) struct ValueLink {
    serial: u64,
    pub(super) pending: bool,
}

impl ValueLink {
    /// <summary>零保留給沒有型別化草稿的中繼資料欄位。</summary>
    pub(super) fn is_bound(self) -> bool {
        self.serial != 0
    }

    pub(super) const EMPTY: Self = Self {
        serial: 0,
        pending: false,
    };
}

/// <summary>由原表單產生，同一欄位連續提出相同值也必須分開核准。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProposalKey {
    owner: u64,
    serial: u64,
}

/// <summary>只有使用者編輯屬於輸入事件。正規化需由呼叫端明確要求。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeReason {
    User,
    Program,
    Reset,
    Clear,
    Normalize,
}

/// <summary>空值在登錄時明確給定。操作及診斷不得把原始內容轉成字串。</summary>
pub enum FieldOperation<T> {
    Edit(T),
    SetValue(T),
    SetBaseline(T),
    ResetToBaseline,
    ClearValues,
    ClearFeedback,
    Normalize(T),
}

impl<T> fmt::Debug for FieldOperation<T> {
    /// <summary>日誌只列出操作類別。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Edit(_) => "Edit",
            Self::SetValue(_) => "SetValue",
            Self::SetBaseline(_) => "SetBaseline",
            Self::ResetToBaseline => "ResetToBaseline",
            Self::ClearValues => "ClearValues",
            Self::ClearFeedback => "ClearFeedback",
            Self::Normalize(_) => "Normalize",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldEffect {
    Unchanged,
    BaselineChanged,
    FeedbackCleared,
    Proposed(ChangeReason, ProposalKey),
    Changed(ChangeReason),
}

/// <summary>錯誤阻止警告執行時，與已執行且沒有警告分開。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningStage {
    NotRun,
    Passed,
    Warning(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleReport {
    pub state: FieldValidationState,
    pub warnings: WarningStage,
}

/// <summary>應用持有的欄位。小型值直接存放，文字可使用借用切片或應用自己的穩定識別。每次重掛重新登錄。</summary>
pub struct FieldDraft<T> {
    field: FieldKey,
    stamp: ProposalKey,
    current: T,
    baseline: T,
    empty: T,
    proposed: Option<(ChangeReason, T)>,
}

impl<T> fmt::Debug for FieldDraft<T> {
    /// <summary>僅公開身分和是否待答，不讓基準、草稿或提議進入日誌。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FieldDraft")
            .field("field", &self.field)
            .field("pending", &self.proposed.is_some())
            .finish_non_exhaustive()
    }
}

impl<const N: usize> FormEngine<N> {
    /// <summary>同時登錄中繼資料與型別化初值，明確指定清空值。只借語義的欄位由應用管理值，仍用 register_field 登錄。</summary>
    pub fn register_value<T: Copy + Eq>(
        &mut self,
        key: FieldKey,
        mount: MountId,
        ownership: FieldOwnership,
        required: bool,
        initial: T,
        empty: T,
    ) -> Result<FieldDraft<T>, BricksError> {
        if ownership == FieldOwnership::BorrowedSemantics {
            return Err(BricksError::invalid("form.borrowed_value"));
        }
        let serial = self
            .next_link
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("form.value_link_exhausted"))?;
        let idx = self.len;
        self.register_field(key, mount, ownership, required)?;
        self.next_link = serial;
        self.value_links[idx] = ValueLink {
            serial,
            pending: false,
        };
        Ok(FieldDraft {
            field: key,
            stamp: ProposalKey {
                owner: self.submission.owner,
                serial,
            },
            current: initial,
            baseline: initial,
            empty,
            proposed: None,
        })
    }
}

impl<T: Copy + Eq> FieldDraft<T> {
    /// <summary>已確認值，待答提議不會改動此值。</summary>
    pub fn value(&self) -> T {
        self.current
    }

    /// <summary>目前用於重設的基準。</summary>
    pub fn baseline(&self) -> T {
        self.baseline
    }

    /// <summary>只比較正式值與基準，不推論是否驗證通過。</summary>
    pub fn is_dirty(&self) -> bool {
        self.current != self.baseline
    }

    /// <summary>由應用決定如何呈現及確認提議。核准前仍會再核對表單。</summary>
    pub fn proposal(&self) -> Option<(ProposalKey, T)> {
        self.proposed.map(|(_, value)| (self.stamp, value))
    }

    /// <summary>找回排序後的新位置。跨表單、重掛、移除及外部直接寫入都使舊草稿失效。</summary>
    fn index<const N: usize>(&self, form: &FormEngine<N>) -> Result<usize, BricksError> {
        form.find_index(self.field)
            .filter(|&i| {
                let link = form.value_links[i];
                form.submission.owner == self.stamp.owner
                    && link.serial == self.stamp.serial
                    && link.pending == self.proposed.is_some()
            })
            .ok_or_else(|| BricksError::stale("form.stale_value"))
    }

    /// <summary>一次寫入只推進一次回饋版次。相同值的重設仍須撤銷驗證，但不製造第二次值變動。</summary>
    fn commit<const N: usize>(
        &mut self,
        form: &mut FormEngine<N>,
        idx: usize,
        value: T,
        reason: ChangeReason,
    ) -> Result<FieldEffect, BricksError> {
        let changed = value != self.current;
        let reset = matches!(reason, ChangeReason::Reset | ChangeReason::Clear);
        if changed {
            form.record_edit(self.field)?;
            self.current = value;
        } else if reset {
            form.clear_feedback(self.field)?;
        }
        self.proposed = None;
        form.value_links[idx] = ValueLink {
            serial: self.stamp.serial,
            pending: false,
        };
        Ok(if changed {
            FieldEffect::Changed(reason)
        } else if reset {
            FieldEffect::FeedbackCleared
        } else {
            FieldEffect::Unchanged
        })
    }

    /// <summary>程式設值為應用正式回填，受控編輯、重設、清空及正規化則先送出提議。單改基準不清除回饋。</summary>
    pub fn apply<const N: usize>(
        &mut self,
        form: &mut FormEngine<N>,
        operation: FieldOperation<T>,
    ) -> Result<FieldEffect, BricksError> {
        let idx = self.index(form)?;
        let (reason, value) = match operation {
            FieldOperation::Edit(value) => (ChangeReason::User, value),
            FieldOperation::SetValue(value) => (ChangeReason::Program, value),
            FieldOperation::Normalize(value) => (ChangeReason::Normalize, value),
            FieldOperation::ResetToBaseline => (ChangeReason::Reset, self.baseline),
            FieldOperation::ClearValues => (ChangeReason::Clear, self.empty),
            FieldOperation::ClearFeedback => {
                form.clear_feedback(self.field)?;
                return Ok(FieldEffect::FeedbackCleared);
            }
            FieldOperation::SetBaseline(value) => {
                if value == self.baseline {
                    return Ok(FieldEffect::Unchanged);
                }
                self.baseline = value;
                form.review_interrupted |= form.active_submission.is_some();
                if matches!(self.proposed, Some((ChangeReason::Reset, _))) {
                    self.proposed = None;
                    form.value_links[idx].pending = false;
                }
                return Ok(FieldEffect::BaselineChanged);
            }
        };
        let controlled =
            form.fields[idx].is_some_and(|f| f.ownership == FieldOwnership::Controlled);
        if !controlled
            || reason == ChangeReason::Program
            || (value == self.current
                && !matches!(reason, ChangeReason::Reset | ChangeReason::Clear))
        {
            return self.commit(form, idx, value, reason);
        }
        let serial = form
            .next_link
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("form.value_link_exhausted"))?;
        if matches!(reason, ChangeReason::Reset | ChangeReason::Clear) {
            form.clear_feedback(self.field)?;
        }
        form.review_interrupted |= form.active_submission.is_some();
        form.next_link = serial;
        form.value_links[idx] = ValueLink {
            serial,
            pending: true,
        };
        self.stamp.serial = serial;
        self.proposed = Some((reason, value));
        Ok(FieldEffect::Proposed(reason, self.stamp))
    }

    /// <summary>受控欄位只結案目前的提議。拒絕時保留正式值，重送不得改動新提議。</summary>
    pub fn resolve<const N: usize>(
        &mut self,
        form: &mut FormEngine<N>,
        ticket: ProposalKey,
        accept: bool,
    ) -> Result<FieldEffect, BricksError> {
        let idx = self.index(form)?;
        let (reason, value) = self
            .proposed
            .filter(|_| ticket == self.stamp)
            .ok_or_else(|| BricksError::stale("form.stale_proposal"))?;
        if !accept || value == self.current {
            self.proposed = None;
            form.value_links[idx].pending = false;
            return Ok(FieldEffect::Unchanged);
        }
        self.commit(form, idx, value, reason)
    }

    /// <summary>明確驗證才呼叫應用規則。先檢查型別宣告的空值，再執行錯誤和警告階段。回呼只借用值，不能插入表單寫入。</summary>
    pub fn validate<const N: usize>(
        &self,
        form: &mut FormEngine<N>,
        request: RequestId,
        error: impl FnOnce(T) -> Option<&'static str>,
        warning: impl FnOnce(T) -> Option<&'static str>,
    ) -> Result<RuleReport, BricksError> {
        let idx = self.index(form)?;
        let f = form.fields[idx].ok_or_else(|| BricksError::stale("form.field_not_found"))?;
        if !request.is_valid() {
            return Err(BricksError::invalid("form.invalid_request"));
        }
        if self.proposed.is_some() || form.composing_field == Some(self.field) {
            return Err(BricksError::action_busy("form.value_pending"));
        }
        if matches!(
            f.validation,
            FieldValidationState::Error { external: true, .. }
        ) {
            return Ok(RuleReport {
                state: f.validation,
                warnings: WarningStage::NotRun,
            });
        }
        let issue = if f.required && self.current == self.empty {
            Some("form.required")
        } else {
            error(self.current)
        };
        let (state, warnings) = if let Some(code) = issue {
            (
                FieldValidationState::Error {
                    code,
                    external: false,
                },
                WarningStage::NotRun,
            )
        } else if let Some(code) = warning(self.current) {
            (
                FieldValidationState::Warning { code },
                WarningStage::Warning(code),
            )
        } else {
            (FieldValidationState::Valid, WarningStage::Passed)
        };
        let ticket = form.begin_field_validation(self.field, request)?;
        if !form.apply_validation(ticket, state) {
            return Err(BricksError::stale("form.stale_validation"));
        }
        Ok(RuleReport { state, warnings })
    }
}
