//! 核取、操作列及邏輯焦點彼此獨立。宿主先確認焦點及編輯器狀態，再交付正規化的命令。
use super::{
    BricksError, Hash, ListNavKey, ListStore, ScopeCommand, SelectionMode, SelectionScope,
};
use core::fmt;

/// <summary>離開列表不清除操作列。沒有可接手的列時，宿主把焦點還給列表本身。</summary>
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ListFocus<K> {
    Outside,
    Fallback,
    Row(K),
}

impl<K> fmt::Debug for ListFocus<K> {
    /// <summary>診斷不輸出列鍵。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Outside => "Outside",
            Self::Fallback => "Fallback",
            Self::Row(_) => "Row",
        })
    }
}

/// <summary>宿主轉譯鍵盤、讀屏及輔助按鈕。啟動由應用註冊，不跟隨選取。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ListCommand {
    Navigate(ListNavKey),
    ExtendHere,
    SelectAll(SelectionScope),
    Activate,
    Escape,
}

/// <summary>每次分派讀取當輪的編輯器與輸入法狀態，避免複製全選鍵給外層列表。</summary>
#[derive(Clone, Copy, Debug, Default)]
pub struct ListInput {
    pub editing: bool,
    pub composing: bool,
    pub activation_registered: bool,
}

/// <summary>只有明確啟動才回傳可交給應用的列，其他命令依焦點和選取版次重繪。</summary>
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ListOutcome<K> {
    Ignored,
    Handled,
    Activate(K),
}
impl<K> fmt::Debug for ListOutcome<K> {
    /// <summary>只保留動作類別。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ignored => "Ignored",
            Self::Handled => "Handled",
            Self::Activate(_) => "Activate",
        })
    }
}

impl<K: Copy + Ord + Hash, const N: usize> ListStore<K, N> {
    /// <summary>焦點不依賴目前掛載的列數。</summary>
    pub const fn focus(&self) -> ListFocus<K> {
        self.focus
    }

    /// <summary>宿主通知實際焦點。工具列、核取方塊取得焦點時都不改目前操作列。</summary>
    pub fn set_focus(&mut self, target: ListFocus<K>) -> Result<(), BricksError> {
        self.ensure_open()?;
        if matches!(target,ListFocus::Row(key) if self.order_index(key).is_none()) {
            return Err(BricksError::stale("list.focus_missing"));
        }
        self.focus = target;
        Ok(())
    }

    /// <summary>刪除焦點列時依原導覽順序找下一個存活鍵，再往前查找。完整取代已先撤銷列焦點。</summary>
    pub(super) fn retain_focus(&mut self, incoming: &[Option<K>]) {
        let ListFocus::Row(key) = self.focus else {
            return;
        };
        if incoming.contains(&Some(key)) {
            return;
        }
        let old = &self.order[..self.order_len];
        let replacement = self.order_index(key).and_then(|index| {
            old[index + 1..]
                .iter()
                .chain(old[..index].iter().rev())
                .find(|k| incoming.contains(k))
                .copied()
                .flatten()
        });
        self.focus = replacement.map_or(ListFocus::Fallback, ListFocus::Row);
    }

    /// <summary>僅在列表擁有焦點時消費鍵盤。停用列可供導覽，但不能藉空白或範圍選取改動。</summary>
    pub fn list_input(
        &mut self,
        input: ListInput,
        command: ListCommand,
        page: &[K],
    ) -> Result<ListOutcome<K>, BricksError> {
        self.ensure_open()?;
        if input.editing || input.composing || self.focus == ListFocus::Outside {
            return Ok(ListOutcome::Ignored);
        }
        match command {
            ListCommand::Navigate(key) => {
                self.handle_key(key);
            }
            ListCommand::ExtendHere => {
                if let ListFocus::Row(key) = self.focus {
                    self.try_toggle(key, true, SelectionMode::Multiple)?;
                }
            }
            ListCommand::SelectAll(scope) => {
                self.apply_scope(scope, page, ScopeCommand::Select)?;
            }
            ListCommand::Escape => self.clear_anchor(),
            ListCommand::Activate => {
                if let ListFocus::Row(key) = self.focus {
                    if input.activation_registered {
                        self.current_row = Some(key);
                        return Ok(ListOutcome::Activate(key));
                    }
                }
                return Ok(ListOutcome::Ignored);
            }
        }
        Ok(ListOutcome::Handled)
    }
}
