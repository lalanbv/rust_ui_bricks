//! 可搜尋單選組合框狀態機（0GC 固定狀態，對齊 `可搜尋單選組合框契約.md`）。
//!
//! 嚴格分離「已確認鍵」「未解輸入草稿」「鍵盤活動項」「待答提議」四態，
//! 支援同名不同區辨識、自動跳過暫停項、IME 組字保護與 Esc 還原。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComboboxOption<'a> {
    pub id: u64,
    pub label: &'a str,
    pub secondary: &'a str,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboboxPhase {
    Closed,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboboxDecision {
    Ignored,
    Opened,
    Closed,
    MovedActive(usize),
    Accepted { option_id: u64 },
    RestoredConfirmed { option_id: u64 },
    BlockedDisabledOrEmpty,
    UnresolvedBlur,
}

/// <summary>純狀態、零配置可搜尋單選組合框引擎。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComboboxEngine {
    confirmed_id: u64,
    unresolved: bool,
    phase: ComboboxPhase,
    active_index: Option<usize>,
    // 索引只供目前版面使用。資料重排後必須同時核對選項鍵。
    active_key: Option<u64>,
    composing: bool,
    edit_generation: u64,
}

impl ComboboxEngine {
    pub const fn new(initial_confirmed_id: u64) -> Self {
        Self {
            confirmed_id: initial_confirmed_id,
            unresolved: false,
            phase: ComboboxPhase::Closed,
            active_index: None,
            active_key: None,
            composing: false,
            edit_generation: 0,
        }
    }

    pub const fn confirmed_id(&self) -> u64 {
        self.confirmed_id
    }

    pub const fn is_unresolved(&self) -> bool {
        self.unresolved
    }

    pub const fn phase(&self) -> ComboboxPhase {
        self.phase
    }

    pub const fn active_index(&self) -> Option<usize> {
        self.active_index
    }

    /// <summary>只記錄可能使提交過期的操作。展開、導覽與收合不改版，耗盡後須重新掛載。</summary>
    pub const fn submission_generation(&self) -> Option<u64> {
        if self.edit_generation == u64::MAX {
            return None;
        }
        Some(self.edit_generation)
    }

    /// <summary>每段組字只更新一次，避免繪製期間重複回報導致版次前進。</summary>
    pub fn set_composing(&mut self, composing: bool) {
        if composing && !self.composing {
            self.edit_generation = self.edit_generation.saturating_add(1);
        }
        self.composing = composing;
        if composing {
            self.phase = ComboboxPhase::Closed;
            self.active_index = None;
            self.active_key = None;
        }
    }

    /// <summary>只展開選項，不把焦點移入或查看清單當成編輯，保留既有的未解草稿。</summary>
    pub fn open(&mut self) -> ComboboxDecision {
        if self.composing {
            return ComboboxDecision::Ignored;
        }
        self.phase = ComboboxPhase::Open;
        self.active_index = None;
        self.active_key = None;
        ComboboxDecision::Opened
    }

    /// 正式輸入變更：不覆寫已確認鍵，轉為未解草稿並展開候選。
    pub fn on_edit(&mut self) -> ComboboxDecision {
        if self.composing {
            return ComboboxDecision::Ignored;
        }
        if !self.unresolved {
            self.edit_generation = self.edit_generation.saturating_add(1);
        }
        self.unresolved = true;
        self.phase = ComboboxPhase::Open;
        self.active_index = None;
        self.active_key = None;
        ComboboxDecision::Opened
    }

    /// 方向鍵向下／向上導覽：自動跳過 `enabled == false`（如暫停服務站點），不改已確認鍵。
    pub fn move_active(
        &mut self,
        options: &[ComboboxOption<'_>],
        forward: bool,
    ) -> ComboboxDecision {
        self.move_visible(options, forward, |_| true)
    }

    /// <summary>在原始資料上跳過不符查詢及停用的候選，避免複製結果或把顯示列號當作資料鍵。</summary>
    pub fn move_visible(
        &mut self,
        options: &[ComboboxOption<'_>],
        forward: bool,
        visible: impl Fn(&ComboboxOption<'_>) -> bool,
    ) -> ComboboxDecision {
        if self.composing {
            return ComboboxDecision::Ignored;
        }
        self.phase = ComboboxPhase::Open;
        // 先按資料鍵重新定位，縮短或停用後原有活動項可能已經不存在。
        let eligible = |i: &usize| options[*i].enabled && visible(&options[*i]);
        let current = self
            .active_key
            .and_then(|id| (0..options.len()).find(|i| options[*i].id == id && eligible(i)));
        let next = if forward {
            (current.map_or(0, |i| i + 1)..options.len()).find(eligible)
        } else {
            (0..current.unwrap_or(options.len())).rev().find(eligible)
        };
        self.active_index = next.or(current);
        self.active_key = self.active_index.map(|i| options[i].id);
        if let Some(idx) = next {
            ComboboxDecision::MovedActive(idx)
        } else {
            ComboboxDecision::BlockedDisabledOrEmpty
        }
    }

    /// <summary>回傳鍵盤活動項的穩定資料鍵，方便宿主在重排後重新定位。</summary>
    pub const fn active_key(&self) -> Option<u64> {
        self.active_key
    }

    /// Enter 確認：僅於存在有效啟用活動項時更新確認鍵，不誤送表單。
    pub fn confirm_active(&mut self, options: &[ComboboxOption<'_>]) -> ComboboxDecision {
        if self.composing {
            return ComboboxDecision::Ignored;
        }
        let Some(idx) = self.active_index else {
            return ComboboxDecision::BlockedDisabledOrEmpty;
        };
        if options.get(idx).map(|option| option.id) != self.active_key {
            self.active_index = None;
            self.active_key = None;
            return ComboboxDecision::BlockedDisabledOrEmpty;
        }
        self.select_index(options, idx)
    }

    /// Escape 還原：放棄未解草稿並恢復原本確認值，永不復活舊提交。
    pub fn escape(&mut self) -> ComboboxDecision {
        if self.composing {
            return ComboboxDecision::Ignored;
        }
        if self.phase == ComboboxPhase::Closed && !self.unresolved {
            return ComboboxDecision::Ignored;
        }
        self.unresolved = false;
        self.phase = ComboboxPhase::Closed;
        self.active_index = None;
        self.active_key = None;
        ComboboxDecision::RestoredConfirmed {
            option_id: self.confirmed_id,
        }
    }

    /// 直接點選指定候選索引：僅於有效啟用項時更新確認鍵並收起面板。
    pub fn select_index(
        &mut self,
        options: &[ComboboxOption<'_>],
        index: usize,
    ) -> ComboboxDecision {
        if self.composing {
            return ComboboxDecision::Ignored;
        }
        let Some(opt) = options.get(index) else {
            return ComboboxDecision::BlockedDisabledOrEmpty;
        };
        if !opt.enabled || options.iter().filter(|other| other.id == opt.id).count() != 1 {
            return ComboboxDecision::BlockedDisabledOrEmpty;
        }
        if opt.id != self.confirmed_id {
            self.edit_generation = self.edit_generation.saturating_add(1);
        }
        self.confirmed_id = opt.id;
        self.unresolved = false;
        self.phase = ComboboxPhase::Closed;
        self.active_index = None;
        self.active_key = None;
        ComboboxDecision::Accepted { option_id: opt.id }
    }

    /// 失焦：收起面板並解除組字鎖定，同時保留未解草稿供使用者後續更正或一鍵恢復。
    pub fn blur(&mut self) -> ComboboxDecision {
        self.composing = false;
        self.phase = ComboboxPhase::Closed;
        self.active_index = None;
        self.active_key = None;
        if self.unresolved {
            ComboboxDecision::UnresolvedBlur
        } else {
            ComboboxDecision::Closed
        }
    }

    /// 卸載清理：安全重設進行中的組字與彈出狀態。
    pub fn unmount(&mut self) {
        self.composing = false;
        self.phase = ComboboxPhase::Closed;
        self.active_index = None;
        self.active_key = None;
    }

    /// 表單提交守門點：存在未解草稿時阻擋提交。
    pub const fn can_submit(&self) -> bool {
        !self.unresolved && !self.composing && self.submission_generation().is_some()
    }
}
