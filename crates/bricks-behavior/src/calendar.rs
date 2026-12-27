//! 零依賴、零浮點、0GC 格里曆日期與區間選擇狀態機（AntD DatePicker、Element Plus、
//! Naive UI、Arco、TDesign、Vuetify、MUI X DatePickers、Vant、AntD Mobile）。
//!
//! - 採用純整數 Howard Hinnant 曆法演算法，無任何系統時區或浮點誤差。
//! - 固定 42 格（6×7）月曆網格輸出，完全零堆積配置。
//! - 支援單日與區間選取（自動排序起迄日、懸停預覽）、最小／最大邊界與完整鍵盤網格導覽。

use bricks_tokens::BricksError;

/// <summary>純整數公曆日期，所有運算皆為確定性 O(1) 整數運算。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CivilDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl CivilDate {
    pub const fn new(year: i32, month: u8, day: u8) -> Result<Self, BricksError> {
        if year < 1 || year > 9999 || month < 1 || month > 12 {
            return Err(BricksError::invalid("calendar.invalid_date"));
        }
        let dim = days_in_month(year, month);
        if day < 1 || day > dim {
            return Err(BricksError::invalid("calendar.invalid_day"));
        }
        Ok(Self { year, month, day })
    }

    /// 轉換為自 1970-01-01 起算之有號天數（Howard Hinnant 演算法）。
    pub const fn to_epoch_days(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = (y - era * 400) as u64;
        let m = self.month as u64;
        let d = self.day as u64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe as i64 - 719_468
    }

    /// 自 1970-01-01 有號天數還原公曆日期。
    pub const fn from_epoch_days(z: i64) -> Self {
        let z = z + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
        Self {
            year,
            month: m as u8,
            day: d as u8,
        }
    }

    /// 星期幾：`0 = Sunday ..= 6 = Saturday`。
    pub const fn weekday_sun0(self) -> u8 {
        let d = self.to_epoch_days();
        // 1970-01-01 為星期四 (4)
        ((d + 4).rem_euclid(7)) as u8
    }

    /// 最小與最大支援公曆日期（0001-01-01 ..= 9999-12-31）。
    pub const MIN: Self = Self {
        year: 1,
        month: 1,
        day: 1,
    };
    pub const MAX: Self = Self {
        year: 9999,
        month: 12,
        day: 31,
    };

    pub const fn add_days(self, delta: i64) -> Self {
        let min_ep = Self::MIN.to_epoch_days();
        let max_ep = Self::MAX.to_epoch_days();
        let next = self.to_epoch_days().saturating_add(delta);
        let clamped = if next < min_ep {
            min_ep
        } else if next > max_ep {
            max_ep
        } else {
            next
        };
        Self::from_epoch_days(clamped)
    }

    pub const fn add_months(self, delta: i32) -> Self {
        let total_months = (self.year as i64) * 12 + (self.month as i64 - 1) + (delta as i64);
        let min_months = 12i64; // 0001-01
        let max_months = 9999i64 * 12 + 11; // 9999-12
        let clamped = if total_months < min_months {
            min_months
        } else if total_months > max_months {
            max_months
        } else {
            total_months
        };
        let year = clamped.div_euclid(12) as i32;
        let month = (clamped.rem_euclid(12) + 1) as u8;
        let max_day = days_in_month(year, month);
        let day = if self.day > max_day {
            max_day
        } else {
            self.day
        };
        Self { year, month, day }
    }
}

pub const fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarMode {
    Single,
    Range,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarNavKey {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarCell {
    pub date: CivilDate,
    pub in_current_month: bool,
    pub is_today: bool,
    pub disabled: bool,
    pub focused: bool,
    pub selected: bool,
    pub in_range: bool,
    pub range_start: bool,
    pub range_end: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarEngine {
    pub mode: CalendarMode,
    pub focused: CivilDate,
    pub today: Option<CivilDate>,
    pub view_year: i32,
    pub view_month: u8,
    pub first_day_of_week: u8, // 0=Sun, 1=Mon
    pub min_date: Option<CivilDate>,
    pub max_date: Option<CivilDate>,
    pub min_range_days: Option<u32>,
    pub max_range_days: Option<u32>,
    pub exclude_disabled_in_range: bool,
    pub disabled_weekday_mask: u8, // bit 0 = Sun .. bit 6 = Sat
    pub selected_start: Option<CivilDate>,
    pub selected_end: Option<CivilDate>,
    pub hover_date: Option<CivilDate>,
    pub rtl: bool,
}

impl CalendarEngine {
    pub const fn new(mode: CalendarMode, initial_focus: CivilDate) -> Self {
        Self {
            mode,
            focused: initial_focus,
            today: None,
            view_year: initial_focus.year,
            view_month: initial_focus.month,
            first_day_of_week: 1, // 預設週一起始（符合 ISO / 中文與歐洲操作習慣）
            min_date: None,
            max_date: None,
            min_range_days: None,
            max_range_days: None,
            exclude_disabled_in_range: false,
            disabled_weekday_mask: 0,
            selected_start: None,
            selected_end: None,
            hover_date: None,
            rtl: false,
        }
    }

    /// 計算已選區間之晚數（`end - start` 天，單日模式或未選訖日回傳 `None`）。
    pub const fn selected_nights(&self) -> Option<u32> {
        if matches!(self.mode, CalendarMode::Single) {
            return None;
        }
        match (self.selected_start, self.selected_end) {
            (Some(s), Some(e)) => {
                let diff = e.to_epoch_days() - s.to_epoch_days();
                if diff > 0 { Some(diff as u32) } else { Some(0) }
            }
            _ => None,
        }
    }

    /// 切換檢視月份至上一個月（不更動已選日期）。
    pub fn prev_month(&mut self) {
        let cur = CivilDate {
            year: self.view_year,
            month: self.view_month,
            day: 1,
        }
        .add_months(-1);
        self.view_year = cur.year;
        self.view_month = cur.month;
    }

    /// 切換檢視月份至下一個月（不更動已選日期）。
    pub fn next_month(&mut self) {
        let cur = CivilDate {
            year: self.view_year,
            month: self.view_month,
            day: 1,
        }
        .add_months(1);
        self.view_year = cur.year;
        self.view_month = cur.month;
    }

    /// 跳轉檢視月份至指定年月。
    pub fn goto_month(&mut self, year: i32, month: u8) -> Result<(), BricksError> {
        let _ = CivilDate::new(year, month, 1)?;
        self.view_year = year;
        self.view_month = month;
        Ok(())
    }

    /// <summary>先檢查外部傳入的日期。公曆範圍以外的補位格一律不可選。</summary>
    pub const fn is_disabled(&self, date: CivilDate) -> bool {
        if CivilDate::new(date.year, date.month, date.day).is_err() {
            return true;
        }
        if matches!(self.min_date, Some(min) if date.to_epoch_days() < min.to_epoch_days()) {
            return true;
        }
        if matches!(self.max_date, Some(max) if date.to_epoch_days() > max.to_epoch_days()) {
            return true;
        }
        let bit = 1u8 << date.weekday_sun0();
        (self.disabled_weekday_mask & bit) != 0
    }

    /// 選取日期：單日模式直接設值；區間模式先完成全部驗證再原子更新狀態（O(1) 檢查停用星期，不掃描 365 萬日）。
    pub fn select(&mut self, date: CivilDate) -> Result<(), BricksError> {
        if self.is_disabled(date) {
            return Err(BricksError::invalid("calendar.date_disabled"));
        }
        match self.mode {
            CalendarMode::Single => {
                self.focused = date;
                self.view_year = date.year;
                self.view_month = date.month;
                self.selected_start = Some(date);
                self.selected_end = Some(date);
            }
            CalendarMode::Range => match (self.selected_start, self.selected_end) {
                (Some(s), None) if !self.is_disabled(s) => {
                    let (lo, hi) = if date < s { (date, s) } else { (s, date) };
                    let span_days = (hi.to_epoch_days() - lo.to_epoch_days()) as u32;
                    if self.min_range_days.is_some_and(|limit| span_days < limit) {
                        return Err(BricksError::invalid("calendar.range_too_short"));
                    }
                    if self.max_range_days.is_some_and(|limit| span_days > limit) {
                        return Err(BricksError::invalid("calendar.range_too_long"));
                    }
                    if self.exclude_disabled_in_range && self.disabled_weekday_mask != 0 {
                        // 區間內含任意 7 天必涵蓋所有星期，至多檢查 7 日即 O(1) 確定結果
                        let start_ep = lo.to_epoch_days();
                        let check_len = (span_days as i64 + 1).min(7);
                        let mut offset = 0i64;
                        while offset < check_len {
                            let wd = ((start_ep + offset + 4).rem_euclid(7)) as u8;
                            if (self.disabled_weekday_mask & (1u8 << wd)) != 0 {
                                return Err(BricksError::invalid(
                                    "calendar.range_crosses_disabled",
                                ));
                            }
                            offset += 1;
                        }
                    }
                    self.focused = date;
                    self.view_year = date.year;
                    self.view_month = date.month;
                    self.selected_start = Some(lo);
                    self.selected_end = Some(hi);
                }
                _ => {
                    self.focused = date;
                    self.view_year = date.year;
                    self.view_month = date.month;
                    self.selected_start = Some(date);
                    self.selected_end = None;
                }
            },
        }
        Ok(())
    }

    /// 鍵盤網格導覽（RTL 自動鏡射 Left/Right），跳過越界日期。
    pub fn handle_key(&mut self, key: CalendarNavKey) -> CivilDate {
        let effective = if self.rtl {
            match key {
                CalendarNavKey::Left => CalendarNavKey::Right,
                CalendarNavKey::Right => CalendarNavKey::Left,
                other => other,
            }
        } else {
            key
        };
        let candidate = match effective {
            CalendarNavKey::Left => self.focused.add_days(-1),
            CalendarNavKey::Right => self.focused.add_days(1),
            CalendarNavKey::Up => self.focused.add_days(-7),
            CalendarNavKey::Down => self.focused.add_days(7),
            CalendarNavKey::Home => {
                let offset = (self.focused.weekday_sun0() as i64 - self.first_day_of_week as i64)
                    .rem_euclid(7);
                self.focused.add_days(-offset)
            }
            CalendarNavKey::End => {
                let offset = (self.focused.weekday_sun0() as i64 - self.first_day_of_week as i64)
                    .rem_euclid(7);
                self.focused.add_days(6 - offset)
            }
            CalendarNavKey::PageUp => return self.shift_months(-1),
            CalendarNavKey::PageDown => return self.shift_months(1),
        };
        let forward = matches!(
            effective,
            CalendarNavKey::Right | CalendarNavKey::Down | CalendarNavKey::Home
        );
        self.focus_near(candidate, forward).unwrap_or(self.focused)
    }

    /// <summary>跨月或跨年優先保留原日數。月底停用時先在目標月份內回查，避免略過整個月。</summary>
    pub fn shift_months(&mut self, delta: i32) -> CivilDate {
        let target = self.clamp_bounds(self.focused.add_months(delta));
        let mut preview = *self;
        let first = CivilDate { day: 1, ..target };
        let last = CivilDate {
            day: days_in_month(target.year, target.month),
            ..target
        };
        preview.min_date = Some(self.min_date.map_or(first, |min| min.max(first)));
        preview.max_date = Some(self.max_date.map_or(last, |max| max.min(last)));
        let next = preview.focus_near(target, delta >= 0).unwrap_or(target);
        self.focus_near(next, delta >= 0).unwrap_or(self.focused)
    }

    /// <summary>換月、年度跳轉及變更禁選條件時共用。無可選日則保持原狀，讓呼叫端決定如何提示。</summary>
    pub fn focus_near(&mut self, target: CivilDate, forward: bool) -> Option<CivilDate> {
        CivilDate::new(target.year, target.month, target.day).ok()?;
        let origin = self.clamp_bounds(target);
        let step = if forward { 1 } else { -1 };
        // 停用星期每七天循環。優先沿導覽方向前進，遇到邊界才反查，最多各六步。
        for direction in [step, -step] {
            for offset in 0..7 {
                let date = origin.add_days(direction * offset);
                if !self.is_disabled(date) {
                    self.focused = date;
                    self.view_year = date.year;
                    self.view_month = date.month;
                    self.hover_date = None;
                    return Some(date);
                }
            }
        }
        None
    }

    fn clamp_bounds(&self, mut d: CivilDate) -> CivilDate {
        if let Some(min) = self.min_date.filter(|&limit| d < limit) {
            d = min;
        }
        if let Some(max) = self.max_date.filter(|&limit| d > limit) {
            d = max;
        }
        d
    }

    /// 生成固定 42 格（6 週 × 7 日）月曆視圖，完全零堆積配置（0GC）。
    pub fn build_month_grid(&self) -> [CalendarCell; 42] {
        let first = CivilDate {
            year: self.view_year,
            month: self.view_month,
            day: 1,
        };
        let lead = (first.weekday_sun0() as i64 - self.first_day_of_week as i64).rem_euclid(7);
        // 計算有效顯示區間（包含選取中懸停預覽）
        let (eff_start, eff_end) = match (self.selected_start, self.selected_end, self.hover_date) {
            (Some(s), Some(e), _) => (Some(s), Some(e)),
            (Some(s), None, Some(h)) if self.mode == CalendarMode::Range => {
                if h < s {
                    (Some(h), Some(s))
                } else {
                    (Some(s), Some(h))
                }
            }
            (Some(s), None, None) => (Some(s), None),
            _ => (None, None),
        };

        let grid_start_epoch = first.to_epoch_days() - lead;
        let min_epoch = self.min_date.map(CivilDate::to_epoch_days);
        let max_epoch = self.max_date.map(CivilDate::to_epoch_days);
        let eff_start_epoch = eff_start.map(CivilDate::to_epoch_days);
        let eff_end_epoch = eff_end.map(CivilDate::to_epoch_days);
        let confirmed_start_epoch = self.selected_start.map(CivilDate::to_epoch_days);
        let confirmed_end_epoch = self.selected_end.map(CivilDate::to_epoch_days);
        let focused_epoch = self.focused.to_epoch_days();
        let today_epoch = self.today.map(CivilDate::to_epoch_days);

        let mut cells = [CalendarCell {
            date: first,
            in_current_month: false,
            is_today: false,
            disabled: false,
            focused: false,
            selected: false,
            in_range: false,
            range_start: false,
            range_end: false,
        }; 42];

        for (i, cell) in cells.iter_mut().enumerate() {
            let epoch = grid_start_epoch + i as i64;
            let d = CivilDate::from_epoch_days(epoch);
            let weekday = ((epoch + 4).rem_euclid(7)) as u8;
            let disabled = d.year < 1
                || d.year > 9999
                || min_epoch.is_some_and(|m| epoch < m)
                || max_epoch.is_some_and(|m| epoch > m)
                || (self.disabled_weekday_mask & (1u8 << weekday)) != 0;
            let range_start = eff_start_epoch == Some(epoch);
            let range_end = eff_end_epoch == Some(epoch);
            let in_range = self.mode == CalendarMode::Range
                && matches!((eff_start_epoch, eff_end_epoch), (Some(s), Some(e)) if epoch >= s && epoch <= e);
            let selected =
                confirmed_start_epoch == Some(epoch) || confirmed_end_epoch == Some(epoch);
            *cell = CalendarCell {
                date: d,
                in_current_month: d.year == self.view_year && d.month == self.view_month,
                is_today: today_epoch == Some(epoch),
                disabled,
                focused: epoch == focused_epoch,
                selected,
                in_range,
                range_start,
                range_end,
            };
        }
        cells
    }
}
