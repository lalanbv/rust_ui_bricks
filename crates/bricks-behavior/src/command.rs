//! cmdk 風格快速命令面板 0GC 模糊評分、分組與巢狀子頁引擎。
//!
//! 參考 `pacocoursey/cmdk` 核心互動模型，全部評分與排序在呼叫端固定緩衝區中原地完成（0GC）：
//! - UTF-8 安全的子序列模糊評分（含前綴加分、單字邊界首字母縮寫加分、連續字元連擊加分）。
//! - 巢狀命令子頁堆疊（`push_page`／空白查詢按 Backspace `pop_page`）。
//! - 自動略過停用項目與非目前子頁之命令，支援循環方向鍵、Home/End 與安全確認。

use bricks_tokens::{BricksError, CommandId};

/// <summary>借用優先的命令項目宣告（零堆積配置）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandItemRef<'a> {
    pub id: CommandId,
    pub group_id: u16,
    pub page_id: u16,
    pub label: &'a str,
    pub keywords: &'a str,
    pub disabled: bool,
}

/// <summary>模糊篩選後的排序結果項。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RankedCommand {
    pub item_index: usize,
    pub id: CommandId,
    pub group_id: u16,
    pub score: u32,
}

impl RankedCommand {
    /// <summary>任何有效切片都不可能包含這個索引，空槽即使遇到第一組第一個鍵也不可選。</summary>
    pub const EMPTY: Self = Self {
        item_index: usize::MAX,
        id: CommandId::INVALID,
        group_id: 0,
        score: 0,
    };
}

/// <summary>0GC 確定性模糊子序列評分器（支援 ASCII 忽略大小寫與完整 Unicode 字元）。</summary>
pub fn fuzzy_match_score(query: &str, target: &str) -> Option<u32> {
    let q_trimmed = query.trim();
    if q_trimmed.is_empty() {
        return Some(1);
    }
    let mut score: u32 = 10;
    let mut t_iter = target.chars().enumerate().peekable();
    let mut prev_match_pos: Option<usize> = None;
    let mut prev_target_char: Option<char> = None;
    let mut consecutive: u32 = 0;

    for q_ch in q_trimmed.chars() {
        if q_ch.is_whitespace() {
            continue;
        }
        let q_low = q_ch.to_ascii_lowercase();
        let mut matched = false;
        for (pos, t_ch) in t_iter.by_ref() {
            let t_low = t_ch.to_ascii_lowercase();
            let is_boundary = pos == 0
                || prev_target_char.is_some_and(|p| {
                    p.is_whitespace() || matches!(p, '-' | '_' | '/' | '.' | '·' | ':')
                });
            prev_target_char = Some(t_ch);

            if t_low == q_low {
                score = score.saturating_add(16);
                if pos == 0 {
                    score = score.saturating_add(40);
                } else if is_boundary {
                    score = score.saturating_add(25);
                }
                if let Some(prev_pos) = prev_match_pos {
                    if pos == prev_pos + 1 {
                        consecutive = consecutive.saturating_add(1);
                        score = score.saturating_add(18u32.saturating_add(consecutive.min(5) * 4));
                    } else {
                        consecutive = 0;
                        let gap = (pos - prev_pos).min(12) as u32;
                        score = score.saturating_sub(gap);
                    }
                }
                prev_match_pos = Some(pos);
                matched = true;
                break;
            }
        }
        if !matched {
            return None;
        }
    }

    // 較簡潔精確的標題給予些微加分，確保完全匹配排在最前面
    let target_len = target.chars().count().min(64) as u32;
    Some(score.saturating_add(64u32.saturating_sub(target_len)))
}

/// <summary>固定子頁深度之 cmdk 命令面板狀態機（0GC）。</summary>
#[derive(Clone, Debug)]
pub struct CommandPaletteEngine<const MAX_PAGES: usize> {
    open: bool,
    page_stack: [u16; MAX_PAGES],
    page_depth: usize,
    active_result_index: Option<usize>,
}

impl<const MAX_PAGES: usize> Default for CommandPaletteEngine<MAX_PAGES> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const MAX_PAGES: usize> CommandPaletteEngine<MAX_PAGES> {
    pub const fn new() -> Self {
        Self {
            open: false,
            page_stack: [0; MAX_PAGES],
            page_depth: 0,
            active_result_index: None,
        }
    }

    pub const fn is_open(&self) -> bool {
        self.open
    }

    pub const fn current_page(&self) -> u16 {
        if self.page_depth == 0 {
            0
        } else {
            self.page_stack[self.page_depth - 1]
        }
    }

    pub const fn page_depth(&self) -> usize {
        self.page_depth
    }

    pub const fn active_result_index(&self) -> Option<usize> {
        self.active_result_index
    }

    pub fn open(&mut self) {
        self.open = true;
        self.page_depth = 0;
        self.active_result_index = None;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.page_depth = 0;
        self.active_result_index = None;
    }

    pub fn push_page(&mut self, page_id: u16) -> Result<(), BricksError> {
        if !self.open {
            return Err(BricksError::stale("cmdk.not_open"));
        }
        if self.page_depth >= MAX_PAGES {
            return Err(BricksError::quota("cmdk.page_stack_full"));
        }
        self.page_stack[self.page_depth] = page_id;
        self.page_depth += 1;
        self.active_result_index = None;
        Ok(())
    }

    /// 空白查詢按下 Backspace 時退回上一層命令頁。
    pub fn pop_page(&mut self) -> bool {
        if self.page_depth == 0 {
            return false;
        }
        self.page_depth -= 1;
        self.active_result_index = None;
        true
    }

    /// 依目前子頁與查詢字串執行 0GC 模糊評分、Top-K 有序維護與活動項自動校正（不因緩衝滿而截斷後方高分項）。
    pub fn filter_and_rank(
        &mut self,
        query: &str,
        items: &[CommandItemRef<'_>],
        out: &mut [RankedCommand],
    ) -> usize {
        let cur_page = self.current_page();
        let cap = out.len();
        if cap == 0 || !self.open {
            self.active_result_index = None;
            return 0;
        }
        let mut count = 0usize;

        for (idx, item) in items.iter().enumerate() {
            if item.page_id != cur_page || item.id == CommandId::INVALID {
                continue;
            }
            let s_label = fuzzy_match_score(query, item.label);
            let s_kw = if item.keywords.is_empty() {
                None
            } else {
                fuzzy_match_score(query, item.keywords).map(|s| s.saturating_sub(4))
            };
            let best = match (s_label, s_kw) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
            if let Some(score) = best {
                let candidate = RankedCommand {
                    item_index: idx,
                    id: item.id,
                    group_id: item.group_id,
                    score,
                };
                // 維護 Top-K 有序陣列（0GC）：高分在前，同分保留原順序
                let better = |a: RankedCommand, b: RankedCommand| -> bool {
                    a.score > b.score || (a.score == b.score && a.item_index < b.item_index)
                };
                if count < cap {
                    let mut pos = count;
                    while pos > 0 && better(candidate, out[pos - 1]) {
                        out[pos] = out[pos - 1];
                        pos -= 1;
                    }
                    out[pos] = candidate;
                    count += 1;
                } else if better(candidate, out[cap - 1]) {
                    let mut pos = cap - 1;
                    while pos > 0 && better(candidate, out[pos - 1]) {
                        out[pos] = out[pos - 1];
                        pos -= 1;
                    }
                    out[pos] = candidate;
                }
            }
        }

        // 校準活動游標至第一個可用結果
        self.active_result_index = (0..count).find(|&i| !items[out[i].item_index].disabled);
        count
    }

    pub fn move_next(
        &mut self,
        ranked: &[RankedCommand],
        items: &[CommandItemRef<'_>],
    ) -> Option<usize> {
        self.step(ranked, items, 1)
    }

    pub fn move_prev(
        &mut self,
        ranked: &[RankedCommand],
        items: &[CommandItemRef<'_>],
    ) -> Option<usize> {
        self.step(ranked, items, -1)
    }

    /// <summary>宿主可以保留舊排名。換頁、換鍵或換組後，同一格索引不能沿用先前的命令。</summary>
    fn selectable(&self, rank: &RankedCommand, items: &[CommandItemRef<'_>]) -> bool {
        self.open
            && rank.id != CommandId::INVALID
            && items.get(rank.item_index).is_some_and(|item| {
                !item.disabled
                    && item.page_id == self.current_page()
                    && item.id == rank.id
                    && item.group_id == rank.group_id
            })
    }

    /// <summary>翻頁時只在可見範圍定位第一個可用結果。全頁停用便清空游標，避免繞回上一頁或無限循環。</summary>
    pub fn move_to_page(
        &mut self,
        ranked: &[RankedCommand],
        items: &[CommandItemRef<'_>],
        range: core::ops::Range<usize>,
    ) -> Option<usize> {
        self.active_result_index = ranked.get(range.clone()).and_then(|page| {
            page.iter()
                .position(|r| self.selectable(r, items))
                .map(|i| range.start + i)
        });
        self.active_result_index
    }

    pub fn move_home(
        &mut self,
        ranked: &[RankedCommand],
        items: &[CommandItemRef<'_>],
    ) -> Option<usize> {
        self.active_result_index = ranked.iter().position(|r| self.selectable(r, items));
        self.active_result_index
    }

    pub fn move_end(
        &mut self,
        ranked: &[RankedCommand],
        items: &[CommandItemRef<'_>],
    ) -> Option<usize> {
        self.active_result_index = ranked.iter().rposition(|r| self.selectable(r, items));
        self.active_result_index
    }

    /// 確認目前活動項：若有效且未停用即回傳 `CommandId`。
    pub fn confirm_active(
        &self,
        ranked: &[RankedCommand],
        items: &[CommandItemRef<'_>],
    ) -> Option<CommandId> {
        if !self.open {
            return None;
        }
        let idx = self.active_result_index?;
        let entry = ranked.get(idx)?;
        self.selectable(entry, items).then_some(entry.id)
    }

    fn step(
        &mut self,
        ranked: &[RankedCommand],
        items: &[CommandItemRef<'_>],
        dir: isize,
    ) -> Option<usize> {
        if ranked.is_empty() {
            self.active_result_index = None;
            return None;
        }
        let len = ranked.len();
        let mut cursor = match self.active_result_index {
            Some(i) if i < len => i,
            _ => {
                if dir > 0 {
                    len - 1
                } else {
                    0
                }
            }
        };
        for _ in 0..len {
            cursor = (cursor as isize + dir).rem_euclid(len as isize) as usize;
            if self.selectable(&ranked[cursor], items) {
                self.active_result_index = Some(cursor);
                return self.active_result_index;
            }
        }
        self.active_result_index = None;
        None
    }
}
