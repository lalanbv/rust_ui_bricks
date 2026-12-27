//! number-flow 風格 0GC 滾動數字動畫與定點千分位格式化引擎。
//!
//! 參考 `barvian/number-flow` 核心設計：
//! - 採用純整數縮放定點數（`i64` + `decimals: u8`），杜絕浮點誤差與堆疊分配。
//! - 支援中途中斷與平滑重新定位目標（`set_target` 無跳變銜接），`reduced_motion = true` 即時到位。
//! - 產出逐字元滾輪描述（`DigitRollSlot`：方向 `Up`/`Down` 與進度千分比），並支援 0GC 堆疊千分位字串格式化。

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NumberTrend {
    Up,
    Down,
    Neutral,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DigitRollSlot {
    pub from_char: u8,
    pub to_char: u8,
    pub trend: NumberTrend,
    pub progress_permille: u16,
    pub is_digit: bool,
}

impl DigitRollSlot {
    pub const EMPTY: Self = Self {
        from_char: b'0',
        to_char: b'0',
        trend: NumberTrend::Neutral,
        progress_permille: 1000,
        is_digit: true,
    };
}

/// <summary>純整數、可中斷、0GC 之滾動數字狀態機。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberFlowEngine {
    start_scaled: i64,
    current_scaled: i64,
    target_scaled: i64,
    decimals: u8,
    duration_ms: u32,
    elapsed_ms: u32,
    trend: NumberTrend,
    animating: bool,
}

impl NumberFlowEngine {
    pub const fn new(initial_scaled: i64, decimals: u8) -> Self {
        let clamped_dec = if decimals > 6 { 6 } else { decimals };
        Self {
            start_scaled: initial_scaled,
            current_scaled: initial_scaled,
            target_scaled: initial_scaled,
            decimals: clamped_dec,
            duration_ms: 0,
            elapsed_ms: 0,
            trend: NumberTrend::Neutral,
            animating: false,
        }
    }

    pub const fn current_scaled(&self) -> i64 {
        self.current_scaled
    }

    pub const fn target_scaled(&self) -> i64 {
        self.target_scaled
    }

    pub const fn decimals(&self) -> u8 {
        self.decimals
    }

    pub const fn trend(&self) -> NumberTrend {
        self.trend
    }

    pub const fn is_animating(&self) -> bool {
        self.animating
    }

    /// 取得目前緩動進度（0..=1000 千分比，使用純整數三次緩出 `1 - (1 - t)^3`）。
    pub const fn eased_permille(&self) -> u16 {
        if !self.animating || self.duration_ms == 0 {
            return 1000;
        }
        let t = if self.elapsed_ms >= self.duration_ms {
            1000u64
        } else {
            (self.elapsed_ms as u64 * 1000) / self.duration_ms as u64
        };
        let inv = 1000u64 - t;
        let inv_cubed = (inv * inv * inv) / 1_000_000;
        (1000u64 - inv_cubed) as u16
    }

    /// 設定新目標數值：支援中途中斷無縫銜接；`reduced_motion = true` 或 `duration_ms == 0` 時立即完成。
    pub fn set_target(&mut self, target_scaled: i64, duration_ms: u32, reduced_motion: bool) {
        self.trend = if target_scaled > self.current_scaled {
            NumberTrend::Up
        } else if target_scaled < self.current_scaled {
            NumberTrend::Down
        } else {
            NumberTrend::Neutral
        };
        if reduced_motion || duration_ms == 0 || target_scaled == self.current_scaled {
            self.start_scaled = target_scaled;
            self.current_scaled = target_scaled;
            self.target_scaled = target_scaled;
            self.duration_ms = 0;
            self.elapsed_ms = 0;
            self.animating = false;
            return;
        }
        self.start_scaled = self.current_scaled;
        self.target_scaled = target_scaled;
        self.duration_ms = duration_ms;
        self.elapsed_ms = 0;
        self.animating = true;
    }

    /// 推進動畫時鐘（毫秒），回傳是否仍在動畫中。
    pub fn tick(&mut self, delta_ms: u32) -> bool {
        if !self.animating {
            return false;
        }
        self.elapsed_ms = self.elapsed_ms.saturating_add(delta_ms);
        if self.elapsed_ms >= self.duration_ms {
            self.current_scaled = self.target_scaled;
            self.elapsed_ms = self.duration_ms;
            self.animating = false;
            return false;
        }
        let p = i128::from(self.eased_permille());
        let delta = i128::from(self.target_scaled) - i128::from(self.start_scaled);
        self.current_scaled = (i128::from(self.start_scaled) + (delta * p) / 1000) as i64;
        true
    }

    /// 將目前數值以 0GC 寫入呼叫端緩衝區（支援前綴、後綴、千分位逗號與定點小數）。
    pub fn format_current(
        &self,
        prefix: &str,
        suffix: &str,
        thousands_sep: bool,
        buf: &mut [u8; 48],
    ) -> usize {
        format_scaled_into(
            self.current_scaled,
            self.decimals,
            prefix,
            suffix,
            thousands_sep,
            buf,
        )
    }

    /// 產出從起點數值滾動至目標數值的逐位滾輪描述陣列（0GC）。
    pub fn compute_digit_rolls(&self, thousands_sep: bool, out: &mut [DigitRollSlot; 24]) -> usize {
        let mut from_buf = [0u8; 48];
        let mut to_buf = [0u8; 48];
        let from_len = format_scaled_into(
            self.start_scaled,
            self.decimals,
            "",
            "",
            thousands_sep,
            &mut from_buf,
        );
        let to_len = format_scaled_into(
            self.target_scaled,
            self.decimals,
            "",
            "",
            thousands_sep,
            &mut to_buf,
        );
        let progress = self.eased_permille();
        let count = to_len.min(out.len());
        for (i, slot) in out.iter_mut().take(count).enumerate() {
            let to_ch = to_buf[i];
            let is_digit = to_ch.is_ascii_digit();
            // 右對齊個位／十位／小數位，即使位數縮減（如 1000 -> 99）也精準對應
            let dist_from_right = to_len - 1 - i;
            let raw_from = from_len
                .checked_sub(1 + dist_from_right)
                .map(|idx| from_buf[idx]);
            let from_ch = match raw_from {
                Some(ch) if !is_digit || ch.is_ascii_digit() => ch,
                _ => {
                    if is_digit {
                        b'0'
                    } else {
                        to_ch
                    }
                }
            };
            *slot = DigitRollSlot {
                from_char: from_ch,
                to_char: to_ch,
                trend: if from_ch == to_ch {
                    NumberTrend::Neutral
                } else {
                    self.trend
                },
                progress_permille: if from_ch == to_ch { 1000 } else { progress },
                is_digit,
            };
        }
        count
    }
}

fn format_scaled_into(
    value: i64,
    decimals: u8,
    prefix: &str,
    suffix: &str,
    thousands_sep: bool,
    buf: &mut [u8; 48],
) -> usize {
    let mut pos = 0usize;
    let negative = value < 0;
    let abs_val: u64 = value.unsigned_abs();
    let mut scale: u64 = 1;
    for _ in 0..decimals {
        scale = scale.saturating_mul(10);
    }
    let int_part = abs_val / scale;
    let frac_part = abs_val % scale;

    if negative && pos < buf.len() {
        buf[pos] = b'-';
        pos += 1;
    }
    pos = push_utf8_safe(buf, pos, prefix);

    // 反轉展開整數部並插入千分位逗號
    let mut raw_digits = [0u8; 24];
    let mut dlen = 0usize;
    if int_part == 0 {
        raw_digits[0] = b'0';
        dlen = 1;
    } else {
        let mut n = int_part;
        while n > 0 && dlen < raw_digits.len() {
            raw_digits[dlen] = b'0' + (n % 10) as u8;
            n /= 10;
            dlen += 1;
        }
    }
    for i in (0..dlen).rev() {
        if pos < buf.len() {
            buf[pos] = raw_digits[i];
            pos += 1;
        }
        if thousands_sep && i > 0 && i % 3 == 0 && pos < buf.len() {
            buf[pos] = b',';
            pos += 1;
        }
    }

    if decimals > 0 && pos < buf.len() {
        buf[pos] = b'.';
        pos += 1;
        let mut div = scale / 10;
        for _ in 0..decimals {
            if pos < buf.len() {
                buf[pos] = b'0' + ((frac_part / div) % 10) as u8;
                pos += 1;
            }
            div = (div / 10).max(1);
        }
    }

    pos = push_utf8_safe(buf, pos, suffix);
    pos
}

/// 逐 Unicode 純量寫入固定緩衝區，確保任何截斷都發生在 UTF-8 字元邊界上。
fn push_utf8_safe(buf: &mut [u8], mut pos: usize, s: &str) -> usize {
    for ch in s.chars() {
        let len = ch.len_utf8();
        if pos + len > buf.len() {
            break;
        }
        let mut tmp = [0u8; 4];
        let encoded = ch.encode_utf8(&mut tmp);
        buf[pos..pos + len].copy_from_slice(encoded.as_bytes());
        pos += len;
    }
    pos
}
