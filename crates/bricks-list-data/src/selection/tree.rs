//! 每個已載入的鍵只有一份父關係。拓撲存於應用持有的索引，平面列表不配置子樹陣列。
use super::*;
use core::fmt;

/// <summary>獨立命令只改自己，串聯命令只遍歷已知分支和受影響的祖先。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeSelection {
    Independent,
    Cascade,
}

/// <summary>每個已載入節點登錄一次。未載入的子節點只有未完整標誌，不能占用選取槽位。</summary>
#[derive(Clone, Copy)]
pub struct TreeLink<K> {
    pub key: K,
    pub parent: Option<K>,
    pub incomplete: bool,
}

impl<K> fmt::Debug for TreeLink<K> {
    /// <summary>日誌不輸出業務鍵。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TreeLink")
            .field("root", &self.parent.is_none())
            .field("incomplete", &self.incomplete)
            .finish()
    }
}

/// <summary>直接核取、依子列推導的半選和資料未完整分開呈現。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeCheck {
    pub checked: bool,
    pub state: HeaderCheckState,
    pub incomplete: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Node {
    parent: Option<usize>,
    first: Option<usize>,
    next: Option<usize>,
    start: usize,
    end: usize,
    incomplete: bool,
}

/// <summary>綁定列表掛載、集合與結構版次。子樹以連續的前序區間表示，不使用遞迴或持有業務物件。</summary>
#[derive(Debug)]
pub struct TreeIndex<const N: usize> {
    owner: u64,
    revision: u64,
    data: u64,
    nodes: [Node; N],
    preorder: [usize; N],
}

impl<const N: usize> TreeIndex<N> {
    /// <summary>建立前序區間時以父鏈回退，逐層檢查深度。沒有從任何根走到的節點必定落在循環分支。</summary>
    fn traverse(
        &mut self,
        mut next: Option<usize>,
        len: usize,
        depth_limit: usize,
    ) -> Result<(), BricksError> {
        let mut depth = 1usize;
        let mut written = 0;
        while let Some(i) = next {
            if depth > depth_limit {
                return Err(BricksError::quota("list.tree_depth"));
            }
            self.nodes[i].start = written;
            self.preorder[written] = i;
            written += 1;
            if let Some(child) = self.nodes[i].first {
                next = Some(child);
                depth += 1;
                continue;
            }
            let mut tail = i;
            loop {
                self.nodes[tail].end = written;
                next = self.nodes[tail].next;
                if next.is_some() {
                    break;
                }
                let Some(parent) = self.nodes[tail].parent else {
                    break;
                };
                tail = parent;
                depth -= 1;
            }
        }
        if written != len {
            return Err(BricksError::invalid("list.tree_cycle"));
        }
        // 不以最後一個子節點代替整個分支的載入狀態。
        for &idx in self.preorder[..len].iter().rev() {
            if let Some(p) = self.nodes[idx].parent {
                self.nodes[p].incomplete |= self.nodes[idx].incomplete;
            }
        }
        Ok(())
    }

    /// <summary>只從正式集合尋址，撤銷後的舊索引不可套用到同號新資料。</summary>
    fn locate<K: Copy + Ord + Hash>(
        &self,
        store: &ListStore<K, N>,
        key: K,
    ) -> Result<usize, BricksError> {
        store.ensure_open()?;
        if self.owner != store.owner
            || self.data != store.collection_revision
            || self.revision != store.tree_revision
        {
            return Err(BricksError::stale("list.tree_stale"));
        }
        store.position(key)
    }

    /// <summary>逐子節點判斷。停用列和與舊世代衝突的列不參與比例。</summary>
    fn children<K: Copy + Ord + Hash>(
        &self,
        store: &ListStore<K, N>,
        i: usize,
        mut read: impl FnMut(usize, RowEntry<K>) -> HeaderCheckState,
    ) -> Option<HeaderCheckState> {
        let mut current = self.nodes[i].first;
        let mut state = None;
        while let Some(child) = current {
            current = self.nodes[child].next;
            if let Some(row) = store.rows[child].filter(|r| store.selectable(*r)) {
                let actual = read(child, row);
                if state.is_some_and(|old| old != actual)
                    || actual == HeaderCheckState::Indeterminate
                {
                    return Some(HeaderCheckState::Indeterminate);
                }
                state = Some(actual);
            }
        }
        state
    }

    /// <summary>延遲載入不產生隱式選取。直接核取值決定業務動作，顯示比例另自下往上重算。</summary>
    pub fn check<K: Copy + Ord + Hash>(
        &self,
        store: &ListStore<K, N>,
        key: K,
        policy: TreeSelection,
    ) -> Result<TreeCheck, BricksError> {
        let i = self.locate(store, key)?;
        let node = self.nodes[i];
        let checked = store.is_selected(key);
        let mut states = [HeaderCheckState::Unchecked; N];
        for &j in self.preorder[node.start..node.end].iter().rev() {
            let row = store.rows[j].ok_or_else(|| BricksError::stale("list.tree_stale"))?;
            let own = if store.is_selected(row.key) {
                HeaderCheckState::Checked
            } else {
                HeaderCheckState::Unchecked
            };
            states[j] = if policy == TreeSelection::Cascade && store.selectable(row) {
                self.children(store, j, |k, _| states[k]).unwrap_or(own)
            } else {
                own
            };
        }
        Ok(TreeCheck {
            checked,
            state: states[i],
            incomplete: node.incomplete,
        })
    }
}

impl<K: Copy + Ord + Hash, const N: usize> ListStore<K, N> {
    /// <summary>結構索引只引用集合位置，鍵不直接作為陣列下標。</summary>
    fn position(&self, key: K) -> Result<usize, BricksError> {
        self.rows[..self.row_len]
            .iter()
            .position(|slot| slot.is_some_and(|r| r.key == key))
            .ok_or_else(|| BricksError::invalid("list.tree_missing"))
    }

    /// <summary>以輸入陣列順序作為同層順序。先完整核對拓撲與深度，失敗時原有樹仍可操作。</summary>
    pub fn bind_tree(
        &mut self,
        links: &[TreeLink<K>],
        depth_limit: usize,
    ) -> Result<TreeIndex<N>, BricksError> {
        self.ensure_open()?;
        if links.len() != self.row_len {
            return Err(BricksError::invalid("list.tree_size"));
        }
        let mut out = TreeIndex {
            owner: 0,
            revision: next_revision(self.tree_revision)?,
            data: self.collection_revision,
            nodes: [Node::default(); N],
            preorder: [0; N],
        };
        let mut seen = [false; N];
        let mut head = None;
        for link in links.iter().rev() {
            let idx = self.position(link.key)?;
            if seen[idx] {
                return Err(BricksError::invalid("list.tree_duplicate_parent"));
            }
            seen[idx] = true;
            let parent = link.parent.map(|key| self.position(key)).transpose()?;
            let next = if let Some(p) = parent {
                out.nodes[p].first.replace(idx)
            } else {
                head.replace(idx)
            };
            out.nodes[idx].parent = parent;
            out.nodes[idx].next = next;
            out.nodes[idx].incomplete = link.incomplete;
        }
        out.traverse(head, links.len(), depth_limit)?;
        self.bind_owner()?;
        out.owner = self.owner;
        self.tree_revision = out.revision;
        Ok(out)
    }

    /// <summary>依新排序的全域鍵次序分配同層優先序，再一次發布整份前序導覽。應用可先以排序規格取得鍵序。</summary>
    pub fn order_tree(&mut self, tree: &TreeIndex<N>, rank: &[K]) -> Result<u64, BricksError> {
        self.ensure_open()?;
        if rank.len() != self.row_len {
            return Err(BricksError::invalid("list.tree_size"));
        }
        if self.owner != tree.owner
            || self.collection_revision != tree.data
            || self.tree_revision != tree.revision
        {
            return Err(BricksError::stale("list.tree_stale"));
        }
        if rank.is_empty() {
            return self.publish_order(&[]);
        }
        let mut sorted = TreeIndex {
            owner: tree.owner,
            revision: tree.revision,
            data: tree.data,
            nodes: tree.nodes,
            preorder: [0; N],
        };
        for node in &mut sorted.nodes[..rank.len()] {
            node.first = None;
        }
        let mut seen = [false; N];
        let mut head = None;
        for &key in rank.iter().rev() {
            let idx = tree.locate(self, key)?;
            if seen[idx] {
                return Err(BricksError::invalid("list.order_duplicate_key"));
            }
            seen[idx] = true;
            let next = if let Some(p) = sorted.nodes[idx].parent {
                sorted.nodes[p].first.replace(idx)
            } else {
                head.replace(idx)
            };
            sorted.nodes[idx].next = next;
        }
        sorted.traverse(head, rank.len(), N)?;
        let mut keys = [rank[0]; N];
        for (i, &j) in sorted.preorder[..rank.len()].iter().enumerate() {
            keys[i] = self.rows[j]
                .ok_or_else(|| BricksError::stale("list.tree_stale"))?
                .key;
        }
        self.publish_order(&keys[..rank.len()])
    }

    /// <summary>先求已知分支及祖先的最終狀態，排除無資格列，最後才提交一次。滿載時仍能取消，失敗不留下半份變更。</summary>
    pub fn check_branch(
        &mut self,
        tree: &TreeIndex<N>,
        key: K,
        checked: bool,
        policy: TreeSelection,
    ) -> Result<SelectionChange, BricksError> {
        let idx = tree.locate(self, key)?;
        if !self.rows[idx].is_some_and(|row| self.selectable(row)) {
            return Err(BricksError::invalid("list.row_not_selectable"));
        }
        let node = tree.nodes[idx];
        let mut desired = [None; N];
        let mut changed = [0; N];
        let mut n = 0;
        let end = if policy == TreeSelection::Independent {
            node.start + 1
        } else {
            node.end
        };
        for &j in &tree.preorder[node.start..end] {
            if self.rows[j].is_some_and(|row| self.selectable(row)) {
                desired[j] = Some(checked);
                changed[n] = j;
                n += 1;
            }
        }
        let mut parent = node.parent;
        while let Some(p) = parent.filter(|_| policy == TreeSelection::Cascade) {
            if !self.rows[p].is_some_and(|r| self.selectable(r)) {
                break;
            }
            let state = tree.children(self, p, |j, row| {
                if desired[j].unwrap_or_else(|| self.is_selected(row.key)) {
                    HeaderCheckState::Checked
                } else {
                    HeaderCheckState::Unchecked
                }
            });
            desired[p] = Some(state == Some(HeaderCheckState::Checked));
            changed[n] = p;
            n += 1;
            parent = tree.nodes[p].parent;
        }
        let mut next = Candidate {
            items: [None; N],
            len: 0,
            change: SelectionChange::Unchanged,
            anchor: None,
            current: self.current_row,
        };
        for &entry in self.selected[..self.selected_len].iter().flatten() {
            if self
                .position(entry.key)
                .is_ok_and(|j| desired[j] == Some(false))
            {
                next.change = SelectionChange::Scope;
            } else {
                next.items[next.len] = Some(entry);
                next.len += 1;
            }
        }
        for &j in &changed[..n] {
            if let Some(row) =
                self.rows[j].filter(|r| desired[j] == Some(true) && !self.is_selected(r.key))
            {
                if next.len == N {
                    return Err(BricksError::quota("list.max_selected"));
                }
                next.items[next.len] = Some(SelectedKey {
                    key: row.key,
                    incarnation: row.incarnation,
                });
                next.len += 1;
                next.change = SelectionChange::Scope;
            }
        }
        self.commit_selection(next)
    }
}
