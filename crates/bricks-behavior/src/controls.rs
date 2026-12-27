//! 通用高頻控制項 0GC 行為狀態機群組（補齊全部 88 元件之狀態機閉環，零規格孤兒）。
//!
//! 包含八組純 Rust、固定容量、零堆積配置（0GC）且具備完整鍵盤無障礙與 RTL 鏡射的引擎：
//! 1. `SegmentedEngine`：分段控制器與單選群組（RadioGroup 共用）。
//! 2. `StepperEngine`：線性／非線性步驟條（含完成與錯誤位元遮罩）。
//! 3. `PaginationEngine`：確定性分頁計算與 0GC 省略號視窗槽位生成。
//! 4. `RateEngine`：十分位定點星等評分（支援半星、再次點擊清空與唯讀）。
//! 5. `TimePickerEngine`：純整數時分秒選取器（12/24 小時制、步進與 0GC 格式化）。
//! 6. `RangeSliderEngine`：雙滑塊區間滑桿（非交錯夾緊、最小間距與雙端鍵盤控制）。
//! 7. `TransferEngine`：雙欄穿梭框（左↔右批次移轉、停用跳過與全選）。
//! 8. `TagInputEngine`：動態標籤輸入引擎（定長去重、容量上限與空白 Backspace 刪除）。

#[cfg(any(
    feature = "segmented_control",
    feature = "stepper",
    feature = "rate",
    feature = "time_picker",
    feature = "range_slider",
    feature = "transfer",
    feature = "tag_input"
))]
use bricks_tokens::BricksError;

/* ==========================================================================
1. SegmentedEngine（分段控制器／RadioGroup 共用 0GC 引擎）
========================================================================== */

#[cfg(feature = "segmented_control")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentedKey {
    Prev,
    Next,
    Home,
    End,
}

#[cfg(feature = "segmented_control")]
#[derive(Clone, Debug)]
pub struct SegmentedEngine<const MAX_OPTIONS: usize> {
    disabled: [bool; MAX_OPTIONS],
    len: usize,
    selected: usize,
    pub rtl: bool,
}

#[cfg(feature = "segmented_control")]
impl<const MAX_OPTIONS: usize> SegmentedEngine<MAX_OPTIONS> {
    pub const fn new(len: usize, initial_selected: usize) -> Result<Self, BricksError> {
        if len == 0 || len > MAX_OPTIONS {
            return Err(BricksError::invalid("segmented.invalid_len"));
        }
        let sel = if initial_selected < len {
            initial_selected
        } else {
            0
        };
        Ok(Self {
            disabled: [false; MAX_OPTIONS],
            len,
            selected: sel,
            rtl: false,
        })
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn selected(&self) -> usize {
        self.selected
    }

    pub fn set_disabled(&mut self, index: usize, is_disabled: bool) -> Result<(), BricksError> {
        if index >= self.len {
            return Err(BricksError::invalid("segmented.index_oob"));
        }
        self.disabled[index] = is_disabled;
        // 若停用目前選取項，確定性自動移轉至最近可用項
        if is_disabled && self.selected == index {
            self.selected = ((index + 1)..self.len)
                .find(|&i| !self.disabled[i])
                .or_else(|| (0..index).rev().find(|&i| !self.disabled[i]))
                .unwrap_or(index);
        }
        Ok(())
    }

    pub fn select(&mut self, index: usize) -> Result<usize, BricksError> {
        if index >= self.len {
            return Err(BricksError::invalid("segmented.index_oob"));
        }
        if self.disabled[index] {
            return Err(BricksError::invalid("segmented.option_disabled"));
        }
        self.selected = index;
        Ok(self.selected)
    }

    /// 方向鍵循環切換（自動跳過停用選項；RTL 自動鏡射 Prev/Next）。
    pub fn handle_key(&mut self, key: SegmentedKey) -> usize {
        self.selected = segmented_target(
            self.len,
            self.selected,
            self.rtl,
            key,
            &self.disabled[..self.len],
        )
        .unwrap_or(self.selected);
        self.selected
    }
}

/// <summary>借用式規格與固定容量引擎共用導覽。空遮罩表示全開，無任何可用項目時不產生目標。</summary>
#[cfg(feature = "segmented_control")]
pub fn segmented_target(
    len: usize,
    current: usize,
    rtl: bool,
    key: SegmentedKey,
    disabled: &[bool],
) -> Option<usize> {
    if current >= len || (!disabled.is_empty() && disabled.len() != len) {
        return None;
    }
    let enabled = |&i: &usize| !disabled.get(i).copied().unwrap_or(false);
    match key {
        SegmentedKey::Home => (0..len).find(enabled),
        SegmentedKey::End => (0..len).rev().find(enabled),
        // 分成兩段，避免索引加上帶符號偏移量時跨越整數邊界。
        SegmentedKey::Next | SegmentedKey::Prev if (key == SegmentedKey::Next) != rtl => {
            (current + 1..len).chain(0..=current).find(enabled)
        }
        _ => (0..current).rev().chain((current..len).rev()).find(enabled),
    }
}

/* ==========================================================================
2. StepperEngine（線性／非線性多階段步驟條，位元遮罩 0GC，最多 32 步）
========================================================================== */

#[cfg(feature = "stepper")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepStatus {
    Pending,
    Active,
    Completed,
    Error,
    Disabled,
}

#[cfg(feature = "stepper")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepperEngine {
    step_count: u8,
    active_step: u8,
    pub linear: bool,
    completed_mask: u32,
    error_mask: u32,
    disabled_mask: u32,
}

#[cfg(feature = "stepper")]
impl StepperEngine {
    pub const fn new(step_count: u8, linear: bool) -> Result<Self, BricksError> {
        if step_count == 0 || step_count > 32 {
            return Err(BricksError::invalid("stepper.invalid_step_count"));
        }
        Ok(Self {
            step_count,
            active_step: 0,
            linear,
            completed_mask: 0,
            error_mask: 0,
            disabled_mask: 0,
        })
    }

    pub const fn step_count(&self) -> u8 {
        self.step_count
    }

    pub const fn active_step(&self) -> u8 {
        self.active_step
    }

    pub const fn status_of(&self, idx: u8) -> StepStatus {
        if idx >= self.step_count {
            return StepStatus::Disabled;
        }
        let bit = 1u32 << idx;
        if (self.disabled_mask & bit) != 0 {
            StepStatus::Disabled
        } else if (self.error_mask & bit) != 0 {
            StepStatus::Error
        } else if idx == self.active_step {
            StepStatus::Active
        } else if (self.completed_mask & bit) != 0 {
            StepStatus::Completed
        } else {
            StepStatus::Pending
        }
    }

    pub fn set_disabled(&mut self, idx: u8, disabled: bool) -> Result<(), BricksError> {
        if idx >= self.step_count {
            return Err(BricksError::invalid("stepper.step_oob"));
        }
        let bit = 1u32 << idx;
        if disabled {
            self.disabled_mask |= bit;
            if self.active_step == idx {
                self.active_step = ((idx + 1)..self.step_count)
                    .find(|&i| (self.disabled_mask & (1u32 << i)) == 0)
                    .or_else(|| {
                        (0..idx)
                            .rev()
                            .find(|&i| (self.disabled_mask & (1u32 << i)) == 0)
                    })
                    .unwrap_or(idx);
            }
        } else {
            self.disabled_mask &= !bit;
        }
        Ok(())
    }

    pub fn set_error(&mut self, idx: u8, has_error: bool) -> Result<(), BricksError> {
        if idx >= self.step_count {
            return Err(BricksError::invalid("stepper.step_oob"));
        }
        let bit = 1u32 << idx;
        if has_error {
            self.error_mask |= bit;
            self.completed_mask &= !bit;
        } else {
            self.error_mask &= !bit;
        }
        Ok(())
    }

    /// 標記目前步驟完成並前進至下一個可用步驟（停用或錯誤步驟禁止前進）。
    pub fn complete_and_next(&mut self) -> Result<u8, BricksError> {
        let cur_bit = 1u32 << self.active_step;
        if (self.disabled_mask & cur_bit) != 0 {
            return Err(BricksError::invalid("stepper.step_disabled"));
        }
        if (self.error_mask & cur_bit) != 0 {
            return Err(BricksError::invalid("stepper.current_step_has_error"));
        }
        self.completed_mask |= cur_bit;
        for next in (self.active_step + 1)..self.step_count {
            if (self.disabled_mask & (1u32 << next)) == 0 {
                self.active_step = next;
                return Ok(self.active_step);
            }
        }
        Ok(self.active_step)
    }

    pub fn prev(&mut self) -> u8 {
        for prev in (0..self.active_step).rev() {
            if (self.disabled_mask & (1u32 << prev)) == 0 {
                self.active_step = prev;
                break;
            }
        }
        self.active_step
    }

    /// 跳轉至指定步驟：線性模式下不可跳過未完成的先前步驟。
    pub fn goto(&mut self, target: u8) -> Result<u8, BricksError> {
        if target >= self.step_count {
            return Err(BricksError::invalid("stepper.step_oob"));
        }
        if (self.disabled_mask & (1u32 << target)) != 0 {
            return Err(BricksError::invalid("stepper.step_disabled"));
        }
        if self.linear && target > self.active_step {
            for prev in 0..target {
                let bit = 1u32 << prev;
                if (self.disabled_mask & bit) == 0 && (self.completed_mask & bit) == 0 {
                    return Err(BricksError::invalid(
                        "stepper.linear_prerequisite_incomplete",
                    ));
                }
            }
        }
        self.active_step = target;
        Ok(self.active_step)
    }

    pub const fn completed_count(&self) -> u32 {
        self.completed_mask.count_ones()
    }
}

/* ==========================================================================
3. PaginationEngine（確定性分頁與 0GC 省略號視窗生成器）
========================================================================== */

#[cfg(feature = "pagination")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageSlot {
    Page(usize),
    Ellipsis,
}

#[cfg(feature = "pagination")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaginationEngine {
    current_page: usize, // 1-based
    total_pages: usize,
    pub sibling_count: usize,
    pub boundary_count: usize,
}

#[cfg(feature = "pagination")]
impl PaginationEngine {
    pub const fn new(total_pages: usize) -> Self {
        let clamped = if total_pages == 0 { 1 } else { total_pages };
        Self {
            current_page: 1,
            total_pages: clamped,
            sibling_count: 1,
            boundary_count: 1,
        }
    }

    pub const fn current_page(&self) -> usize {
        self.current_page
    }

    pub const fn total_pages(&self) -> usize {
        self.total_pages
    }

    pub const fn can_prev(&self) -> bool {
        self.current_page > 1
    }

    pub const fn can_next(&self) -> bool {
        self.current_page < self.total_pages
    }

    pub fn set_total_pages(&mut self, total: usize) {
        self.total_pages = total.max(1);
        if self.current_page > self.total_pages {
            self.current_page = self.total_pages;
        }
    }

    pub fn goto(&mut self, page: usize) -> usize {
        self.current_page = page.clamp(1, self.total_pages);
        self.current_page
    }

    pub fn next_page(&mut self) -> bool {
        if self.can_next() {
            self.current_page += 1;
            true
        } else {
            false
        }
    }

    pub fn prev_page(&mut self) -> bool {
        if self.can_prev() {
            self.current_page -= 1;
            true
        } else {
            false
        }
    }

    /// 以 0GC 輸出分頁按鈕序列（含首尾頁碼、相鄰頁與 `Ellipsis`），寫入呼叫端陣列。
    pub fn build_slots(&self, out: &mut [PageSlot]) -> usize {
        let mut n = 0usize;
        let mut push = |slot: PageSlot| {
            if n < out.len() {
                out[n] = slot;
                n += 1;
            }
        };
        let b = self.boundary_count.max(1);
        let s = self.sibling_count;
        let total = self.total_pages;
        let cur = self.current_page;

        let threshold = b
            .saturating_mul(2)
            .saturating_add(s.saturating_mul(2))
            .saturating_add(3);
        if total <= threshold {
            for p in 1..=total {
                push(PageSlot::Page(p));
            }
            return n;
        }

        let left_sib = cur.saturating_sub(s).max(b.saturating_add(2));
        let right_sib = cur
            .saturating_add(s)
            .min(total.saturating_sub(b.saturating_add(1)));

        for p in 1..=b {
            push(PageSlot::Page(p));
        }
        if left_sib > b + 2 {
            push(PageSlot::Ellipsis);
        } else if left_sib == b + 2 {
            push(PageSlot::Page(b + 1));
        }
        for p in left_sib..=right_sib {
            push(PageSlot::Page(p));
        }
        if right_sib + 2 < total - b + 1 {
            push(PageSlot::Ellipsis);
        } else if right_sib + 2 == total - b + 1 {
            push(PageSlot::Page(total - b));
        }
        for p in (total - b + 1)..=total {
            push(PageSlot::Page(p));
        }
        n
    }
}

/* ==========================================================================
4. RateEngine（十分位定點星等評分引擎，零浮點 0GC）
========================================================================== */

#[cfg(feature = "rate")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateEngine {
    value_tenths: u8, // 0..=max_stars*10，例如 45 = 4.5 顆星
    max_stars: u8,
    pub allow_half: bool,
    pub allow_clear: bool,
    pub readonly: bool,
    pub rtl: bool,
}

#[cfg(feature = "rate")]
impl RateEngine {
    pub const fn new(
        max_stars: u8,
        allow_half: bool,
        allow_clear: bool,
    ) -> Result<Self, BricksError> {
        if max_stars == 0 || max_stars > 10 {
            return Err(BricksError::invalid("rate.invalid_max_stars"));
        }
        Ok(Self {
            value_tenths: 0,
            max_stars,
            allow_half,
            allow_clear,
            readonly: false,
            rtl: false,
        })
    }

    pub const fn value_tenths(&self) -> u8 {
        self.value_tenths
    }

    pub const fn max_tenths(&self) -> u8 {
        self.max_stars * 10
    }

    pub fn select_tenths(&mut self, tenths: u8) -> u8 {
        if self.readonly {
            return self.value_tenths;
        }
        let step = if self.allow_half { 5 } else { 10 };
        let snapped = ((tenths.min(self.max_tenths()) + step / 2) / step) * step;
        if self.allow_clear && snapped == self.value_tenths {
            self.value_tenths = 0;
        } else if !self.allow_clear && snapped == 0 {
            // allow_clear == false 時禁止清回 0
            if self.value_tenths == 0 {
                self.value_tenths = step.min(self.max_tenths());
            }
        } else {
            self.value_tenths = snapped.min(self.max_tenths());
        }
        self.value_tenths
    }

    pub fn step_key(&mut self, increase: bool) -> u8 {
        if self.readonly {
            return self.value_tenths;
        }
        let eff_inc = if self.rtl { !increase } else { increase };
        let step = if self.allow_half { 5 } else { 10 };
        if eff_inc {
            self.value_tenths = (self.value_tenths + step).min(self.max_tenths());
        } else {
            let floor = if self.allow_clear || self.value_tenths == 0 {
                0
            } else {
                step.min(self.max_tenths())
            };
            self.value_tenths = self.value_tenths.saturating_sub(step).max(floor);
        }
        self.value_tenths
    }
}

/* ==========================================================================
5. TimePickerEngine（純整數時分秒選取與 0GC 格式化）
========================================================================== */

#[cfg(feature = "time_picker")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimePickerEngine {
    hour: u8,   // 0..=23
    minute: u8, // 0..=59
    second: u8, // 0..=59
    pub use_24h: bool,
    pub show_seconds: bool,
    pub minute_step: u8,
}

#[cfg(feature = "time_picker")]
impl TimePickerEngine {
    pub const fn new(hour: u8, minute: u8, second: u8, use_24h: bool) -> Result<Self, BricksError> {
        if hour > 23 || minute > 59 || second > 59 {
            return Err(BricksError::invalid("time_picker.invalid_time"));
        }
        Ok(Self {
            hour,
            minute,
            second,
            use_24h,
            show_seconds: false,
            minute_step: 1,
        })
    }

    pub const fn hour(&self) -> u8 {
        self.hour
    }

    pub const fn minute(&self) -> u8 {
        self.minute
    }

    pub const fn second(&self) -> u8 {
        self.second
    }

    pub const fn is_pm(&self) -> bool {
        self.hour >= 12
    }

    pub fn step_hour(&mut self, delta: i8) {
        let next = (i16::from(self.hour) + i16::from(delta)).rem_euclid(24);
        self.hour = next as u8;
    }

    pub fn step_minute(&mut self, delta_steps: i8) {
        let step = i16::from(self.minute_step.clamp(1, 30));
        let next = (i16::from(self.minute) + i16::from(delta_steps) * step).rem_euclid(60);
        self.minute = next as u8;
    }

    pub fn step_second(&mut self, delta: i8) {
        let next = (i16::from(self.second) + i16::from(delta)).rem_euclid(60);
        self.second = next as u8;
    }

    pub fn set_time(&mut self, hour: u8, minute: u8, second: u8) -> Result<(), BricksError> {
        if hour > 23 || minute > 59 || second > 59 {
            return Err(BricksError::invalid("time_picker.invalid_time"));
        }
        self.hour = hour;
        self.minute = minute;
        self.second = second;
        Ok(())
    }

    pub fn toggle_ampm(&mut self) {
        self.hour = (self.hour + 12) % 24;
    }

    /// 0GC 輸出 `"HH:MM"`、`"HH:MM:SS"` 或 `"HH:MM AM/PM"` 至固定緩衝區。
    pub fn format_into(&self, buf: &mut [u8; 11]) -> usize {
        let disp_h = if self.use_24h {
            self.hour
        } else {
            let h12 = self.hour % 12;
            if h12 == 0 { 12 } else { h12 }
        };
        buf[0] = b'0' + disp_h / 10;
        buf[1] = b'0' + disp_h % 10;
        buf[2] = b':';
        buf[3] = b'0' + self.minute / 10;
        buf[4] = b'0' + self.minute % 10;
        let mut pos = 5;
        if self.show_seconds {
            buf[pos] = b':';
            buf[pos + 1] = b'0' + self.second / 10;
            buf[pos + 2] = b'0' + self.second % 10;
            pos += 3;
        }
        if !self.use_24h {
            buf[pos] = b' ';
            buf[pos + 1] = if self.is_pm() { b'P' } else { b'A' };
            buf[pos + 2] = b'M';
            pos += 3;
        }
        pos
    }
}

/* ==========================================================================
6. RangeSliderEngine（雙滑塊非交錯區間滑桿，0GC）
========================================================================== */

#[cfg(feature = "range_slider")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeThumb {
    Start,
    End,
}

#[cfg(feature = "range_slider")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RangeSwap {
    Allow,
    #[default]
    Forbid,
}

#[cfg(feature = "range_slider")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeSliderEngine {
    min: i32,
    max: i32,
    step: i32,
    min_gap: i32,
    start: i32,
    end: i32,
    pub active_thumb: RangeThumb,
    pub rtl: bool,
    pub swap: RangeSwap,
    /// <summary>按住 Shift 時的鍵盤格數，零沿用單格。</summary>
    pub shift_step: u16,
    marks: &'static [i32],
}

#[cfg(feature = "range_slider")]
impl RangeSliderEngine {
    pub const fn new(
        min: i32,
        max: i32,
        step: i32,
        min_gap: i32,
        start: i32,
        end: i32,
    ) -> Result<Self, BricksError> {
        let span = (max as i64) - (min as i64);
        if span <= 0 || step <= 0 || min_gap < 0 || (min_gap as i64) > span {
            return Err(BricksError::invalid("range_slider.invalid_bounds"));
        }
        // 先放置下限，再以同一組合法格點裁切上限。即使初值不在格點也不產生非法間距。
        let mut state = Self {
            min,
            max,
            step,
            min_gap,
            start: min,
            end: max,
            active_thumb: RangeThumb::Start,
            rtl: false,
            swap: RangeSwap::Forbid,
            shift_step: 1,
            marks: &[],
        };
        state.start = state.constrain(RangeThumb::Start, start);
        state.end = state.constrain(RangeThumb::End, end);
        Ok(state)
    }

    /// <summary>計算滑塊可到達的實際邊界，最後一格可以比標準步距短。</summary>
    pub const fn limits(&self, thumb: RangeThumb) -> (i32, i32) {
        let min = self.min as i64;
        let step = self.step as i64;
        match thumb {
            RangeThumb::Start => {
                let top = self.end as i64 - self.min_gap as i64;
                // 可到達最大值時保留非整除的末格，其餘上界向下取整。
                let stop = if top == self.max as i64 {
                    self.max
                } else {
                    (min + (top - min) / step * step) as i32
                };
                let index = self.mark_index(top + 1);
                let last = if index == 0 || stop >= self.marks[index - 1] {
                    stop
                } else {
                    self.marks[index - 1]
                };
                (self.min, last)
            }
            RangeThumb::End => {
                let bottom = self.start as i64 + self.min_gap as i64;
                let lower = min + (bottom - min + step - 1) / step * step;
                let index = self.mark_index(bottom);
                let next = if index < self.marks.len() {
                    self.marks[index]
                } else {
                    self.max
                };
                let first = if lower > next as i64 {
                    next
                } else {
                    lower as i32
                };
                (first, self.max)
            }
        }
    }
    /// <summary>指標、鍵盤與初始化共用同一個裁切函式。</summary>
    const fn constrain(&self, thumb: RangeThumb, raw: i32) -> i32 {
        let (lo, hi) = self.limits(thumb);
        let snapped = self.snap(raw);
        if snapped < lo {
            lo
        } else if snapped > hi {
            hi
        } else {
            snapped
        }
    }
    /// <summary>讀屏和宿主取用正式步距。</summary>
    pub const fn step(&self) -> i32 {
        self.step
    }

    /// <summary>呼叫端可借用標記繪製刻度，不需再保存另一份順序。</summary>
    pub const fn marks(&self) -> &'static [i32] {
        self.marks
    }

    /// <summary>以同一組有效邊界計算兩個把手的位置，避免宿主另外保存一份可能過期的範圍。</summary>
    pub const fn bounds(&self) -> (i32, i32) {
        (self.min, self.max)
    }

    pub const fn range(&self) -> (i32, i32) {
        (self.start, self.end)
    }

    pub fn set_thumb(&mut self, thumb: RangeThumb, raw_value: i32) -> (i32, i32) {
        self.active_thumb = thumb;
        if self.swap == RangeSwap::Allow {
            let next = self.snap(raw_value);
            // 新的另一端仍在原格點。交越後也必須滿足間距，否則停在原側合法邊界。
            let gap = i64::from(self.min_gap);
            if thumb == RangeThumb::Start
                && next > self.end
                && i64::from(next) - i64::from(self.end) >= gap
            {
                self.active_thumb = RangeThumb::End;
                self.start = self.end;
                self.end = next;
                return self.range();
            }
            if thumb == RangeThumb::End
                && next < self.start
                && i64::from(self.start) - i64::from(next) >= gap
            {
                self.active_thumb = RangeThumb::Start;
                self.end = self.start;
                self.start = next;
                return self.range();
            }
        }
        let snapped = self.constrain(thumb, raw_value);
        match thumb {
            RangeThumb::Start => {
                self.start = snapped;
            }
            RangeThumb::End => {
                self.end = snapped;
            }
        }
        (self.start, self.end)
    }

    /// <summary>使用排序的靜態標記。不複製切片也不分配記憶體，與格點相同的標記不重複計步。</summary>
    pub fn with_marks(mut self, marks: &'static [i32]) -> Result<Self, BricksError> {
        if marks.windows(2).any(|w| w[0] >= w[1])
            || marks.iter().any(|v| !(self.min..=self.max).contains(v))
        {
            return Err(BricksError::invalid("range_slider.invalid_marks"));
        }
        self.marks = marks;
        let (start, end) = self.range();
        self.end = self.max;
        self.start = self.constrain(RangeThumb::Start, start);
        self.end = self.constrain(RangeThumb::End, end);
        Ok(self)
    }

    /// <summary>尋找首個不小於目標的標記。保留常數建構和邊界查詢能力。</summary>
    const fn mark_index(&self, value: i64) -> usize {
        let (mut a, mut b) = (0, self.marks.len());
        while a < b {
            let mid = a + (b - a) / 2;
            if (self.marks[mid] as i64) < value {
                a = mid + 1;
            } else {
                b = mid;
            }
        }
        a
    }

    /// <summary>先裁切再取最近步階，只需比較插入點兩側的標記。等距時標記優先。</summary>
    pub const fn snap(&self, raw: i32) -> i32 {
        let value = if raw < self.min {
            self.min
        } else if raw > self.max {
            self.max
        } else {
            raw
        };
        let mut best = crate::snap_slider_value(self.min, self.max, self.step, value);
        let i = self.mark_index(value as i64);
        let mut j = i.saturating_sub(1);
        while j <= i && j < self.marks.len() {
            let m = self.marks[j];
            if value.abs_diff(m) <= value.abs_diff(best) {
                best = m;
            }
            j += 1;
        }
        best
    }

    /// <summary>逐段合併兩種格點，消耗與標記數成正比，與跨度和步數無關。</summary>
    fn marked_step(&self, cur: i32, delta: i64) -> i32 {
        let min = i64::from(self.min);
        let step = i64::from(self.step);
        let span = i64::from(self.max) - min;
        let extra = || {
            self.marks
                .iter()
                .copied()
                .filter(|&v| v != self.max && (i64::from(v) - min) % step != 0)
        };
        let mut rank = (i64::from(cur) - min) / step
            + i64::from(cur == self.max && span % step != 0)
            + extra().take_while(|&v| v <= cur).count() as i64
            + delta;
        if rank <= 0 {
            return self.min;
        }
        for mark in extra() {
            let slot = (i64::from(mark) - min) / step + 1;
            if rank == slot {
                return mark;
            }
            if rank < slot {
                break;
            }
            rank -= 1;
        }
        (min + rank.saturating_mul(step).min(span)) as i32
    }

    pub fn step_active(&mut self, delta_steps: i32) -> (i32, i32) {
        // 反向讀取最小整數時也要守住飽和邊界。
        let delta = if self.rtl {
            -i64::from(delta_steps)
        } else {
            i64::from(delta_steps)
        };
        let cur = match self.active_thumb {
            RangeThumb::Start => self.start,
            RangeThumb::End => self.end,
        };
        if !self.marks.is_empty() {
            return self.set_thumb(self.active_thumb, self.marked_step(cur, delta));
        }
        let min = i64::from(self.min);
        let step = i64::from(self.step);
        let span = i64::from(self.max) - min;
        // 將末格也編號，再以索引前進或後退，避免 0、3、6、9、10 從 10 倒退時漏掉 9。
        let index = (i64::from(cur) - min + step - 1) / step;
        let next = (index + delta).clamp(0, (span + step - 1) / step);
        let raw = min + (next * step).min(span);
        self.set_thumb(self.active_thumb, raw as i32)
    }
}

/* ==========================================================================
7. TransferEngine（雙欄穿梭框 0GC 引擎）
========================================================================== */

#[cfg(feature = "transfer")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferPane {
    Source,
    Target,
}

#[cfg(feature = "transfer")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TransferItem {
    id: u64,
    pane: TransferPane,
    checked: bool,
    disabled: bool,
    alive: bool,
}

#[cfg(feature = "transfer")]
impl TransferItem {
    const EMPTY: Self = Self {
        id: 0,
        pane: TransferPane::Source,
        checked: false,
        disabled: false,
        alive: false,
    };
}

#[cfg(feature = "transfer")]
#[derive(Clone, Debug)]
pub struct TransferEngine<const MAX_ITEMS: usize> {
    items: [TransferItem; MAX_ITEMS],
    len: usize,
}

#[cfg(feature = "transfer")]
impl<const MAX_ITEMS: usize> Default for TransferEngine<MAX_ITEMS> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "transfer")]
impl<const MAX_ITEMS: usize> TransferEngine<MAX_ITEMS> {
    pub const fn new() -> Self {
        Self {
            items: [TransferItem::EMPTY; MAX_ITEMS],
            len: 0,
        }
    }

    pub fn add_item(
        &mut self,
        id: u64,
        pane: TransferPane,
        disabled: bool,
    ) -> Result<(), BricksError> {
        if self.len >= MAX_ITEMS {
            return Err(BricksError::quota("transfer.capacity_full"));
        }
        if self.items[..self.len].iter().any(|i| i.alive && i.id == id) {
            return Err(BricksError::invalid("transfer.duplicate_id"));
        }
        self.items[self.len] = TransferItem {
            id,
            pane,
            checked: false,
            disabled,
            alive: true,
        };
        self.len += 1;
        Ok(())
    }

    pub fn count_in(&self, pane: TransferPane) -> usize {
        self.items[..self.len]
            .iter()
            .filter(|i| i.alive && i.pane == pane)
            .count()
    }

    /// 0GC 查詢單一項目目前所屬面板、勾選態與停用態（供宿主渲染）。
    pub fn item_state(&self, id: u64) -> Option<(TransferPane, bool, bool)> {
        self.items[..self.len]
            .iter()
            .find(|i| i.alive && i.id == id)
            .map(|i| (i.pane, i.checked, i.disabled))
    }

    /// 0GC 收集指定面板內全部活躍項目 ID 寫入呼叫端緩衝區（供宿主渲染雙欄清單）。
    pub fn collect_pane_ids(&self, pane: TransferPane, out: &mut [u64]) -> usize {
        let mut n = 0;
        for item in &self.items[..self.len] {
            if item.alive && item.pane == pane && n < out.len() {
                out[n] = item.id;
                n += 1;
            }
        }
        n
    }

    /// 移除指定項目並緊縮槽位。
    pub fn remove_item(&mut self, id: u64) -> bool {
        let Some(pos) = self.items[..self.len]
            .iter()
            .position(|i| i.alive && i.id == id)
        else {
            return false;
        };
        for i in pos..self.len.saturating_sub(1) {
            self.items[i] = self.items[i + 1];
        }
        self.len = self.len.saturating_sub(1);
        self.items[self.len] = TransferItem::EMPTY;
        true
    }

    pub fn toggle_check(&mut self, id: u64) -> Result<bool, BricksError> {
        let item = self.items[..self.len]
            .iter_mut()
            .find(|i| i.alive && i.id == id)
            .ok_or_else(|| BricksError::stale("transfer.unknown_id"))?;
        if item.disabled {
            return Err(BricksError::invalid("transfer.item_disabled"));
        }
        item.checked = !item.checked;
        Ok(item.checked)
    }

    pub fn select_all_in(&mut self, pane: TransferPane, checked: bool) {
        for item in &mut self.items[..self.len] {
            if item.alive && item.pane == pane && !item.disabled {
                item.checked = checked;
            }
        }
    }

    /// 將來源面板中已勾選（且未停用）的項目原子移至目標面板並清除勾選。
    pub fn move_checked(&mut self, from: TransferPane, to: TransferPane) -> usize {
        if from == to {
            return 0;
        }
        let mut moved = 0usize;
        for item in &mut self.items[..self.len] {
            if item.alive && item.pane == from && item.checked && !item.disabled {
                item.pane = to;
                item.checked = false;
                moved += 1;
            }
        }
        moved
    }
}

/* ==========================================================================
8. TagInputEngine（動態標籤輸入、雜湊去重與退格刪除，0GC）
========================================================================== */

#[cfg(feature = "tag_input")]
#[derive(Clone, Debug)]
pub struct TagInputEngine<const MAX_TAGS: usize> {
    hashes: [u64; MAX_TAGS],
    len: usize,
    pub allow_duplicates: bool,
    pub disabled: bool,
}

#[cfg(feature = "tag_input")]
impl<const MAX_TAGS: usize> Default for TagInputEngine<MAX_TAGS> {
    fn default() -> Self {
        Self::new(false)
    }
}

#[cfg(feature = "tag_input")]
impl<const MAX_TAGS: usize> TagInputEngine<MAX_TAGS> {
    pub const fn new(allow_duplicates: bool) -> Self {
        Self {
            hashes: [0; MAX_TAGS],
            len: 0,
            allow_duplicates,
            disabled: false,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// 0GC 檢查指定標籤是否已存在（大小寫不敏感）。
    pub fn contains_tag(&self, raw: &str) -> bool {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return false;
        }
        let hash = fnv1a_casefold(trimmed);
        self.hashes[..self.len].contains(&hash)
    }

    /// 0GC 取得指定位置標籤雜湊指紋。
    pub fn hash_at(&self, index: usize) -> Option<u64> {
        if index < self.len {
            Some(self.hashes[index])
        } else {
            None
        }
    }

    /// 以穩定 FNV-1a 64-bit 雜湊新增標籤（完全 0GC，拒絕空字串與重複鍵）。
    pub fn add_tag(&mut self, raw: &str) -> Result<usize, BricksError> {
        if self.disabled {
            return Err(BricksError::invalid("tag_input.disabled"));
        }
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(BricksError::invalid("tag_input.empty"));
        }
        if self.len >= MAX_TAGS {
            return Err(BricksError::quota("tag_input.capacity_full"));
        }
        let hash = fnv1a_casefold(trimmed);
        if !self.allow_duplicates && self.hashes[..self.len].contains(&hash) {
            return Err(BricksError::invalid("tag_input.duplicate"));
        }
        let idx = self.len;
        self.hashes[idx] = hash;
        self.len += 1;
        Ok(idx)
    }

    pub fn remove_at(&mut self, index: usize) -> Result<(), BricksError> {
        if self.disabled {
            return Err(BricksError::invalid("tag_input.disabled"));
        }
        if index >= self.len {
            return Err(BricksError::stale("tag_input.index_oob"));
        }
        for i in index..self.len.saturating_sub(1) {
            self.hashes[i] = self.hashes[i + 1];
        }
        self.len = self.len.saturating_sub(1);
        Ok(())
    }

    /// 當文字輸入框為空時按下 Backspace，刪除最後一個標籤。
    pub fn backspace_on_empty(&mut self) -> bool {
        if self.disabled || self.len == 0 {
            return false;
        }
        self.len -= 1;
        true
    }
}

#[cfg(feature = "tag_input")]
fn fnv1a_casefold(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= u64::from(b.to_ascii_lowercase());
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}
