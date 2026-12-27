//! 表頭、範圍選取、控制式提議與交付共用同一份鍵和資格。
use super::{
    BricksError, CollectionId, Hash, HeaderCheckState, ListStore, RowEntry, SelectedKey,
    SelectionActionTicket, SelectionScope, next_revision,
};
use bricks_tokens::ActionId;
mod tree;
pub use tree::{TreeCheck, TreeIndex, TreeLink, TreeSelection};

/// <summary>可操作的列只在指定範圍內變動。</summary>
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScopeCommand {
    Select,
    Clear,
    Invert,
}

/// <summary>表頭呈現與能否發命令彼此獨立。沒有可操作列時仍可呈現停用列的核取狀態。</summary>
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScopeHeader {
    pub state: HeaderCheckState,
    pub command_enabled: bool,
    pub eligible: usize,
    pub selected_eligible: usize,
}

/// <summary>單選的重複點擊只有在可取消模式才清除。</summary>
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionMode {
    Single,
    SingleOptional,
    Multiple,
}

/// <summary>範圍失效時仍執行目標單列並提供可辨識的結果。</summary>
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionChange {
    Unchanged,
    Single,
    Range,
    RangeAnchorStale,
    Scope,
}

/// <summary>同一掛載與正式資料基準，跨窗同號和撤回後重掛仍不可互換。</summary>
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Basis {
    owner: u64,
    collection: CollectionId,
    data: u64,
    selection: u64,
}

/// <summary>以不可複製的值傳遞單次確認權。取出的摘要本身無權提交。</summary>
pub struct SelectionAction<K: Copy + Eq + Ord + Hash, const N: usize> {
    basis: Basis,
    action: ActionId,
    scope: SelectionScope,
    order: u64,
    filter: u64,
    condition: u64,
    page: [Option<K>; N],
    report: SelectionActionTicket<K, N>,
}
impl<K: Copy + Eq + Ord + Hash, const N: usize> SelectionAction<K, N> {
    /// <summary>提供確認視窗唯讀的目標與排除統計。</summary>
    pub const fn report(&self) -> &SelectionActionTicket<K, N> {
        &self.report
    }
    /// <summary>應用指定的業務動作鍵。</summary>
    pub const fn action(&self) -> ActionId {
        self.action
    }
}

/// <summary>預備選取存於呼叫端的固定陣列，未確認以前不會改寫公開資料。</summary>
#[derive(Debug)]
struct Candidate<K: Copy + Eq + Ord + Hash, const N: usize> {
    items: [Option<SelectedKey<K>>; N],
    len: usize,
    change: SelectionChange,
    anchor: Option<(K, u64)>,
    current: Option<K>,
}

/// <summary>提議只有原列表可以接受，拒絕或有較新意圖時保留正式資料和焦點。</summary>
pub struct SelectionProposal<K: Copy + Eq + Ord + Hash, const N: usize> {
    basis: Basis,
    serial: u64,
    order: u64,
    current: Option<K>,
    focus: super::ListFocus<K>,
    anchor: Option<(K, u64)>,
    candidate: Candidate<K, N>,
}
impl<K: Copy + Eq + Ord + Hash, const N: usize> SelectionProposal<K, N> {
    /// <summary>供應用審查待發布的列鍵與世代。</summary>
    pub fn proposed(&self) -> &[Option<SelectedKey<K>>] {
        &self.candidate.items[..self.candidate.len]
    }
}

impl<K: Copy + Eq + Ord + Hash, const N: usize> ListStore<K, N> {
    /// <summary>共用批次核對基準。結束掛載時收回所有簽發權。</summary>
    fn basis(&self) -> Basis {
        Basis {
            owner: self.owner,
            collection: self.collection_id,
            data: self.collection_revision,
            selection: self.selection_revision,
        }
    }

    /// <summary>核取依鍵與世代判斷。舊世代佔用的鍵只能經明確核對或清除再使用。</summary>
    fn selectable(&self, row: RowEntry<K>) -> bool {
        row.eligible
            && !self.selected[..self.selected_len]
                .iter()
                .flatten()
                .any(|s| s.key == row.key && s.incarnation != row.incarnation)
    }

    /// <summary>先移除符合命令的舊項，再加入新目標，讓滿載下的反轉也只按最終容量判定。</summary>
    fn plan(
        &self,
        command: ScopeCommand,
        rows: impl Iterator<Item = RowEntry<K>> + Clone,
    ) -> Result<Candidate<K, N>, BricksError> {
        self.ensure_open()?;
        let mut candidate = Candidate {
            items: [None; N],
            len: 0,
            change: SelectionChange::Unchanged,
            anchor: None,
            current: self.current_row,
        };
        let mut removals = [false; N];
        let mut eligible = false;
        for row in rows.clone().filter(|r| self.selectable(*r)) {
            eligible = true;
            if command != ScopeCommand::Select {
                if let Some(i) = self.selected[..self.selected_len]
                    .iter()
                    .position(|s| s.is_some_and(|v| v.key == row.key))
                {
                    removals[i] = true;
                }
            }
        }
        if !eligible {
            return Err(BricksError::invalid("list.no_eligible_rows"));
        }
        for (i, &slot) in self.selected[..self.selected_len].iter().enumerate() {
            if !removals[i] {
                candidate.items[candidate.len] = slot;
                candidate.len += 1;
            } else {
                candidate.change = SelectionChange::Scope;
            }
        }
        if command != ScopeCommand::Clear {
            for row in rows.filter(|r| self.selectable(*r) && !self.is_selected(r.key)) {
                // 禁止為騰出容量而自動清理已分離的過期選取項，交給應用明確核對。
                if candidate.len >= N {
                    return Err(BricksError::quota("list.max_selected"));
                }
                candidate.items[candidate.len] = Some(SelectedKey {
                    key: row.key,
                    incarnation: row.incarnation,
                });
                candidate.len += 1;
                candidate.change = SelectionChange::Scope;
            }
        }
        Ok(candidate)
    }

    /// <summary>單一發布點。選取沒有改變時不推進版次，也不會讓待確認票無故失效。</summary>
    fn commit_selection(&mut self, next: Candidate<K, N>) -> Result<SelectionChange, BricksError> {
        if next.change != SelectionChange::Unchanged {
            self.selection_revision = next_revision(self.selection_revision)?;
            self.selected = next.items;
            self.selected_len = next.len;
            self.anchor = next.anchor;
            self.current_row = next.current;
            if matches!(
                next.change,
                SelectionChange::Range | SelectionChange::RangeAnchorStale
            ) {
                self.focus = next
                    .current
                    .map_or(super::ListFocus::Fallback, super::ListFocus::Row);
            }
        }
        Ok(next.change)
    }

    /// <summary>區間以實際順序重新求得。傳入頁面的鍵也必須連續且同序，不能跳過隱藏列。</summary>
    fn plan_row(
        &self,
        key: K,
        extend: bool,
        mode: SelectionMode,
        page: Option<&[K]>,
    ) -> Result<Candidate<K, N>, BricksError> {
        self.ensure_open()?;
        let target = self
            .find_row(key)
            .filter(|row| self.selectable(*row) && page.is_none_or(|p| p.contains(&key)))
            .ok_or_else(|| BricksError::invalid("list.row_not_selectable"))?;
        let selected = self.is_selected(key);
        let command = if selected {
            ScopeCommand::Clear
        } else {
            ScopeCommand::Select
        };
        let range = if extend && mode == SelectionMode::Multiple {
            self.anchor.and_then(|(anchor, rev)| {
                if rev != self.order_revision || !self.selectable(self.find_row(anchor)?) {
                    return None;
                }
                let a = self.order_index(anchor)?;
                let b = self.order_index(key)?;
                let slice = &self.order[a.min(b)..=a.max(b)];
                if let Some(page) = page {
                    let start = page.iter().position(|&k| Some(k) == slice[0])?;
                    if !page
                        .get(start..)?
                        .iter()
                        .copied()
                        .map(Some)
                        .take(slice.len())
                        .eq(slice.iter().copied())
                    {
                        return None;
                    }
                }
                Some(slice)
            })
        } else {
            None
        };
        let mut next = if let Some(slice) = range {
            let mut next = self.plan(
                command,
                slice.iter().flatten().filter_map(|&k| self.find_row(k)),
            )?;
            next.change = SelectionChange::Range;
            next.anchor = self.anchor;
            next
        } else {
            let mut next = if mode == SelectionMode::Multiple {
                self.plan(command, core::iter::once(target))?
            } else {
                // 切換模式也不能藉由單選替換，悄悄清除先前保留的停用列或分離項。
                if self.selected[..self.selected_len]
                    .iter()
                    .flatten()
                    .any(|item| {
                        !self
                            .find_row(item.key)
                            .is_some_and(|row| row.eligible && row.incarnation == item.incarnation)
                    })
                {
                    return Err(BricksError::invalid("list.clear_preserved_first"));
                }
                let mut single = Candidate {
                    items: [None; N],
                    len: 0,
                    change: SelectionChange::Single,
                    anchor: None,
                    current: self.current_row,
                };
                if !selected || mode == SelectionMode::Single {
                    single.items[0] = Some(SelectedKey {
                        key,
                        incarnation: target.incarnation,
                    });
                    single.len = 1;
                }
                if self.selected[..self.selected_len] == single.items[..single.len] {
                    single.change = SelectionChange::Unchanged;
                }
                single
            };
            if next.change != SelectionChange::Unchanged {
                next.change = if extend && mode == SelectionMode::Multiple {
                    SelectionChange::RangeAnchorStale
                } else {
                    SelectionChange::Single
                };
                next.anchor = Some((key, self.order_revision));
            }
            next
        };
        // 點擊核取方塊僅設定錨點。範圍導覽才同步移動目前操作列。
        if extend && mode == SelectionMode::Multiple {
            next.current = Some(key);
        }
        Ok(next)
    }

    /// <summary>限可見範圍內的列。起點不在該範圍或排序不一致時降為單筆，拒絕中間夾有隱藏列。</summary>
    pub fn toggle_in_scope(&mut self, key: K, extend: bool, scope: &[K]) -> bool {
        self.plan_row(key, extend, SelectionMode::Multiple, Some(scope))
            .and_then(|next| self.commit_selection(next))
            .is_ok()
    }

    /// <summary>切換單筆或 Shift 範圍選取。停用列自動略過，舊順序版次錨點失效時僅切單筆。</summary>
    pub fn toggle_row(&mut self, key: K, extend_range: bool) -> bool {
        self.try_toggle(key, extend_range, SelectionMode::Multiple)
            .is_ok()
    }

    /// <summary>回報容量拒絕與失效錨點。停用列不能改寫已發布選取。</summary>
    pub fn try_toggle(
        &mut self,
        key: K,
        extend: bool,
        mode: SelectionMode,
    ) -> Result<SelectionChange, BricksError> {
        let next = self.plan_row(key, extend, mode, None)?;
        self.commit_selection(next)
    }

    /// <summary>控制式接入只交付提議。每次成功提議使上一份回覆失去發布權。</summary>
    pub fn propose_selection(
        &mut self,
        key: K,
        extend: bool,
        mode: SelectionMode,
    ) -> Result<SelectionProposal<K, N>, BricksError> {
        let candidate = self.plan_row(key, extend, mode, None)?;
        self.bind_owner()?;
        self.proposal_serial = next_revision(self.proposal_serial)?;
        Ok(SelectionProposal {
            basis: self.basis(),
            serial: self.proposal_serial,
            order: self.navigation_publication,
            current: self.current_row,
            focus: self.focus,
            anchor: self.anchor,
            candidate,
        })
    }

    /// <summary>消耗提議。跨窗、已關閉或正式基準已變更時拒絕回寫。</summary>
    pub fn resolve_selection(
        &mut self,
        proposal: SelectionProposal<K, N>,
        accept: bool,
    ) -> Result<SelectionChange, BricksError> {
        self.ensure_open()?;
        if proposal.basis != self.basis()
            || proposal.serial != self.proposal_serial
            || proposal.order != self.navigation_publication
            || proposal.current != self.current_row
            || proposal.focus != self.focus
            || proposal.anchor != self.anchor
        {
            return Err(BricksError::stale("list.stale_proposal"));
        }
        if !accept {
            return Ok(SelectionChange::Unchanged);
        }
        self.commit_selection(proposal.candidate)
    }

    /// <summary>清除已分離（不存在於現行集合或世代已過期）的殘留選取項，釋放選取槽位。</summary>
    pub fn prune_detached_selections(&mut self) -> usize {
        if self.closed {
            return 0;
        }
        let mut write = 0;
        let Ok(rev) = next_revision(self.selection_revision) else {
            return 0;
        };
        for read in 0..self.selected_len {
            if let Some(sel) = self.selected[read].filter(|s| {
                self.find_row(s.key)
                    .is_some_and(|r| r.incarnation == s.incarnation)
            }) {
                self.selected[write] = Some(sel);
                write += 1;
            }
        }
        let count = self.selected_len - write;
        if count > 0 {
            self.selected[write..self.selected_len].fill(None);
            self.selected_len = write;
            self.selection_revision = rev;
        }
        count
    }

    /// <summary>應用明確核對單一重加鍵。原世代仍存在、停用或未曾選取則拒絕。</summary>
    pub fn reconcile_selection(&mut self, key: K) -> Result<(), BricksError> {
        self.ensure_open()?;
        let row = self
            .find_row(key)
            .filter(|r| r.eligible)
            .ok_or_else(|| BricksError::invalid("list.row_not_selectable"))?;
        let sel = self.selected[..self.selected_len]
            .iter_mut()
            .flatten()
            .find(|s| s.key == key && s.incarnation != row.incarnation)
            .ok_or_else(|| BricksError::invalid("list.not_detached"))?;
        self.selection_revision = next_revision(self.selection_revision)?;
        sel.incarnation = row.incarnation;
        Ok(())
    }

    /// <summary>明確範圍全選或取消。目前頁僅作用於傳入頁切片，全部作用於全集合可操作列。</summary>
    pub fn select_scope(&mut self, scope: SelectionScope, page_keys: &[K], checked: bool) {
        let _ = self.apply_scope(
            scope,
            page_keys,
            if checked {
                ScopeCommand::Select
            } else {
                ScopeCommand::Clear
            },
        );
    }

    /// <summary>同一份範圍列供全選、反轉和表頭重算。只有集合與已驗證順序提供鍵，重複頁鍵不會重複操作。</summary>
    fn in_scope<'a>(
        &'a self,
        scope: SelectionScope,
        page: &'a [K],
    ) -> impl Iterator<Item = RowEntry<K>> + Clone + 'a {
        self.rows[..self.row_len]
            .iter()
            .flatten()
            .copied()
            .filter(move |r| match scope {
                SelectionScope::All => true,
                SelectionScope::Filtered => self.order_index(r.key).is_some(),
                SelectionScope::CurrentPage => page.contains(&r.key),
            })
    }

    /// <summary>整批先驗證再提交。沒有合格目標或超過容量時不動原有選取。</summary>
    pub fn apply_scope(
        &mut self,
        scope: SelectionScope,
        page: &[K],
        command: ScopeCommand,
    ) -> Result<SelectionChange, BricksError> {
        if scope == SelectionScope::CurrentPage {
            Self::check_keys(page, |key| self.find_row(key).is_some())?;
        }
        let next = self.plan(command, self.in_scope(scope, page))?;
        self.commit_selection(next)
    }

    /// <summary>只有顯式全部清除才同時移除停用與分離項。</summary>
    pub fn clear_selection(&mut self) {
        self.anchor = None;
        if self.selected_len > 0 {
            self.selected[..self.selected_len].fill(None);
            self.selected_len = 0;
            self.selection_revision = self.selection_revision.saturating_add(1);
        }
    }

    /// <summary>由目前頁鍵與操作資格確定性重算表頭核取狀態（INV-32）。</summary>
    pub fn header_check_state(&self, page_keys: &[K]) -> HeaderCheckState {
        self.scope_header(SelectionScope::CurrentPage, page_keys)
            .state
    }

    /// <summary>可操作集合為空時改用停用列推導核取狀態，按鈕仍停用。</summary>
    pub fn scope_header(&self, scope: SelectionScope, page: &[K]) -> ScopeHeader {
        let mut counts = [(0, 0); 2];
        for row in self.in_scope(scope, page) {
            let entry = &mut counts[usize::from(self.selectable(row))];
            entry.0 += 1;
            entry.1 += usize::from(self.is_selected(row.key));
        }
        let (eligible, selected_eligible) = counts[1];
        let (total, selected) = counts[usize::from(eligible != 0)];
        let state = if selected == 0 {
            HeaderCheckState::Unchecked
        } else if selected == total {
            HeaderCheckState::Checked
        } else {
            HeaderCheckState::Indeterminate
        };
        ScopeHeader {
            state,
            eligible,
            selected_eligible,
            command_enabled: !self.closed && eligible != 0,
        }
    }

    /// <summary>工具列以正式內容和同世代列決定可用性，清除與取消不受資格限制。</summary>
    pub fn has_actionable_selection(&self) -> bool {
        !self.closed
            && self.query.require_current().is_ok()
            && self.selected[..self.selected_len]
                .iter()
                .flatten()
                .any(|s| {
                    self.find_row(s.key)
                        .is_some_and(|row| row.eligible && row.incarnation == s.incarnation)
                })
    }

    /// <summary>依動作範圍凍結可操作目標和必要的版次。無目標、刷新中或內容過期均不簽發業務票。</summary>
    pub fn prepare_selection_action(
        &mut self,
        action: ActionId,
        scope: SelectionScope,
        page: &[K],
    ) -> Result<SelectionAction<K, N>, BricksError> {
        self.bind_owner()?;
        self.query.require_current()?;
        if scope == SelectionScope::CurrentPage {
            Self::check_keys(page, |k| self.order_index(k).is_some())?;
        }
        let mut report = self.prepare_action_ticket(page);
        let mut count = 0;
        let mut outside = 0;
        for i in 0..report.ready_count {
            if let Some(sel) = report.targets[i] {
                let on_page = page.contains(&sel.key);
                let included = match scope {
                    SelectionScope::CurrentPage => on_page,
                    SelectionScope::Filtered => self.order_index(sel.key).is_some(),
                    SelectionScope::All => true,
                };
                if included {
                    report.targets[count] = Some(sel);
                    count += 1;
                    outside += usize::from(!on_page);
                }
            }
        }
        if count == 0 {
            return Err(BricksError::invalid("list.empty_action"));
        }
        report.targets[count..report.ready_count].fill(None);
        report.ready_count = count;
        report.off_page_count = outside;
        let mut frozen = [None; N];
        if scope == SelectionScope::CurrentPage {
            for (slot, &key) in frozen.iter_mut().zip(page) {
                *slot = Some(key);
            }
        }
        Ok(SelectionAction {
            action,
            basis: self.basis(),
            scope,
            order: self.navigation_publication,
            filter: self.filter_revision,
            condition: self.condition_revision,
            page: frozen,
            report,
        })
    }

    /// <summary>確認時消耗唯一交付權。純排序保留全集合票，頁面動作另核對頁鍵及順序版次。</summary>
    pub fn deliver_selection_action(
        &self,
        ticket: SelectionAction<K, N>,
        action: ActionId,
        page: &[K],
    ) -> Result<SelectionActionTicket<K, N>, BricksError> {
        self.ensure_open()?;
        self.query.require_current()?;
        let valid = match ticket.scope {
            SelectionScope::All => true,
            SelectionScope::CurrentPage => {
                ticket.order == self.navigation_publication
                    && ticket.page.iter().flatten().eq(page.iter())
            }
            SelectionScope::Filtered => {
                ticket.filter == self.filter_revision && ticket.condition == self.condition_revision
            }
        };
        if !valid || ticket.basis != self.basis() || ticket.action != action {
            return Err(BricksError::stale("list.stale_action"));
        }
        Ok(ticket.report)
    }
}

impl<K: Copy + Ord + Hash, const N: usize> core::fmt::Debug for SelectionAction<K, N> {
    /// <summary>動作報告只輸出排除統計及範圍，不展開原始頁鍵。</summary>
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SelectionAction")
            .field("scope", &self.scope)
            .field("ready", &self.report.ready_count)
            .field("disabled", &self.report.excluded_disabled_count)
            .field("detached", &self.report.excluded_detached_count)
            .finish_non_exhaustive()
    }
}
impl<K: Copy + Ord + Hash, const N: usize> core::fmt::Debug for SelectionProposal<K, N> {
    /// <summary>回覆關聯只需序號，省略焦點、錨點及待選鍵。</summary>
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SelectionProposal")
            .field("serial", &self.serial)
            .field("count", &self.candidate.len)
            .finish_non_exhaustive()
    }
}
