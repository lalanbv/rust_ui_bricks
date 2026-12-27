//! 確定性十進位定點數（mantissa / scale）與嚴格數值目錄版本（TH-06、TH-18、TH-25）。

use bricks_tokens::BricksError;

/// <summary>無浮點誤差的十進位縮放數：`mantissa / 10^scale`，`scale ∈ 0..=9`。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Decimal {
    mantissa: i64,
    scale: u8,
}

impl Decimal {
    pub const MAX_SCALE: u8 = 9;
    pub const ZERO: Self = Self {
        mantissa: 0,
        scale: 0,
    };

    /// 建立並正規化定點數（TH-18）：
    /// - 零值固定為 `(0, 0)`；
    /// - `scale > 0` 且 `mantissa % 10 == 0` 時移除尾隨零並遞減 `scale`；
    /// - `scale == 0` 時保留整數末位零（例如 `120` 仍是 `120, scale=0`）。
    pub const fn new(mut mantissa: i64, mut scale: u8) -> Result<Self, BricksError> {
        if scale > Self::MAX_SCALE {
            return Err(BricksError::format("decimal.scale_out_of_range"));
        }
        if mantissa == 0 {
            return Ok(Self::ZERO);
        }
        while scale > 0 && mantissa % 10 == 0 {
            mantissa /= 10;
            scale -= 1;
        }
        Ok(Self { mantissa, scale })
    }

    pub const fn mantissa(self) -> i64 {
        self.mantissa
    }

    pub const fn scale(self) -> u8 {
        self.scale
    }

    /// 直接從十進位文字（如 `"12"`, `"1.250"`, `"-0.5"`）嚴格解析，不經 `f32`/`f64` 且拒絕任何前後空白（§13）。
    pub fn parse_decimal_str(raw: &str) -> Result<Self, BricksError> {
        if raw.is_empty() || raw.len() > 32 {
            return Err(BricksError::format("decimal.invalid_length"));
        }
        let bytes = raw.as_bytes();
        let mut idx = 0usize;
        let negative = if bytes[0] == b'-' {
            idx = 1;
            true
        } else {
            false
        };
        if idx >= bytes.len() {
            return Err(BricksError::format("decimal.missing_digits"));
        }

        let mut mantissa: i64 = 0;
        let mut scale: u8 = 0;
        let mut seen_dot = false;
        let mut digit_count = 0usize;
        let mut int_digits = 0usize;

        while idx < bytes.len() {
            let b = bytes[idx];
            if b == b'.' {
                if seen_dot || int_digits == 0 {
                    return Err(BricksError::format("decimal.invalid_dot"));
                }
                seen_dot = true;
                idx += 1;
                continue;
            }
            if !b.is_ascii_digit() {
                return Err(BricksError::format("decimal.invalid_char"));
            }
            let d = i64::from(b - b'0');
            if !seen_dot {
                if int_digits == 1 && mantissa == 0 {
                    return Err(BricksError::format("decimal.leading_zero"));
                }
                int_digits += 1;
            } else {
                scale = scale
                    .checked_add(1)
                    .ok_or_else(|| BricksError::format("decimal.scale_out_of_range"))?;
                if scale > Self::MAX_SCALE {
                    return Err(BricksError::format("decimal.scale_out_of_range"));
                }
            }
            mantissa = if negative {
                mantissa
                    .checked_mul(10)
                    .and_then(|v| v.checked_sub(d))
                    .ok_or_else(|| BricksError::format("decimal.overflow"))?
            } else {
                mantissa
                    .checked_mul(10)
                    .and_then(|v| v.checked_add(d))
                    .ok_or_else(|| BricksError::format("decimal.overflow"))?
            };
            digit_count += 1;
            idx += 1;
        }
        if digit_count == 0 || (seen_dot && scale == 0) {
            return Err(BricksError::format("decimal.trailing_dot"));
        }
        if negative && mantissa == 0 {
            return Err(BricksError::format("decimal.negative_zero_forbidden"));
        }
        Self::new(mantissa, scale)
    }

    /// 轉換為雙精度浮點數供繪圖後端使用（不回寫至快照雜湊）。
    pub fn to_f64(self) -> f64 {
        let denom = POW10[self.scale as usize] as f64;
        self.mantissa as f64 / denom
    }

    /// 依介面縮放比例（`50..=400`）以確定性整數比例縮放（0GC）。
    pub fn scale_by_percent(self, scale_percent: u16) -> Result<Self, BricksError> {
        let pct = i64::from(scale_percent.clamp(50, 400));
        let scaled = self
            .mantissa
            .checked_mul(pct)
            .ok_or_else(|| BricksError::format("decimal.overflow"))?;
        let new_scale = self
            .scale
            .checked_add(2)
            .ok_or_else(|| BricksError::format("decimal.scale_out_of_range"))?;
        if new_scale <= Self::MAX_SCALE {
            Self::new(scaled, new_scale)
        } else {
            // 超出 MAX_SCALE 時以半數四捨五入收斂至 MAX_SCALE
            let shift = (new_scale - Self::MAX_SCALE) as usize;
            let div = POW10[shift];
            let rounded = if scaled >= 0 {
                (scaled + div / 2) / div
            } else {
                (scaled - div / 2) / div
            };
            Self::new(rounded, Self::MAX_SCALE)
        }
    }
}

const POW10: [i64; 10] = [
    1,
    10,
    100,
    1_000,
    10_000,
    100_000,
    1_000_000,
    10_000_000,
    100_000_000,
    1_000_000_000,
];

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Decimal {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        let lhs = i128::from(self.mantissa) * i128::from(POW10[other.scale as usize]);
        let rhs = i128::from(other.mantissa) * i128::from(POW10[self.scale as usize]);
        lhs.cmp(&rhs)
    }
}

impl core::fmt::Display for Decimal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self.scale == 0 {
            return write!(f, "{}", self.mantissa);
        }
        let sign = if self.mantissa < 0 { "-" } else { "" };
        let abs = self.mantissa.unsigned_abs();
        let div = POW10[self.scale as usize] as u64;
        let int_part = abs / div;
        let frac_part = abs % div;
        write!(
            f,
            "{sign}{int_part}.{frac_part:0width$}",
            width = self.scale as usize
        )
    }
}

/// <summary>目錄與推導演算法的嚴格 `major.minor` 版本（TH-25）。</summary>
///
/// - 兩者皆為 1..=10 位十進位 `u32`，`major >= 1`，`minor >= 0`；
/// - 除單獨 `"0"` 外不得有前導零，不接受 patch、建置後綴或空白；
/// - 排序嚴格依數值 `(major, minor)`，非字典序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CatalogVersion {
    pub major: u32,
    pub minor: u32,
}

impl CatalogVersion {
    pub const fn new(major: u32, minor: u32) -> Result<Self, BricksError> {
        if major == 0 {
            return Err(BricksError::version("version.major_must_be_positive"));
        }
        Ok(Self { major, minor })
    }

    pub fn parse(s: &str) -> Result<Self, BricksError> {
        let Some((maj_s, min_s)) = s.split_once('.') else {
            return Err(BricksError::version("version.missing_dot"));
        };
        if min_s.contains('.') {
            return Err(BricksError::version("version.patch_forbidden"));
        }
        let major = parse_strict_u32_part(maj_s)?;
        let minor = parse_strict_u32_part(min_s)?;
        if major == 0 {
            return Err(BricksError::version("version.major_must_be_positive"));
        }
        Ok(Self { major, minor })
    }

    pub fn format_canonical(self) -> String {
        format!("{}.{}", self.major, self.minor)
    }
}

fn parse_strict_u32_part(part: &str) -> Result<u32, BricksError> {
    if part.is_empty() || part.len() > 10 {
        return Err(BricksError::version("version.invalid_length"));
    }
    let bytes = part.as_bytes();
    if bytes.len() > 1 && bytes[0] == b'0' {
        return Err(BricksError::version("version.leading_zero"));
    }
    let mut acc: u32 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return Err(BricksError::version("version.non_digit"));
        }
        acc = acc
            .checked_mul(10)
            .and_then(|v| v.checked_add(u32::from(b - b'0')))
            .ok_or_else(|| BricksError::version("version.overflow"))?;
    }
    Ok(acc)
}
