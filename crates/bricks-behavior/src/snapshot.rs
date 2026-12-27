//! 單一視窗共用的定額表單快照。借用期間由表單持有提交資格，業務交付後改由應用持有完整值。
use crate::{
    FormEngine,
    form::{SubmissionKey, SubmissionReview},
    text::Value,
};
use bricks_tokens::{ActionId, BricksError, FieldKey, RequestId};
use core::cell::{Cell, RefCell, RefMut};

/// <summary>已移交的整份值。跨執行緒只能攜帶識別與完整欄位，不借用視窗資料。</summary>
#[derive(Debug)]
#[must_use]
pub struct FrozenValues<const FIELDS: usize = 32> {
    key: SubmissionKey,
    fields: [Option<(FieldKey, Value)>; FIELDS],
}

impl<const FIELDS: usize> FrozenValues<FIELDS> {
    /// <summary>與原表單的 complete_review 或 abort_review 配對，不能在另一個表單結案。</summary>
    pub const fn key(&self) -> SubmissionKey {
        self.key
    }

    /// <summary>欄位鍵獨立於畫面順序。空字串仍會回傳有值，缺席才回傳無值。</summary>
    pub fn get(&self, key: FieldKey) -> Option<&str> {
        self.fields
            .iter()
            .flatten()
            .find(|(k, _)| *k == key)
            .map(|(_, value)| value.get())
    }
}

/// <summary>預設固定四份、每份三十二欄、每欄二百五十六位元組。資料之外另有鍵、長度與借用狀態。</summary>
#[derive(Debug)]
pub struct SnapshotPool<const SLOTS: usize = 4, const FIELDS: usize = 32> {
    slots: [RefCell<Option<FrozenValues<FIELDS>>>; SLOTS],
    closing: Cell<bool>,
}

impl<const SLOTS: usize, const FIELDS: usize> Default for SnapshotPool<SLOTS, FIELDS> {
    /// <summary>冷建立時一次保留全部槽，包含零容量情形。輸入和清理均不再擴容。</summary>
    fn default() -> Self {
        Self {
            slots: [const { RefCell::new(None) }; SLOTS],
            closing: Cell::new(false),
        }
    }
}

impl<const SLOTS: usize, const FIELDS: usize> SnapshotPool<SLOTS, FIELDS> {
    /// <summary>先取得空槽，完整檢查鍵、容量和編碼長度，再開始提交。任何一步拒絕都不留下半份快照。</summary>
    pub fn freeze<'a>(
        &'a self,
        form: &'a mut FormEngine<FIELDS>,
        action: ActionId,
        request: RequestId,
        values: &[(FieldKey, &str)],
    ) -> Result<SnapshotLease<'a, FIELDS>, BricksError> {
        if self.closing.get() {
            return Err(BricksError::stale("snapshot.closing"));
        }
        let mut slot = self
            .slots
            .iter()
            .find_map(|candidate| candidate.try_borrow_mut().ok())
            .ok_or_else(|| BricksError::quota("snapshot.full"))?;
        if values.len() != form.field_count() {
            return Err(BricksError::invalid("snapshot.incomplete"));
        }
        let mut fields = [None; FIELDS];
        for (i, &(key, text)) in values.iter().enumerate() {
            if form.field(key).is_none() || values[..i].iter().any(|(k, _)| *k == key) {
                return Err(BricksError::invalid("snapshot.invalid_field"));
            }
            fields[i] = Some((key, Value::copy(text)?));
        }
        let review = form.freeze(action, request)?;
        *slot = Some(FrozenValues {
            key: review.key(),
            fields,
        });
        Ok(SnapshotLease {
            slot,
            form,
            review,
            closing: &self.closing,
        })
    }

    /// <summary>每份未交付的候選都獨佔一個借用，毋須維護另一份可漂移的計數。</summary>
    pub fn occupied(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.try_borrow().is_err())
            .count()
    }

    /// <summary>同步撤銷全部未交付的發布權，回報仍在借用的位置。歸還後才可確認清空。</summary>
    pub fn begin_close(&self) -> usize {
        self.closing.set(true);
        self.occupied()
    }
}

/// <summary>單次候選。放棄、提早返回、警告未確認和交付前過期都會歸還表單和快照位置。</summary>
#[derive(Debug)]
#[must_use]
pub struct SnapshotLease<'a, const FIELDS: usize> {
    slot: RefMut<'a, Option<FrozenValues<FIELDS>>>,
    form: &'a mut FormEngine<FIELDS>,
    review: SubmissionReview<FIELDS>,
    closing: &'a Cell<bool>,
}

impl<const FIELDS: usize> SnapshotLease<'_, FIELDS> {
    /// <summary>確認期間允許編輯及重新排序。交付前重新比對欄位、規則及掛載狀態。</summary>
    pub fn form_mut(&mut self) -> &mut FormEngine<FIELDS> {
        self.form
    }

    /// <summary>消耗候選並轉移凍結值。應用完成後用完整識別結案，畫面關閉不會自動重送。</summary>
    pub fn deliver(mut self, confirm_warnings: bool) -> Result<FrozenValues<FIELDS>, BricksError> {
        if self.closing.get() {
            return Err(BricksError::stale("snapshot.closing"));
        }
        self.form.check_review(&self.review)?;
        if !confirm_warnings && self.form.warnings().next().is_some() {
            return Err(BricksError::invalid("snapshot.confirm_warnings"));
        }
        self.slot
            .take()
            .ok_or_else(|| BricksError::stale("snapshot.released"))
    }
}

impl<const FIELDS: usize> Drop for SnapshotLease<'_, FIELDS> {
    /// <summary>只撤銷尚未移交的那一次凍結，不能誤傷呼叫端在同張表單上建立的新候選。</summary>
    fn drop(&mut self) {
        if self.slot.take().is_some() {
            self.form.abort_review(self.review.key());
        }
    }
}
