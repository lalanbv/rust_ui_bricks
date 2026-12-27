//! Sonner 風格堆疊通知引擎（0GC、Promise 狀態原地轉換、懸停展開與滑動關閉）。
//!
//! 參考 `emilkowalski/sonner` 核心互動機制並嚴格對應 Rust UI Bricks 線性生命週期契約：
//! - 支援堆疊收合（景深縮放 1.0 → 0.95 → 0.90）與懸停／聚焦自動展開排列。
//! - 支援 Promise 原地狀態轉換（`Loading → Success / Error` 維持同一 `NotificationId`，無跳閃）。
//! - 支援滑動關閉手勢門檻判定與未達門檻彈回，以及 `dedupe_key` 去重與視窗失焦自動暫停計時。

use bricks_tokens::{BricksError, IdAllocator, NotificationId};

/// <summary>通知語義色調（含 Promise 進行中態）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToastTone {
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
    Loading,
}

/// <summary>通知佇列停靠方位。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SonnerPosition {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

/// <summary>單一通知項目之線性生命週期狀態。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToastPhase {
    Active,
    Swiping,
    Dismissed,
}

/// <summary>單一 Sonner 通知槽位資料（固定大小 Copy，0GC）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SonnerEntry {
    pub id: NotificationId,
    pub dedupe_key: u64,
    pub tone: ToastTone,
    pub phase: ToastPhase,
    pub duration_ms: u32,
    pub remaining_ms: u32,
    pub paused: bool,
    pub dismissible: bool,
    pub promise_pending: bool,
    pub swipe_offset_px: i32,
}

impl SonnerEntry {
    const EMPTY: Self = Self {
        id: match NotificationId::from_raw(1) {
            Some(id) => id,
            None => unreachable!(),
        },
        dedupe_key: 0,
        tone: ToastTone::Neutral,
        phase: ToastPhase::Dismissed,
        duration_ms: 0,
        remaining_ms: 0,
        paused: false,
        dismissible: true,
        promise_pending: false,
        swipe_offset_px: 0,
    };

    pub const fn is_alive(self) -> bool {
        !matches!(self.phase, ToastPhase::Dismissed)
    }
}

/// <summary>單一通知在堆疊中之幾何視覺佈局輸出（0GC 堆疊陣列計算結果）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToastLayoutSlot {
    pub id: NotificationId,
    pub tone: ToastTone,
    pub stack_index: usize,
    pub offset_y_px: i32,
    pub scale_permille: u16,
    pub opacity_permille: u16,
    pub swipe_offset_px: i32,
    pub visible: bool,
}

impl ToastLayoutSlot {
    pub const EMPTY: Self = Self {
        id: match NotificationId::from_raw(1) {
            Some(id) => id,
            None => unreachable!(),
        },
        tone: ToastTone::Neutral,
        stack_index: 0,
        offset_y_px: 0,
        scale_permille: 1000,
        opacity_permille: 0,
        swipe_offset_px: 0,
        visible: false,
    };
}

/// <summary>固定容量、0GC 之 Sonner 堆疊通知狀態機。</summary>
#[derive(Debug)]
pub struct SonnerEngine<const MAX_TOASTS: usize> {
    alloc: IdAllocator,
    entries: [SonnerEntry; MAX_TOASTS],
    pub max_visible: usize,
    pub position: SonnerPosition,
    expanded: bool,
    window_focused: bool,
}

impl<const MAX_TOASTS: usize> Default for SonnerEngine<MAX_TOASTS> {
    fn default() -> Self {
        Self::new(3, SonnerPosition::BottomRight)
    }
}

impl<const MAX_TOASTS: usize> SonnerEngine<MAX_TOASTS> {
    pub const fn new(max_visible: usize, position: SonnerPosition) -> Self {
        Self {
            alloc: IdAllocator::new(),
            entries: [SonnerEntry::EMPTY; MAX_TOASTS],
            max_visible,
            position,
            expanded: false,
            window_focused: true,
        }
    }

    pub const fn is_expanded(&self) -> bool {
        self.expanded
    }

    pub const fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
    }

    pub const fn set_window_focused(&mut self, focused: bool) {
        self.window_focused = focused;
    }

    pub fn active_count(&self) -> usize {
        self.entries.iter().filter(|e| e.is_alive()).count()
    }

    pub fn get(&self, id: NotificationId) -> Option<&SonnerEntry> {
        self.entries.iter().find(|e| e.is_alive() && e.id == id)
    }

    /// 推入一筆通知：非零 `dedupe_key` 命中活躍項目時原地更新色調並重置計時。
    pub fn push(
        &mut self,
        dedupe_key: u64,
        tone: ToastTone,
        duration_ms: u32,
        dismissible: bool,
    ) -> Result<NotificationId, BricksError> {
        if dedupe_key != 0 {
            for slot in &mut self.entries {
                if slot.is_alive() && slot.dedupe_key == dedupe_key {
                    slot.tone = tone;
                    slot.duration_ms = duration_ms;
                    slot.remaining_ms = duration_ms;
                    slot.dismissible = dismissible;
                    slot.promise_pending = matches!(tone, ToastTone::Loading);
                    slot.swipe_offset_px = 0;
                    slot.phase = ToastPhase::Active;
                    return Ok(slot.id);
                }
            }
        }
        let id = NotificationId::from_raw(self.alloc.next_raw()?)
            .ok_or_else(|| BricksError::quota("sonner.id_exhausted"))?;
        if self.active_count() >= MAX_TOASTS {
            self.evict_oldest_non_pending();
        }
        let free = self
            .entries
            .iter_mut()
            .find(|e| !e.is_alive())
            .ok_or_else(|| BricksError::quota("sonner.capacity_full"))?;
        *free = SonnerEntry {
            id,
            dedupe_key,
            tone,
            phase: ToastPhase::Active,
            duration_ms,
            remaining_ms: duration_ms,
            paused: false,
            dismissible,
            promise_pending: matches!(tone, ToastTone::Loading),
            swipe_offset_px: 0,
        };
        Ok(id)
    }

    /// 啟動一筆 Promise 通知（`Loading` 態，不自動倒數過期，等待 `resolve_promise`）。
    pub fn start_promise(&mut self, dedupe_key: u64) -> Result<NotificationId, BricksError> {
        self.push(dedupe_key, ToastTone::Loading, 0, false)
    }

    /// 將既有的 Promise 通知原地轉態為 `Success` 或 `Danger`，若該 ID 已失效則零副作用回傳 `false`。
    pub fn resolve_promise(&mut self, id: NotificationId, success: bool, duration_ms: u32) -> bool {
        for slot in &mut self.entries {
            if slot.is_alive() && slot.id == id && slot.promise_pending {
                slot.promise_pending = false;
                slot.tone = if success {
                    ToastTone::Success
                } else {
                    ToastTone::Danger
                };
                slot.duration_ms = duration_ms;
                slot.remaining_ms = duration_ms;
                slot.dismissible = true;
                return true;
            }
        }
        false
    }

    pub fn set_paused(&mut self, id: NotificationId, paused: bool) -> bool {
        for slot in &mut self.entries {
            if slot.is_alive() && slot.id == id {
                slot.paused = paused;
                return true;
            }
        }
        false
    }

    /// 開始滑動關閉手勢（僅限 `dismissible` 之活躍通知）。
    pub fn begin_swipe(&mut self, id: NotificationId) -> bool {
        for slot in &mut self.entries {
            if slot.is_alive() && slot.id == id && slot.dismissible {
                slot.phase = ToastPhase::Swiping;
                slot.swipe_offset_px = 0;
                return true;
            }
        }
        false
    }

    /// 更新滑動位移像素量（0GC）。
    pub fn move_swipe(&mut self, id: NotificationId, delta_px: i32) -> bool {
        for slot in &mut self.entries {
            if slot.id == id && slot.phase == ToastPhase::Swiping {
                slot.swipe_offset_px = delta_px;
                return true;
            }
        }
        false
    }

    /// 結束滑動手勢：超過門檻即確定性關閉並回傳 `true`（若清空最後一則通知自動收起展開態）。
    pub fn end_swipe(&mut self, id: NotificationId, threshold_px: i32) -> bool {
        let threshold = threshold_px.max(1);
        let mut dismissed = false;
        let mut found = false;
        for slot in &mut self.entries {
            if slot.id == id && slot.phase == ToastPhase::Swiping {
                found = true;
                if slot.swipe_offset_px.saturating_abs() >= threshold {
                    slot.phase = ToastPhase::Dismissed;
                    slot.swipe_offset_px = 0;
                    dismissed = true;
                } else {
                    slot.phase = ToastPhase::Active;
                    slot.swipe_offset_px = 0;
                }
                break;
            }
        }
        if dismissed && self.active_count() == 0 {
            self.expanded = false;
        }
        found && dismissed
    }

    pub fn dismiss(&mut self, id: NotificationId) -> bool {
        let mut removed = false;
        for slot in &mut self.entries {
            if slot.is_alive() && slot.id == id {
                slot.phase = ToastPhase::Dismissed;
                slot.swipe_offset_px = 0;
                removed = true;
                break;
            }
        }
        if removed && self.active_count() == 0 {
            self.expanded = false;
        }
        removed
    }

    pub fn dismiss_all(&mut self) -> usize {
        let mut count = 0;
        for slot in &mut self.entries {
            if slot.is_alive() {
                slot.phase = ToastPhase::Dismissed;
                slot.swipe_offset_px = 0;
                count += 1;
            }
        }
        self.expanded = false;
        count
    }

    /// 推進邏輯時鐘（毫秒）：視窗失焦、堆疊展開、滑動中或 Promise 等待中皆自動暫停倒數。
    pub fn tick(&mut self, elapsed_ms: u32) -> usize {
        if !self.window_focused || self.expanded {
            return 0;
        }
        let mut expired = 0;
        for slot in &mut self.entries {
            if slot.phase == ToastPhase::Active
                && !slot.paused
                && !slot.promise_pending
                && slot.remaining_ms > 0
            {
                slot.remaining_ms = slot.remaining_ms.saturating_sub(elapsed_ms);
                if slot.remaining_ms == 0 {
                    slot.phase = ToastPhase::Dismissed;
                    expired += 1;
                }
            }
        }
        expired
    }

    /// 計算最新至最舊排序之 Sonner 堆疊視覺幾何（完全 0GC，寫入呼叫端緩衝區）。
    pub fn compute_stack_layout(
        &self,
        card_height_px: i32,
        gap_px: i32,
        out: &mut [ToastLayoutSlot],
    ) -> usize {
        let mut ordered = [0usize; MAX_TOASTS];
        let mut count = 0usize;
        for (idx, entry) in self.entries.iter().enumerate() {
            if entry.is_alive() {
                ordered[count] = idx;
                count += 1;
            }
        }
        // 依 id 由大到小插入排序（最新通知位於最前排 stack_index = 0）
        for i in 1..count {
            let key = ordered[i];
            let key_id = self.entries[key].id.raw();
            let mut j = i;
            while j > 0 && self.entries[ordered[j - 1]].id.raw() < key_id {
                ordered[j] = ordered[j - 1];
                j -= 1;
            }
            ordered[j] = key;
        }

        let dir_sign: i32 = match self.position {
            SonnerPosition::TopLeft | SonnerPosition::TopCenter | SonnerPosition::TopRight => 1,
            SonnerPosition::BottomLeft
            | SonnerPosition::BottomCenter
            | SonnerPosition::BottomRight => -1,
        };
        let written = count.min(out.len());
        let max_vis = self.max_visible.max(1);
        for (stack_idx, slot_out) in out.iter_mut().take(written).enumerate() {
            let e = self.entries[ordered[stack_idx]];
            let visible = stack_idx < max_vis;
            let idx_i32 = i32::try_from(stack_idx).unwrap_or(i32::MAX);
            let max_vis_i32 = i32::try_from(max_vis).unwrap_or(i32::MAX);
            let (offset_y_px, scale_permille, opacity_permille) = if !visible {
                (
                    dir_sign.saturating_mul(max_vis_i32.saturating_mul(14)),
                    850,
                    0,
                )
            } else if self.expanded {
                let step = card_height_px.max(24).saturating_add(gap_px.max(0));
                (
                    dir_sign.saturating_mul(idx_i32.saturating_mul(step)),
                    1000,
                    1000,
                )
            } else {
                let scale = 1000u16.saturating_sub((stack_idx as u16).saturating_mul(50));
                let opacity = 1000u16.saturating_sub((stack_idx as u16).saturating_mul(120));
                (
                    dir_sign.saturating_mul(idx_i32.saturating_mul(14)),
                    scale.max(850),
                    opacity,
                )
            };
            *slot_out = ToastLayoutSlot {
                id: e.id,
                tone: e.tone,
                stack_index: stack_idx,
                offset_y_px,
                scale_permille,
                opacity_permille,
                swipe_offset_px: e.swipe_offset_px,
                visible,
            };
        }
        written
    }

    fn evict_oldest_non_pending(&mut self) {
        let mut victim: Option<usize> = None;
        let mut oldest_raw = u64::MAX;
        for (i, slot) in self.entries.iter().enumerate() {
            if slot.is_alive() && !slot.promise_pending && slot.id.raw() < oldest_raw {
                oldest_raw = slot.id.raw();
                victim = Some(i);
            }
        }
        // 若全部都是 pending，退而淘汰最舊一筆確保有界佇列永不死鎖
        if victim.is_none() {
            for (i, slot) in self.entries.iter().enumerate() {
                if slot.is_alive() && slot.id.raw() < oldest_raw {
                    oldest_raw = slot.id.raw();
                    victim = Some(i);
                }
            }
        }
        if let Some(i) = victim {
            self.entries[i].phase = ToastPhase::Dismissed;
            self.entries[i].swipe_offset_px = 0;
        }
    }
}
