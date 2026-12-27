//! input-otp 風格驗證碼單一來源槽位引擎（0GC、貼上淨化、自動推進與完成事件）。
//!
//! 參考 `guilhermerodz/input-otp` 核心行為：
//! - 單一固定陣列儲存 1..=MAX_SLOTS 個 ASCII 驗證碼槽位（完全零堆積配置）。
//! - 自動依模式（數字／英數／十六進位）過濾非法字元，貼上時自動清除空白與連字號並順向填入。
//! - 完整支援 Backspace（當前格有值先清當前格，否則退一格並清除）、Delete 與左右方向鍵。

use bricks_tokens::BricksError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OtpPattern {
    Numeric,
    Alphanumeric,
    Hex,
}

impl OtpPattern {
    pub const fn matches(self, b: u8) -> bool {
        match self {
            Self::Numeric => b.is_ascii_digit(),
            Self::Alphanumeric => b.is_ascii_alphanumeric(),
            Self::Hex => b.is_ascii_hexdigit(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtpEvent {
    pub accepted: bool,
    pub completed: bool,
    pub active_slot: usize,
}

/// <summary>固定容量、Copy 友善之 0GC OTP 驗證碼狀態機。</summary>
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct OtpEngine<const MAX_SLOTS: usize> {
    slots: [u8; MAX_SLOTS],
    slot_count: usize,
    active_slot: usize,
    pub pattern: OtpPattern,
    pub disabled: bool,
}

impl<const N: usize> core::fmt::Debug for OtpEngine<N> {
    /// <summary>避免宿主列印輸入模型時將槽位內容寫入診斷紀錄。</summary>
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("OtpEngine(..)")
    }
}

impl<const MAX_SLOTS: usize> OtpEngine<MAX_SLOTS> {
    pub const fn new(slot_count: usize, pattern: OtpPattern) -> Result<Self, BricksError> {
        if slot_count == 0 || slot_count > MAX_SLOTS {
            return Err(BricksError::invalid("otp.invalid_slot_count"));
        }
        Ok(Self {
            slots: [0; MAX_SLOTS],
            slot_count,
            active_slot: 0,
            pattern,
            disabled: false,
        })
    }

    pub const fn slot_count(&self) -> usize {
        self.slot_count
    }

    pub const fn active_slot(&self) -> usize {
        self.active_slot
    }

    pub fn slot_char(&self, index: usize) -> Option<char> {
        if index < self.slot_count && self.slots[index] != 0 {
            Some(self.slots[index] as char)
        } else {
            None
        }
    }

    pub fn filled_count(&self) -> usize {
        self.slots[..self.slot_count]
            .iter()
            .filter(|&&b| b != 0)
            .count()
    }

    pub fn is_complete(&self) -> bool {
        self.filled_count() == self.slot_count
    }

    /// 將目前填寫的驗證碼寫入呼叫端緩衝區（空槽以 `b'_'` 或跳過，本方法僅寫入已填 ASCII）。
    pub fn write_filled(&self, out: &mut [u8]) -> usize {
        let mut n = 0;
        for &b in &self.slots[..self.slot_count] {
            if b != 0 && n < out.len() {
                out[n] = b;
                n += 1;
            }
        }
        n
    }

    /// 將全部槽位按原位置寫入緩衝區，空槽以 `placeholder`（如 `b'_'`）填補以保留缺口位置。
    pub fn write_masked(&self, placeholder: u8, out: &mut [u8]) -> usize {
        let count = self.slot_count.min(out.len());
        for i in 0..count {
            let b = self.slots[i];
            out[i] = if b == 0 { placeholder } else { b };
        }
        count
    }

    /// 聚焦至指定槽位（自動約束至合法範圍）。
    pub fn focus_slot(&mut self, index: usize) -> usize {
        if self.slot_count > 0 {
            self.active_slot = index.min(self.slot_count - 1);
        }
        self.active_slot
    }

    pub fn move_left(&mut self) -> usize {
        self.active_slot = self.active_slot.saturating_sub(1);
        self.active_slot
    }

    pub fn move_right(&mut self) -> usize {
        if self.active_slot + 1 < self.slot_count {
            self.active_slot += 1;
        }
        self.active_slot
    }

    /// 輸入單一字元：若符合規則寫入當前槽並前進一格，當全部填滿時回報 `completed = true`。
    pub fn input_char(&mut self, ch: char) -> OtpEvent {
        if self.disabled || !ch.is_ascii() {
            return OtpEvent {
                accepted: false,
                completed: false,
                active_slot: self.active_slot,
            };
        }
        let b = (ch as u8).to_ascii_uppercase();
        if !self.pattern.matches(b) {
            return OtpEvent {
                accepted: false,
                completed: false,
                active_slot: self.active_slot,
            };
        }
        let prev = self.slots[self.active_slot];
        let was_complete = self.is_complete();
        self.slots[self.active_slot] = b;
        if self.active_slot + 1 < self.slot_count {
            self.active_slot += 1;
        }
        let now_complete = self.is_complete();
        OtpEvent {
            accepted: true,
            completed: now_complete && (!was_complete || prev != b),
            active_slot: self.active_slot,
        }
    }

    /// 貼上字串（如 `"739-205"` 或 `" 73 920 "`）：若有效字元數達完整長度自動自首槽覆寫，否則自當前槽順向填入。
    pub fn paste(&mut self, text: &str) -> OtpEvent {
        if self.disabled {
            return OtpEvent {
                accepted: false,
                completed: false,
                active_slot: self.active_slot,
            };
        }
        let valid_count = text
            .chars()
            .filter(|ch| ch.is_ascii() && self.pattern.matches((*ch as u8).to_ascii_uppercase()))
            .take(self.slot_count)
            .count();
        let was_complete = self.is_complete();
        let mut cursor = if valid_count >= self.slot_count {
            0
        } else {
            self.active_slot
        };
        let mut accepted_any = false;
        let mut changed = false;
        for ch in text.chars() {
            if cursor >= self.slot_count {
                break;
            }
            if !ch.is_ascii() {
                continue;
            }
            let b = (ch as u8).to_ascii_uppercase();
            if self.pattern.matches(b) {
                if self.slots[cursor] != b {
                    changed = true;
                }
                self.slots[cursor] = b;
                cursor += 1;
                accepted_any = true;
            }
        }
        if accepted_any {
            self.active_slot = cursor.min(self.slot_count - 1);
        }
        let now_complete = self.is_complete();
        OtpEvent {
            accepted: accepted_any,
            completed: now_complete && (!was_complete || changed),
            active_slot: self.active_slot,
        }
    }

    /// Backspace：若當前槽非空先清除當前槽；否則後退一槽並清除該槽。
    pub fn backspace(&mut self) -> bool {
        if self.disabled {
            return false;
        }
        if self.slots[self.active_slot] != 0 {
            self.slots[self.active_slot] = 0;
            return true;
        }
        if self.active_slot > 0 {
            self.active_slot -= 1;
            self.slots[self.active_slot] = 0;
            return true;
        }
        false
    }

    /// Delete：僅清除當前槽不移動游標。
    pub fn delete(&mut self) -> bool {
        if self.disabled || self.slots[self.active_slot] == 0 {
            return false;
        }
        self.slots[self.active_slot] = 0;
        true
    }

    pub fn clear(&mut self) {
        for slot in &mut self.slots[..self.slot_count] {
            *slot = 0;
        }
        self.active_slot = 0;
    }
}
