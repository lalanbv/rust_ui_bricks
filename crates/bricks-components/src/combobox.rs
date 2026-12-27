//! 搜尋單選的草稿與結果版次。核心不持有宿主清單或非同步任務。
use crate::{ComboboxSpec, Control, EditError, EditStamp, Proposal};
use bricks_behavior::{ComboboxDecision, ComboboxEngine, ComboboxOption, ComboboxPhase};
use bricks_tokens::{BricksError, MountId};
use core::fmt;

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

/// <summary>每個掛載持有一份。傳入借用字串時不需要配置器，原生介面可使用 String。</summary>
pub struct ComboboxState<T> {
    model: Control<ComboboxEngine>,
    draft: T,
    remote: bool,
    pending: bool,
}

impl<T> fmt::Debug for ComboboxState<T> {
    /// <summary>診斷只保留版次與等待狀態，避免記錄查詢或已選資料。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComboboxState")
            .field("model", &self.model)
            .field("pending", &self.pending)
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
            pending: false,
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
        self.enabled() && self.model.value().can_submit() && !self.pending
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
            self.pending = false;
        }
        Ok(())
    }

    /// <summary>權威資料回填，即使鍵相同也作廢未決輸入和外部請求。</summary>
    pub fn reset(&mut self, confirmed: u64) -> Result<(), EditError> {
        self.model.replace(ComboboxEngine::new(confirmed))?;
        self.draft = T::default();
        self.pending = false;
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
        self.pending.then(|| (self.stamp(), self.query()))
    }

    /// <summary>先核對掛載和版次，成功才原地替換應用的結果。遲到、重複或跨欄回覆不會清空現有清單。</summary>
    pub fn resolve<R>(&mut self, reply: Proposal<R>, current: &mut R) -> Result<(), EditError> {
        let rows = self.model.check(reply)?;
        if !self.pending {
            return Err(EditError::Invalid);
        }
        self.model.invalidate()?;
        self.pending = false;
        *current = rows;
        Ok(())
    }

    /// <summary>清單、鍵盤與點擊共用相同篩選條件。外部模式信任本輪查詢的結果次序與比對規則。</summary>
    pub fn visible(&self, item: &ComboboxOption<'_>) -> bool {
        if !self.expanded() || self.pending {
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
        use ComboboxAction as Action;
        let action = self.model.check(proposal)?;
        let mut next = *self.model.value();
        let mut pending = self.pending;
        let mut draft = None;
        let decision = match action {
            Action::Open if !self.expanded() => {
                pending = self.remote;
                next.open()
            }
            Action::Input(text) => {
                pending = self.remote;
                draft = Some(text);
                next.on_edit()
            }
            Action::Cancel => next.escape(),
            Action::Blur => next.blur(),
            _ if !self.expanded() || self.pending => return Err(EditError::Invalid),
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
        self.model.replace(next)?;
        self.pending = pending && self.expanded();
        if !next.is_unresolved() {
            self.draft = T::default();
        } else if let Some(text) = draft {
            self.draft = text;
        }
        Ok(decision)
    }
}
