//! 0GC 焦點管理、鍵盤漫遊、模態焦點陷阱與關閉焦點還原引擎（WAI-ARIA APG / INV-42）。
//!
//! 統一服務所有原生與跨框架宿主（egui、GTK4、iced、GPUI、Tauri、Slint、Dioxus、Makepad、Xilem）：
//! - 區分 `FocusModality`（`Keyboard` / `Pointer` / `Programmatic`），精準決定 `focus_visible` 焦點環。
//! - 支援 `FocusTrap` 堆疊（對應 `OverlayArbiter` 模態彈層）：開啟時自動將焦點導入陷阱內並屏蔽背景惰性節點，關閉時確定性還原至 `restore_target`（若原觸發掛載已卸載，安全回退至第一個可用掛載）。

use bricks_tokens::{BricksError, MountId, OverlayId, ScopeId};

/// <summary>最近一次焦點取得方式，決定是否顯示無障礙焦點環（`:focus-visible` 語義）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FocusModality {
    Keyboard,
    Pointer,
    Programmatic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusNode {
    pub mount: MountId,
    pub scope: Option<ScopeId>,
    pub overlay: Option<OverlayId>,
    pub tab_index: i16,
    pub disabled: bool,
    alive: bool,
    // 原生節點可能為退場繪製而存在。已離開的焦點範圍不能再參與循序導覽。
    retired: bool,
}

impl FocusNode {
    const EMPTY: Self = Self {
        mount: MountId::INVALID,
        scope: None,
        overlay: None,
        tab_index: 0,
        disabled: false,
        alive: false,
        retired: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FocusTrapFrame {
    overlay: OverlayId,
    restore_target: Option<MountId>,
}

impl FocusTrapFrame {
    const EMPTY: Self = Self {
        overlay: OverlayId::INVALID,
        restore_target: None,
    };
}

/// <summary>固定容量零堆積焦點管理與模態焦點陷阱控制器（0GC）。</summary>
#[derive(Clone, Debug)]
pub struct FocusManager<const MAX_NODES: usize, const MAX_TRAPS: usize> {
    nodes: [FocusNode; MAX_NODES],
    node_len: usize,
    traps: [FocusTrapFrame; MAX_TRAPS],
    trap_len: usize,
    focused: Option<MountId>,
    modality: FocusModality,
}

impl<const MAX_NODES: usize, const MAX_TRAPS: usize> Default
    for FocusManager<MAX_NODES, MAX_TRAPS>
{
    fn default() -> Self {
        Self::new()
    }
}

impl<const MAX_NODES: usize, const MAX_TRAPS: usize> FocusManager<MAX_NODES, MAX_TRAPS> {
    pub const fn new() -> Self {
        Self {
            nodes: [FocusNode::EMPTY; MAX_NODES],
            node_len: 0,
            traps: [FocusTrapFrame::EMPTY; MAX_TRAPS],
            trap_len: 0,
            focused: None,
            modality: FocusModality::Pointer,
        }
    }

    pub const fn focused(&self) -> Option<MountId> {
        self.focused
    }

    pub const fn modality(&self) -> FocusModality {
        self.modality
    }

    pub const fn active_trap(&self) -> Option<OverlayId> {
        if self.trap_len == 0 {
            None
        } else {
            Some(self.traps[self.trap_len - 1].overlay)
        }
    }

    /// 判斷指定掛載目前是否應繪製無障礙焦點環（僅限鍵盤導覽聚焦時為真）。
    pub fn is_focus_visible(&self, mount: MountId) -> bool {
        self.focused == Some(mount) && self.modality == FocusModality::Keyboard
    }

    /// 註冊可聚焦掛載節點（重複掛載拒絕，容量滿回傳 `QuotaExhausted`）。
    pub fn register(
        &mut self,
        mount: MountId,
        scope: Option<ScopeId>,
        overlay: Option<OverlayId>,
        tab_index: i16,
        disabled: bool,
    ) -> Result<(), BricksError> {
        if !mount.is_valid() {
            return Err(BricksError::invalid("focus.invalid_mount"));
        }
        if self.find_index(mount).is_some() {
            return Err(BricksError::invalid("focus.duplicate_mount"));
        }
        if self.node_len >= MAX_NODES {
            return Err(BricksError::quota("focus.capacity_exceeded"));
        }
        self.nodes[self.node_len] = FocusNode {
            mount,
            scope,
            overlay,
            tab_index,
            disabled,
            alive: true,
            retired: false,
        };
        self.node_len += 1;
        Ok(())
    }

    /// 卸載節點：若正持有焦點，自動安全釋放或轉移至下一個可聚焦節點。
    pub fn unregister(&mut self, mount: MountId) -> bool {
        let Some(idx) = self.find_index(mount) else {
            return false;
        };
        for i in idx..self.node_len.saturating_sub(1) {
            self.nodes[i] = self.nodes[i + 1];
        }
        self.node_len = self.node_len.saturating_sub(1);
        self.nodes[self.node_len] = FocusNode::EMPTY;
        if self.focused == Some(mount) {
            self.focused = self.first_eligible();
        }
        true
    }

    pub fn set_disabled(&mut self, mount: MountId, disabled: bool) -> bool {
        let Some(idx) = self.find_index(mount) else {
            return false;
        };
        self.nodes[idx].disabled = disabled;
        if disabled && self.focused == Some(mount) {
            self.focused = self.first_eligible();
        }
        true
    }

    /// 判斷指定節點在目前模態陷阱與停用規則下是否處於惰性不可聚焦狀態。
    pub fn is_inert(&self, mount: MountId) -> bool {
        let Some(idx) = self.find_index(mount) else {
            return true;
        };
        !self.is_node_eligible(idx)
    }

    /// 主動設定焦點（若目標惰性或停用則拒收並回傳 `false`）。
    pub fn focus(&mut self, mount: MountId, modality: FocusModality) -> bool {
        let Some(idx) = self.find_index(mount) else {
            return false;
        };
        if !self.is_node_eligible(idx) {
            return false;
        }
        self.focused = Some(mount);
        self.modality = modality;
        true
    }

    pub fn clear_focus(&mut self) {
        self.focused = None;
    }

    /// 進入模態焦點陷阱（例如 Dialog / Drawer / CommandPalette 開啟），自動聚焦陷阱內首項。
    pub fn push_trap(
        &mut self,
        overlay: OverlayId,
        restore_override: Option<MountId>,
    ) -> Result<Option<MountId>, BricksError> {
        if !overlay.is_valid() {
            return Err(BricksError::invalid("focus.invalid_overlay"));
        }
        if self.traps[..self.trap_len]
            .iter()
            .any(|frame| frame.overlay == overlay)
        {
            return Err(BricksError::invalid("focus.duplicate_overlay"));
        }
        if self.trap_len >= MAX_TRAPS {
            return Err(BricksError::quota("focus.trap_stack_full"));
        }
        self.set_retired(overlay, false);
        let restore_target = restore_override.or(self.focused);
        self.traps[self.trap_len] = FocusTrapFrame {
            overlay,
            restore_target,
        };
        self.trap_len += 1;
        // 自動將焦點移入新陷阱內第一個可聚焦掛載
        self.focused = self.first_eligible();
        Ok(self.focused)
    }

    /// 離開指定彈層的焦點陷阱（精確移除並確定性還原焦點至觸發元素或退回首個可用掛載）。
    pub fn pop_trap(&mut self, overlay: OverlayId) -> Option<MountId> {
        let pos = self.traps[..self.trap_len]
            .iter()
            .position(|t| t.overlay == overlay)?;
        let was_top = pos + 1 == self.trap_len;
        let restore = self.traps[pos].restore_target;
        // 中間一層被移除時，把原本指向該層的回復目標接到它的上一層。
        for index in pos + 1..self.trap_len {
            if let Some(target) = self.traps[index].restore_target
                && self
                    .find_index(target)
                    .is_some_and(|i| self.nodes[i].overlay == Some(overlay))
            {
                self.traps[index].restore_target = restore;
            }
        }
        self.set_retired(overlay, true);
        for i in pos..self.trap_len.saturating_sub(1) {
            self.traps[i] = self.traps[i + 1];
        }
        self.trap_len = self.trap_len.saturating_sub(1);
        self.traps[self.trap_len] = FocusTrapFrame::EMPTY;
        if !was_top {
            return self.focused;
        }

        if let Some(target) = restore
            && let Some(idx) = self.find_index(target)
            && self.is_node_eligible(idx)
        {
            self.focused = Some(target);
            return self.focused;
        }
        self.focused = self.first_eligible();
        self.focused
    }

    /// Tab / Shift+Tab 循環導覽（嚴格約束在目前最頂層焦點陷阱內，自動略過 `tab_index < 0` 與停用項）。
    pub fn step_tab(&mut self, forward: bool) -> Option<MountId> {
        self.modality = FocusModality::Keyboard;
        let mut eligible = [0usize; MAX_NODES];
        let mut count = 0usize;
        for i in 0..self.node_len {
            if self.is_node_eligible(i) && self.nodes[i].tab_index >= 0 {
                eligible[count] = i;
                count += 1;
            }
        }
        if count == 0 {
            self.focused = None;
            return None;
        }
        // 依正數 tab_index 優先（1,2,...），接著 tab_index == 0 依掛載順序穩定排序
        for i in 1..count {
            let key = eligible[i];
            let mut j = i;
            while j > 0 && self.tab_rank(eligible[j - 1]) > self.tab_rank(key) {
                eligible[j] = eligible[j - 1];
                j -= 1;
            }
            eligible[j] = key;
        }
        let cur_pos = self.focused.and_then(|m| {
            eligible[..count]
                .iter()
                .position(|&idx| self.nodes[idx].mount == m)
        });
        let next_pos = match cur_pos {
            None => {
                if forward {
                    0
                } else {
                    count - 1
                }
            }
            Some(p) => {
                if forward {
                    (p + 1) % count
                } else if p == 0 {
                    count - 1
                } else {
                    p - 1
                }
            }
        };
        let next_mount = self.nodes[eligible[next_pos]].mount;
        self.focused = Some(next_mount);
        Some(next_mount)
    }

    fn tab_rank(&self, idx: usize) -> (u8, i16, usize) {
        let ti = self.nodes[idx].tab_index;
        if ti > 0 { (0, ti, idx) } else { (1, 0, idx) }
    }

    fn find_index(&self, mount: MountId) -> Option<usize> {
        self.nodes[..self.node_len]
            .iter()
            .position(|n| n.alive && n.mount == mount)
    }

    /// <summary>只有重新進入這個範圍才恢復既有節點，不覆寫各控制項原有的停用狀態。</summary>
    fn set_retired(&mut self, overlay: OverlayId, retired: bool) {
        for node in &mut self.nodes[..self.node_len] {
            if node.overlay == Some(overlay) {
                node.retired = retired;
            }
        }
    }

    /// <summary>退場的節點即使仍有原生物件，也不能接收鍵盤或程式焦點。</summary>
    fn is_node_eligible(&self, idx: usize) -> bool {
        let n = self.nodes[idx];
        if !n.alive || n.disabled || n.retired {
            return false;
        }
        if let Some(trap_ov) = self.active_trap() {
            n.overlay == Some(trap_ov)
        } else {
            true
        }
    }

    fn first_eligible(&self) -> Option<MountId> {
        (0..self.node_len)
            .find(|&i| self.is_node_eligible(i))
            .map(|i| self.nodes[i].mount)
    }
}
