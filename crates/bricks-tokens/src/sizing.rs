//! 欄寬及面板共用的邏輯尺寸與單次輸入識別。尺寸不受配色影響。
use crate::{BricksError, ManipulationId};

/// <summary>百分比為 0 至 100 的整數，無單位數字一律為邏輯像素。</summary>
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SizeValue {
    Pixels(u32),
    Percent(u8),
}

impl core::str::FromStr for SizeValue {
    type Err = BricksError;
    /// <summary>只在設定邊界解析非負整數、px 和 %，拒絕未知單位及溢位。</summary>
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || BricksError::invalid("size.invalid_unit");
        let text = text.trim();
        let percent = text.strip_suffix('%');
        let digits = percent.or_else(|| text.strip_suffix("px")).unwrap_or(text);
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(invalid());
        }
        let value = digits.parse::<u32>().map_err(|_| invalid())?;
        match percent {
            None => Ok(Self::Pixels(value)),
            Some(_) if value <= 100 => Ok(Self::Percent(value as u8)),
            Some(_) => Err(invalid()),
        }
    }
}

impl SizeValue {
    /// <summary>乘法先升至 64 位，最小尺寸向上取整，最大尺寸向下取整。</summary>
    fn resolve(self, space: u32, minimum: bool) -> Result<u32, BricksError> {
        match self {
            Self::Pixels(value) => Ok(value),
            Self::Percent(p) if p <= 100 => {
                let product = u64::from(space) * u64::from(p);
                Ok((if minimum {
                    product.div_ceil(100)
                } else {
                    product / 100
                }) as u32)
            }
            Self::Percent(_) => Err(BricksError::invalid("size.invalid_percent")),
        }
    }
}

/// <summary>無上限時使用可表示的最大像素數。限制互斥時先滿足最小值。</summary>
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SizeLimits {
    pub min: SizeValue,
    pub max: Option<SizeValue>,
}

impl SizeLimits {
    /// <summary>以扣除固定佔位後的實際空間換算一次，移動中只讀已解出的像素。</summary>
    pub fn resolve(self, space: u32) -> Result<(u32, u32), BricksError> {
        let low = self.min.resolve(space, true)?;
        let high = self
            .max
            .map(|v| v.resolve(space, false))
            .transpose()?
            .unwrap_or(u32::MAX);
        Ok((low, high.max(low)))
    }
}

/// <summary>每次調整獨立持有的票，與同鍵重建、其他視窗或其他調整引擎的票不相等。</summary>
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ResizeTicket(ManipulationId);

impl ResizeTicket {
    /// <summary>只有開始時取一次序號。同程序共用序號而不共享面板狀態，耗盡後拒絕新操作。</summary>
    pub fn issue() -> Result<Self, BricksError> {
        #[cfg(target_has_atomic = "ptr")]
        {
            use core::sync::atomic::{AtomicUsize, Ordering};
            static NEXT: AtomicUsize = AtomicUsize::new(1);
            let mut current = NEXT.load(Ordering::Relaxed);
            while let Some(next) = current.checked_add(1) {
                match NEXT.compare_exchange_weak(
                    current,
                    next,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                ) {
                    Ok(_) => return ManipulationId::try_from(current as u64).map(Self),
                    Err(actual) => {
                        current = actual;
                    }
                }
            }
        }
        Err(BricksError::quota("resize.serial_exhausted"))
    }
    /// <summary>識別只供呈現或回呼記錄，回寫仍須核對原票。</summary>
    pub const fn manipulation(self) -> ManipulationId {
        self.0
    }
}
