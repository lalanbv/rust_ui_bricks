//! 貨幣或單位換算。比例採雙方最小單位的整數份數，由應用提供並決定何時更新。
use crate::CurrencySwapSpec;
use bricks_behavior::NumberFlowEngine;

/// <summary>相等的兩組最小單位。例如左側 100 分對應右側 20 元，使用 100 和 20。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExchangeRate {
    left: u64,
    right: u64,
}

impl ExchangeRate {
    /// <summary>兩個方向都必須可以當除數。無效比例不建立換算器。</summary>
    pub const fn new(left: u64, right: u64) -> Option<Self> {
        if left == 0 || right == 0 {
            return None;
        }
        Some(Self { left, right })
    }

    /// <summary>從左向右換算。以整數乘除，最小單位的一半往遠離零的方向取整，超出範圍回傳空值。</summary>
    pub fn convert(self, amount: i64) -> Option<i64> {
        // i64 的絕對值包含 2^63。提升為 u128 後再乘，保留最小負數，且加上半個除數也不會溢位。
        let n = u128::from(amount.unsigned_abs()) * u128::from(self.right);
        let d = u128::from(self.left);
        let magnitude = i128::try_from((n + d / 2) / d).ok()?;
        i64::try_from(if amount < 0 { -magnitude } else { magnitude }).ok()
    }

    /// <summary>交換比例的兩端。僅在使用者於另一端重新輸入時換算，切換顯示方向時應保留兩筆原值。</summary>
    pub const fn inverse(self) -> Self {
        Self {
            left: self.right,
            right: self.left,
        }
    }
}

/// <summary>供卡片借用的定點數文字，使用與動態數字相同的千分位規則，直接儲存在本值內。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmountText {
    text: [u8; 48],
    len: usize,
}

impl AmountText {
    /// <summary>數值單位為最小單位。拒絕超過六位的小數精度，避免悄悄改變顯示金額。</summary>
    pub fn new(value: i64, decimals: u8) -> Option<Self> {
        if decimals > 6 {
            return None;
        }
        let mut text = [0; 48];
        let len = NumberFlowEngine::new(value, decimals).format_current("", "", true, &mut text);
        Some(Self { text, len })
    }
    /// <summary>借用格式化完成的數字，不再進行換算。</summary>
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.text[..self.len]).unwrap_or_default()
    }
}

impl<'a> CurrencySwapSpec<'a> {
    /// <summary>回傳有序的標籤與數值。方向相反時僅交換展示位置，不重新計算。</summary>
    pub const fn sides(&self) -> [(&'a str, &'a str); 2] {
        let from = (self.from_label, self.from_amount);
        let to = (self.to_label, self.to_amount);
        if self.swapped { [to, from] } else { [from, to] }
    }
}
