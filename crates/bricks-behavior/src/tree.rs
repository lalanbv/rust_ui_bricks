//! 零堆積配置樹狀檢視與級聯選取狀態機（AntD Tree/Cascader、Element Plus TreeV2、
//! Naive UI Tree、Arco Tree、TDesign Tree、MUI TreeView）。
//!
//! - 固定容量平坦陣列（零遞迴、零堆積配置、熱路徑 0GC）。
//! - 支援三態（`Unchecked` / `Indeterminate` / `Checked`）連動核取與 `check_strictly` 獨立模式。
//! - 連動核取自動跳過停用節點（Element Plus / AntD 契約）與未載入延遲分支（INV-34）。
//! - 延遲載入以 `RequestId` 核對，過期或已失效節點的結果零效果。

use bricks_tokens::{BricksError, RequestId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeCheckState {
    Unchecked,
    Indeterminate,
    Checked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeLoadState {
    Loaded,
    Unloaded,
    Loading(RequestId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeNavKey {
    Up,
    Down,
    Right,
    Left,
    Home,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeNode {
    pub id: u64,
    pub parent: Option<usize>,
    pub depth: u8,
    pub expanded: bool,
    pub checked: TreeCheckState,
    pub disabled: bool,
    pub has_children: bool,
    pub load_state: TreeLoadState,
}

impl TreeNode {
    const EMPTY: Self = Self {
        id: 0,
        parent: None,
        depth: 0,
        expanded: false,
        checked: TreeCheckState::Unchecked,
        disabled: false,
        has_children: false,
        load_state: TreeLoadState::Loaded,
    };
}

/// <summary>固定容量前序平坦樹狀態機（`MAX_NODES` 預先配置於棧或結構內，0GC）。</summary>
#[derive(Clone, Debug)]
pub struct TreeEngine<const MAX_NODES: usize> {
    nodes: [TreeNode; MAX_NODES],
    len: usize,
    active_index: Option<usize>,
    check_strictly: bool,
    rtl: bool,
}

impl<const MAX_NODES: usize> Default for TreeEngine<MAX_NODES> {
    fn default() -> Self {
        Self::new(false)
    }
}

impl<const MAX_NODES: usize> TreeEngine<MAX_NODES> {
    pub const fn new(check_strictly: bool) -> Self {
        Self {
            nodes: [TreeNode::EMPTY; MAX_NODES],
            len: 0,
            active_index: None,
            check_strictly,
            rtl: false,
        }
    }

    pub fn set_rtl(&mut self, rtl: bool) {
        self.rtl = rtl;
    }

    pub const fn is_rtl(&self) -> bool {
        self.rtl
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn active_index(&self) -> Option<usize> {
        self.active_index
    }

    pub fn node(&self, index: usize) -> Option<&TreeNode> {
        if index < self.len {
            Some(&self.nodes[index])
        } else {
            None
        }
    }

    /// <summary>滑鼠與輔助操作用穩定資料鍵移動焦點，防止延遲插入後沿用舊索引。</summary>
    pub fn focus_node(&mut self, id: u64) -> Option<usize> {
        let index = self.nodes[..self.len]
            .iter()
            .position(|n| n.id == id && !n.disabled)?;
        if !self.is_visible(index) {
            return None;
        }
        self.active_index = Some(index);
        Some(index)
    }

    /// 依前序新增節點（父節點必須已先於子節點加入以保證天然無環）。
    pub fn push_node(
        &mut self,
        id: u64,
        parent: Option<usize>,
        disabled: bool,
        lazy_unloaded: bool,
    ) -> Result<usize, BricksError> {
        if id == 0 {
            return Err(BricksError::invalid("tree.invalid_node_id"));
        }
        if self.len >= MAX_NODES {
            return Err(BricksError::quota("tree.capacity_exceeded"));
        }
        if self.nodes[..self.len].iter().any(|n| n.id == id) {
            return Err(BricksError::invalid("tree.duplicate_id"));
        }
        let depth = if let Some(p) = parent {
            if p >= self.len {
                return Err(BricksError::invalid("tree.missing_parent"));
            }
            self.nodes[p].has_children = true;
            self.nodes[p]
                .depth
                .checked_add(1)
                .ok_or_else(|| BricksError::invalid("tree.depth_overflow"))?
        } else {
            0
        };
        let idx = self.len;
        self.nodes[idx] = TreeNode {
            id,
            parent,
            depth,
            expanded: false,
            checked: TreeCheckState::Unchecked,
            disabled,
            has_children: lazy_unloaded,
            load_state: if lazy_unloaded {
                TreeLoadState::Unloaded
            } else {
                TreeLoadState::Loaded
            },
        };
        self.len += 1;
        if self.active_index.is_none() && !disabled {
            self.active_index = Some(idx);
        }
        Ok(idx)
    }

    /// 判斷節點是否可見（所有祖先皆已展開）。
    pub fn is_visible(&self, index: usize) -> bool {
        if index >= self.len {
            return false;
        }
        let mut cursor = self.nodes[index].parent;
        while let Some(p) = cursor {
            if !self.nodes[p].expanded {
                return false;
            }
            cursor = self.nodes[p].parent;
        }
        true
    }

    /// 展開或收合節點；若為尚未載入的延遲分支，則回傳 `Ok(true)` 表示需要發起非同步載入。
    pub fn set_expanded(
        &mut self,
        index: usize,
        expanded: bool,
        load_request: Option<RequestId>,
    ) -> Result<bool, BricksError> {
        if index >= self.len {
            return Err(BricksError::stale("tree.unknown_node"));
        }
        if !expanded {
            self.nodes[index].expanded = false;
            // 若目前活動焦點落在被收合的子樹內，安全將焦點移回此父節點
            if self
                .active_index
                .is_some_and(|active| !self.is_visible(active))
            {
                self.active_index = Some(index);
            }
            return Ok(false);
        }
        if self.nodes[index].load_state == TreeLoadState::Unloaded {
            let req = load_request.ok_or_else(|| BricksError::invalid("tree.missing_load_req"))?;
            self.nodes[index].load_state = TreeLoadState::Loading(req);
            return Ok(true);
        }
        if matches!(self.nodes[index].load_state, TreeLoadState::Loading(_)) {
            return Ok(false);
        }
        self.nodes[index].expanded = true;
        Ok(false)
    }

    /// 結案延遲分支載入：嚴格核對 `RequestId`、預先原子驗證所有子節點並按前序位置原位插入，
    /// 保持前序遍歷不變量與鍵盤導覽一致性（INV-34：不自動補選新子節點）。
    pub fn complete_lazy_load(
        &mut self,
        parent_index: usize,
        request: RequestId,
        child_ids: &[u64],
    ) -> Result<bool, BricksError> {
        if parent_index >= self.len {
            return Ok(false);
        }
        if self.nodes[parent_index].load_state != TreeLoadState::Loading(request) {
            return Ok(false);
        }
        let k = child_ids.len();
        if self.len.saturating_add(k) > MAX_NODES {
            return Err(BricksError::quota("tree.capacity_exceeded"));
        }
        let child_depth = self.nodes[parent_index]
            .depth
            .checked_add(1)
            .ok_or_else(|| BricksError::invalid("tree.depth_overflow"))?;

        // 變更任何狀態前先原子驗證全部子 ID（無 0、不與現有重複、子批內部不重複）
        for (i, &cid) in child_ids.iter().enumerate() {
            if cid == 0 {
                return Err(BricksError::invalid("tree.invalid_node_id"));
            }
            if self.nodes[..self.len].iter().any(|n| n.id == cid) {
                return Err(BricksError::invalid("tree.duplicate_id"));
            }
            if child_ids[..i].contains(&cid) {
                return Err(BricksError::invalid("tree.duplicate_id"));
            }
        }

        // 找出 parent_index 既有子樹結束位置，確保插入後整張表仍維持嚴格前序佈局
        let parent_depth = self.nodes[parent_index].depth;
        let mut insert_pos = parent_index + 1;
        while insert_pos < self.len && self.nodes[insert_pos].depth > parent_depth {
            insert_pos += 1;
        }

        if k > 0 {
            // 向右搬移尾段節點並重映射所有受影響之 parent 與 active_index
            for i in (insert_pos..self.len).rev() {
                self.nodes[i + k] = self.nodes[i];
            }
            self.len += k;
            for i in (insert_pos + k)..self.len {
                if let Some(p) = self.nodes[i].parent.filter(|&p| p >= insert_pos) {
                    self.nodes[i].parent = Some(p + k);
                }
            }
            if let Some(active) = self.active_index.filter(|&active| active >= insert_pos) {
                self.active_index = Some(active + k);
            }
            for (offset, &cid) in child_ids.iter().enumerate() {
                self.nodes[insert_pos + offset] = TreeNode {
                    id: cid,
                    parent: Some(parent_index),
                    depth: child_depth,
                    expanded: false,
                    checked: TreeCheckState::Unchecked,
                    disabled: false,
                    has_children: false,
                    load_state: TreeLoadState::Loaded,
                };
            }
        }

        self.nodes[parent_index].load_state = TreeLoadState::Loaded;
        self.nodes[parent_index].expanded = true;
        self.nodes[parent_index].has_children = k > 0
            || self.nodes[..self.len]
                .iter()
                .any(|n| n.parent == Some(parent_index));

        if !self.check_strictly {
            self.recompute_from(parent_index);
        }
        Ok(true)
    }

    /// 延遲載入失敗或取消時安全退回 `Unloaded`，避免節點永久鎖在 `Loading`。
    pub fn fail_lazy_load(&mut self, parent_index: usize, request: RequestId) -> bool {
        if parent_index >= self.len {
            return false;
        }
        if self.nodes[parent_index].load_state != TreeLoadState::Loading(request) {
            return false;
        }
        self.nodes[parent_index].load_state = TreeLoadState::Unloaded;
        self.nodes[parent_index].expanded = false;
        true
    }

    /// 核取／取消核取節點：支援連動子孫（跳過停用與未載入分支）並向上重算三態。
    pub fn toggle_check(&mut self, index: usize) -> Result<TreeCheckState, BricksError> {
        if index >= self.len {
            return Err(BricksError::stale("tree.unknown_node"));
        }
        if self.nodes[index].disabled {
            return Ok(self.nodes[index].checked);
        }
        let next = match self.nodes[index].checked {
            TreeCheckState::Checked => TreeCheckState::Unchecked,
            TreeCheckState::Unchecked | TreeCheckState::Indeterminate => TreeCheckState::Checked,
        };
        self.nodes[index].checked = next;

        if !self.check_strictly {
            // 向下連動所有已載入且未停用的子孫節點
            for i in 0..self.len {
                if i != index
                    && !self.nodes[i].disabled
                    && self.is_descendant_of(i, index)
                    && self.nodes[i].load_state == TreeLoadState::Loaded
                {
                    self.nodes[i].checked = next;
                }
            }
            self.recompute_ancestors(index);
        }
        Ok(self.nodes[index].checked)
    }

    /// WAI-ARIA TreeView 鍵盤導覽（支援 RTL 左右鏡射）。
    pub fn handle_key(&mut self, key: TreeNavKey) -> Option<usize> {
        let effective = if self.rtl {
            match key {
                TreeNavKey::Left => TreeNavKey::Right,
                TreeNavKey::Right => TreeNavKey::Left,
                other => other,
            }
        } else {
            key
        };

        let cur = self.active_index?;
        match effective {
            TreeNavKey::Home => {
                for i in 0..self.len {
                    if self.is_visible(i) && !self.nodes[i].disabled {
                        self.active_index = Some(i);
                        return self.active_index;
                    }
                }
            }
            TreeNavKey::End => {
                for i in (0..self.len).rev() {
                    if self.is_visible(i) && !self.nodes[i].disabled {
                        self.active_index = Some(i);
                        return self.active_index;
                    }
                }
            }
            TreeNavKey::Down => {
                for i in (cur + 1)..self.len {
                    if self.is_visible(i) && !self.nodes[i].disabled {
                        self.active_index = Some(i);
                        return self.active_index;
                    }
                }
            }
            TreeNavKey::Up => {
                for i in (0..cur).rev() {
                    if self.is_visible(i) && !self.nodes[i].disabled {
                        self.active_index = Some(i);
                        return self.active_index;
                    }
                }
            }
            TreeNavKey::Right => {
                if self.nodes[cur].has_children
                    && !self.nodes[cur].expanded
                    && self.nodes[cur].load_state == TreeLoadState::Loaded
                {
                    self.nodes[cur].expanded = true;
                } else if self.nodes[cur].expanded {
                    for i in (cur + 1)..self.len {
                        if self.nodes[i].parent == Some(cur) && !self.nodes[i].disabled {
                            self.active_index = Some(i);
                            break;
                        }
                    }
                }
            }
            TreeNavKey::Left => {
                if self.nodes[cur].expanded {
                    self.nodes[cur].expanded = false;
                } else if let Some(p) = self.nodes[cur].parent {
                    self.active_index = Some(p);
                }
            }
        }
        self.active_index
    }

    fn is_descendant_of(&self, node: usize, ancestor: usize) -> bool {
        let mut cursor = self.nodes[node].parent;
        while let Some(p) = cursor {
            if p == ancestor {
                return true;
            }
            cursor = self.nodes[p].parent;
        }
        false
    }

    fn recompute_ancestors(&mut self, start: usize) {
        if let Some(p) = self.nodes[start].parent {
            self.recompute_from(p);
        }
    }

    fn recompute_from(&mut self, start: usize) {
        let mut cursor = Some(start);
        while let Some(p) = cursor {
            let mut total = 0usize;
            let mut checked = 0usize;
            let mut indet = 0usize;
            for node in &self.nodes[..self.len] {
                if node.parent == Some(p) && !node.disabled {
                    total += 1;
                    match node.checked {
                        TreeCheckState::Checked => checked += 1,
                        TreeCheckState::Indeterminate => indet += 1,
                        TreeCheckState::Unchecked => {}
                    }
                }
            }
            if total > 0 {
                self.nodes[p].checked = if checked == total && indet == 0 {
                    TreeCheckState::Checked
                } else if checked == 0 && indet == 0 {
                    TreeCheckState::Unchecked
                } else {
                    TreeCheckState::Indeterminate
                };
            }
            cursor = self.nodes[p].parent;
        }
    }
}
