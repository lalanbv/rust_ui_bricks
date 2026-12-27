//! 由應用持有的受控值。介面只取得本輪憑據，稍後交付的輸入必須仍屬於同一次掛載和版次。
use bricks_tokens::{BricksError, MountId};
use core::fmt;

/// <summary>本輪輸入的來源。外觀重繪沿用原版次，替換資料、權限或選項時需使舊版次失效。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditStamp {
    mount: MountId,
    revision: u64,
}

impl EditStamp {
    /// <summary>計算下一筆變更需要的來源，達到上限時絕不回繞。</summary>
    pub(crate) fn next(self) -> Option<Self> {
        Some(Self {
            revision: self.revision.checked_add(1)?,
            ..self
        })
    }
    /// <summary>在建立檢視時捕捉憑據，遲到的回呼仍應使用建立當時的憑據。</summary>
    pub fn propose<T>(self, value: T) -> Proposal<T> {
        Proposal { stamp: self, value }
    }

    /// <summary>提供宿主建立固定識別；不得把變動中的版次當成焦點識別。</summary>
    pub const fn mount(self) -> MountId {
        self.mount
    }
}

/// <summary>攜帶候選值的訊息。診斷輸出不顯示欄位內容。</summary>
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Proposal<T> {
    stamp: EditStamp,
    value: T,
}

impl<T> fmt::Debug for Proposal<T> {
    /// <summary>只輸出來源，避免日誌暴露輸入文字。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Proposal")
            .field("stamp", &self.stamp)
            .finish_non_exhaustive()
    }
}

/// <summary>拒收原因。錯誤不會改寫正式值或消耗版次。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    ForeignMount,
    Stale,
    Disabled,
    Invalid,
    Unchanged,
    Exhausted,
}

/// <summary>每個掛載獨佔一份狀態，不可複製。沒有全域表，固定值不需要配置器。</summary>
pub struct Control<T> {
    stamp: EditStamp,
    value: T,
    enabled: bool,
}

impl<T> fmt::Debug for Control<T> {
    /// <summary>避免要求內容實作診斷介面，欄位的值永不輸出。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Control")
            .field("stamp", &self.stamp)
            .field("enabled", &self.enabled)
            .finish_non_exhaustive()
    }
}

impl<T> Control<T> {
    /// <summary>僅在新掛載時建立。移除後重新掛載必須使用新的識別。</summary>
    pub fn new(mount: MountId, value: T) -> Result<Self, BricksError> {
        if !mount.is_valid() {
            return Err(BricksError::invalid("control.mount"));
        }
        Ok(Self {
            stamp: EditStamp { mount, revision: 0 },
            value,
            enabled: true,
        })
    }

    /// <summary>取得正式值的借用，宿主不得繞過版本檢查直接改寫。</summary>
    pub const fn value(&self) -> &T {
        &self.value
    }

    /// <summary>在建構回呼時取得來源。不要在處理佇列時重新蓋章。</summary>
    pub const fn stamp(&self) -> EditStamp {
        self.stamp
    }

    /// <summary>過期的權限不能在控制項再次啟用後復活。</summary>
    pub fn set_enabled(&mut self, enabled: bool) -> Result<(), EditError> {
        if enabled != self.enabled {
            self.invalidate()?;
            self.enabled = enabled;
        }
        Ok(())
    }

    /// <summary>提供建立檢視時同步停用外觀和互動。</summary>
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    /// <summary>選項重排或驗證條件被替換時，即使正式值未變也應撤銷既有提議。</summary>
    pub fn invalidate(&mut self) -> Result<(), EditError> {
        self.stamp = self.stamp.next().ok_or(EditError::Exhausted)?;
        Ok(())
    }

    /// <summary>由應用權威回填，無條件作廢舊回呼。計數用完時須重新掛載。</summary>
    pub fn replace(&mut self, value: T) -> Result<(), EditError> {
        self.replace_enabled(value, self.enabled)
    }

    /// <summary>一次撤銷舊版次並同步值與權限，避免版次耗盡時只套用一半變更。</summary>
    pub(crate) fn replace_enabled(&mut self, value: T, enabled: bool) -> Result<(), EditError> {
        self.invalidate()?;
        self.value = value;
        self.enabled = enabled;
        Ok(())
    }

    /// <summary>先核對掛載、版次與權限，再交給本庫內對應的狀態機處理。</summary>
    pub(crate) fn check<U>(&self, proposal: Proposal<U>) -> Result<U, EditError> {
        if self.stamp.mount != proposal.stamp.mount {
            return Err(EditError::ForeignMount);
        }
        if self.stamp != proposal.stamp {
            return Err(EditError::Stale);
        }
        if !self.enabled {
            return Err(EditError::Disabled);
        }
        Ok(proposal.value)
    }

    /// <summary>在判斷候選值前先檢查來源。驗證函式只應讀取規則，正式狀態只在成功時推進一次。</summary>
    pub fn commit(
        &mut self,
        proposal: Proposal<T>,
        valid: impl FnOnce(&T) -> bool,
    ) -> Result<(), EditError>
    where
        T: PartialEq,
    {
        let value = self.check(proposal)?;
        if self.value == value {
            return Err(EditError::Unchanged);
        }
        if !valid(&value) {
            return Err(EditError::Invalid);
        }
        self.replace(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// <summary>到達最後一個可表示版次後，所有寫入均失敗並保留舊狀態。</summary>
    #[test]
    fn exhausted_revision_is_atomic() -> Result<(), BricksError> {
        let mut control = Control::new(bricks_tokens::IdAllocator::new().next_id()?, 3)?;
        control.stamp.revision = u64::MAX;
        assert_eq!(
            control.commit(control.stamp().propose(4), |_| true),
            Err(EditError::Exhausted)
        );
        assert_eq!(control.set_enabled(false), Err(EditError::Exhausted));
        assert_eq!(*control.value(), 3);
        assert!(control.enabled());
        Ok(())
    }
}
