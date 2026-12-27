//! 篩選使用固定容量的有界群組。草稿由應用持有，只有完整驗證後才向原掛載簽發新查詢。
use super::{ListStore, QueryTicket, next_revision};
use bricks_tokens::{BricksError, RequestId};
use core::{fmt, hash::Hash};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    All,
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueOrder {
    Set,
    Sequence,
}

/// <summary>整份篩選集只有一個核准者。受控模式要先提交候選再由應用確認。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterOwnership {
    Local,
    Controlled,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FilterClause<T, const V: usize> {
    column: u32,
    join: Join,
    order: ValueOrder,
    values: [Option<T>; V],
    len: usize,
}
impl<T, const V: usize> fmt::Debug for FilterClause<T, V> {
    /// <summary>保留數量與操作，避免記錄查詢內容。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilterClause")
            .field("column", &self.column)
            .field("count", &self.len)
            .field("join", &self.join)
            .field("order", &self.order)
            .finish()
    }
}
impl<T, const V: usize> FilterClause<T, V> {
    /// <summary>與欄位顯示位置無關的結構鍵。</summary>
    pub fn column(&self) -> u32 {
        self.column
    }
    /// <summary>組內逐值條件的邏輯。</summary>
    pub fn join(&self) -> Join {
        self.join
    }
    /// <summary>提供組內類型給應用層的範圍或集合述詞。</summary>
    pub fn order(&self) -> ValueOrder {
        self.order
    }
    /// <summary>不包含預留空槽，保留已宣告的值次序。</summary>
    pub fn values(&self) -> impl Iterator<Item = &T> {
        self.values[..self.len].iter().flatten()
    }
    /// <summary>依群組邏輯短路，範圍等有序組合可直接讀取原序列。</summary>
    pub fn matches(&self, predicate: impl FnMut(&T) -> bool) -> bool {
        match self.join {
            Join::All => self.values().all(predicate),
            Join::Any => self.values().any(predicate),
        }
    }
}

/// <summary>欄位按識別排序，集合值按值去重。有序序列的重複項是正式語義，必須保留。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppliedFilterSet<T, const G: usize, const V: usize> {
    join: Join,
    clauses: [Option<FilterClause<T, V>>; G],
    len: usize,
}
impl<T: Copy + Ord, const G: usize, const V: usize> AppliedFilterSet<T, G, V> {
    /// <summary>空篩選集不限制任何資料列。</summary>
    pub const fn new(join: Join) -> Self {
        Self {
            join,
            clauses: [None; G],
            len: 0,
        }
    }
    /// <summary>按欄位鍵依序取出，供本地述詞及供應者讀取同一份條件。</summary>
    pub fn clauses(&self) -> impl Iterator<Item = &FilterClause<T, V>> {
        self.clauses[..self.len].iter().flatten()
    }
    /// <summary>取得欄位間組合政策。</summary>
    pub fn join(&self) -> Join {
        self.join
    }
    /// <summary>在應用讀取的單列上測試各組條件。沒有篩選時一律保留。</summary>
    pub fn matches(&self, predicate: impl FnMut(&FilterClause<T, V>) -> bool) -> bool {
        self.len == 0
            || match self.join {
                Join::All => self.clauses().all(predicate),
                Join::Any => self.clauses().any(predicate),
            }
    }
    /// <summary>以完整候選取代一個欄位。空集合移除該欄，超出容量時保留原有所有欄位。</summary>
    pub fn replace(
        &mut self,
        column: u32,
        join: Join,
        order: ValueOrder,
        values: &[T],
    ) -> Result<(), BricksError> {
        let pos = self.clauses().take_while(|c| c.column < column).count();
        let found = self
            .clauses
            .get(pos)
            .is_some_and(|slot| slot.is_some_and(|c| c.column == column));
        if values.is_empty() {
            if found {
                self.clauses.copy_within(pos + 1..self.len, pos);
                self.len -= 1;
                self.clauses[self.len] = None;
            }
            return Ok(());
        }
        if !found && self.len == G {
            return Err(BricksError::quota("list.filter_columns"));
        }
        if values.len() > V {
            return Err(BricksError::quota("list.filter_values"));
        }
        let mut group = FilterClause {
            column,
            join,
            order,
            values: [None; V],
            len: 0,
        };
        for &value in values {
            let index = if order == ValueOrder::Set {
                match group.values[..group.len].binary_search(&Some(value)) {
                    Ok(_) => continue,
                    Err(i) => i,
                }
            } else {
                group.len
            };
            group.values.copy_within(index..group.len, index + 1);
            group.values[index] = Some(value);
            group.len += 1;
        }
        if !found {
            self.clauses.copy_within(pos..self.len, pos + 1);
            self.len += 1;
        }
        self.clauses[pos] = Some(group);
        Ok(())
    }
    /// <summary>不足兩件時且或的結果相同。比較語義時忽略該差異，草稿仍保留下一次新增時需要的政策。</summary>
    fn equivalent(&self, other: &Self) -> bool {
        self.len == other.len
            && (self.len < 2 || self.join == other.join)
            && self.clauses().zip(other.clauses()).all(|(a, b)| {
                a.column == b.column
                    && a.order == b.order
                    && a.values == b.values
                    && (a.len < 2 || a.join == b.join)
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Authority {
    owner: u64,
    binding: u64,
}

/// <summary>一次性的應用核准，包含草稿內容、掛載、提議及條件版次。診斷只含身分與數量。</summary>
#[derive(Debug)]
#[must_use]
pub struct FilterProposal<T, const G: usize, const V: usize> {
    authority: Authority,
    serial: u64,
    revision: u64,
    condition: u64,
    candidate: AppliedFilterSet<T, G, V>,
}
impl<T, const G: usize, const V: usize> FilterProposal<T, G, V> {
    /// <summary>只借用建立提議時的正式候選，之後的編輯不會改動此值。</summary>
    pub fn candidate(&self) -> &AppliedFilterSet<T, G, V> {
        &self.candidate
    }
}

/// <summary>預設值、編輯中條件與已發布條件分開保存。預設值可非空。</summary>
#[derive(Debug)]
pub struct FilterDraft<T, const G: usize, const V: usize> {
    authority: Authority,
    ownership: FilterOwnership,
    defaults: AppliedFilterSet<T, G, V>,
    editing: AppliedFilterSet<T, G, V>,
    applied: AppliedFilterSet<T, G, V>,
    serial: u64,
    revision: u64,
}

impl<K: Copy + Ord + Hash, const N: usize> ListStore<K, N> {
    /// <summary>由應用提供目前已套用的條件和重設目標。重新綁定使原控制者的所有延後回覆失效。</summary>
    pub fn bind_filters<T: Copy + Ord, const G: usize, const V: usize>(
        &mut self,
        ownership: FilterOwnership,
        defaults: AppliedFilterSet<T, G, V>,
        applied: AppliedFilterSet<T, G, V>,
    ) -> Result<FilterDraft<T, G, V>, BricksError> {
        self.bind_owner()?;
        self.filter_binding = next_revision(self.filter_binding)?;
        Ok(FilterDraft {
            authority: Authority {
                owner: self.owner,
                binding: self.filter_binding,
            },
            ownership,
            defaults,
            editing: applied,
            applied,
            serial: 0,
            revision: 1,
        })
    }
}

impl<T: Copy + Ord, const G: usize, const V: usize> FilterDraft<T, G, V> {
    /// <summary>只讀正式條件。</summary>
    pub fn applied(&self) -> &AppliedFilterSet<T, G, V> {
        &self.applied
    }
    /// <summary>只讀編輯中條件，可複製到候選後一併套用。</summary>
    pub fn editing(&self) -> &AppliedFilterSet<T, G, V> {
        &self.editing
    }
    /// <summary>草稿改變不推進列表的條件版次。</summary>
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// <summary>整份候選一次進入草稿，失敗時維持原版次。</summary>
    pub fn edit(&mut self, candidate: AppliedFilterSet<T, G, V>) -> Result<(), BricksError> {
        if self.editing != candidate {
            self.revision = next_revision(self.revision)?;
            self.editing = candidate;
        }
        Ok(())
    }
    /// <summary>明確捨棄編輯並撤回待答提議，即使草稿和正式值已經相等。</summary>
    pub fn cancel(&mut self) -> Result<(), BricksError> {
        let serial = next_revision(self.serial)?;
        self.edit(self.applied)?;
        self.serial = serial;
        Ok(())
    }
    /// <summary>重設回應用預設值。仍須明確套用。</summary>
    pub fn reset(&mut self) -> Result<(), BricksError> {
        self.edit(self.defaults)
    }
    /// <summary>清空所有條件，保留群組的組合政策。</summary>
    pub fn clear(&mut self) -> Result<(), BricksError> {
        self.edit(AppliedFilterSet::new(self.editing.join))
    }
    /// <summary>查詢、關閉和同集合號重掛都由原掛載核對。</summary>
    fn verify<K: Copy + Ord + Hash, const N: usize>(
        &self,
        store: &ListStore<K, N>,
    ) -> Result<(), BricksError> {
        store.ensure_open()?;
        if self.authority.owner != store.owner || self.authority.binding != store.filter_binding {
            return Err(BricksError::stale("list.filter_binding"));
        }
        Ok(())
    }
    /// <summary>受控程式可在回覆前反覆編輯，只有最新提議可用。語義未改時不分配請求或提議。</summary>
    pub fn propose<K: Copy + Ord + Hash, const N: usize>(
        &mut self,
        store: &ListStore<K, N>,
    ) -> Result<Option<FilterProposal<T, G, V>>, BricksError> {
        self.verify(store)?;
        if self.ownership != FilterOwnership::Controlled {
            return Err(BricksError::invalid("list.filter_local"));
        }
        if self.editing.equivalent(&self.applied) {
            return Ok(None);
        }
        self.serial = next_revision(self.serial)?;
        Ok(Some(FilterProposal {
            authority: self.authority,
            serial: self.serial,
            revision: self.revision,
            condition: store.condition_revision,
            candidate: self.editing,
        }))
    }
    /// <summary>局部擁有者傳空核准。受控擁有者消耗提議及決定。拒絕後仍可編輯，只有套用變更才呼叫請求分配器。</summary>
    pub fn apply<K: Copy + Ord + Hash, const N: usize>(
        &mut self,
        store: &mut ListStore<K, N>,
        approval: Option<(FilterProposal<T, G, V>, bool)>,
        mut exists: impl FnMut(u32) -> bool,
        request: impl FnOnce() -> Result<RequestId, BricksError>,
    ) -> Result<Option<QueryTicket>, BricksError> {
        self.verify(store)?;
        match (self.ownership, approval) {
            (FilterOwnership::Controlled, Some((proposal, accept))) => {
                if proposal.authority != self.authority
                    || proposal.serial != self.serial
                    || proposal.revision != self.revision
                    || proposal.condition != store.condition_revision
                    || proposal.candidate != self.editing
                {
                    return Err(BricksError::stale("list.stale_filter"));
                }
                if !accept {
                    return Ok(None);
                }
            }
            (FilterOwnership::Local, None) => {}
            _ => return Err(BricksError::invalid("list.filter_ownership")),
        }
        if self.editing.clauses().any(|c| !exists(c.column)) {
            return Err(BricksError::stale("list.filter_schema_changed"));
        }
        if self.editing.equivalent(&self.applied) {
            return Ok(None);
        }
        let ticket = store.try_begin_query(request()?, true)?;
        self.applied = self.editing;
        Ok(Some(ticket))
    }
}
