//! 多欄優先序來自表格的正式排序堆疊。應用提供借用的欄位值與預備索引，資料本身不移動。
use super::{ColumnKey, SortDirection, TableEngine};
use bricks_tokens::BricksError;
use core::{cmp::Ordering, fmt};

/// <summary>本地排序要求完整集合。遠端回傳的順序已經生效，不得再依局部資料排序。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortExecution {
    Local { complete: bool },
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NullOrder {
    First,
    Last,
}

/// <summary>混合型別依數值、時間、文字、位元組排序。缺值的方向由欄位獨立決定。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SortKind {
    Numeric,
    Time,
    Text,
    Bytes,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeUnit {
    Seconds,
    Milliseconds,
    Microseconds,
    Nanoseconds,
}
impl TimeUnit {
    /// <summary>擴寬後再換算，即使兩個時間來自不同單位也不會溢位。</summary>
    fn nanos(self, value: i64) -> i128 {
        i128::from(value)
            * match self {
                Self::Seconds => 1_000_000_000,
                Self::Milliseconds => 1_000_000,
                Self::Microseconds => 1_000,
                Self::Nanoseconds => 1,
            }
    }
}

/// <summary>空字串和空切片仍屬有效值。浮點數必須有限。</summary>
#[derive(Clone, Copy)]
pub enum SortValue<'a> {
    Null,
    Integer(i64),
    Real(f64),
    Time(i64, TimeUnit),
    Text(&'a str),
    Bytes(&'a [u8]),
}
impl fmt::Debug for SortValue<'_> {
    /// <summary>診斷保留型別，不輸出欄位內容。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SortValue").field(&self.kind()).finish()
    }
}
impl SortValue<'_> {
    /// <summary>空值不限制非空欄位型別。</summary>
    fn kind(self) -> Option<SortKind> {
        Some(match self {
            Self::Null => return None,
            Self::Integer(_) | Self::Real(_) => SortKind::Numeric,
            Self::Time(..) => SortKind::Time,
            Self::Text(_) => SortKind::Text,
            Self::Bytes(_) => SortKind::Bytes,
        })
    }
}

/// <summary>語系與比較器版次一同列入條件。只有原生接入點能提供純函式，外部資料不能提供程式碼。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComparatorId {
    pub locale: &'static str,
    pub version: u32,
}

#[derive(Clone, Copy)]
pub struct SortRule {
    pub kind: SortKind,
    pub nulls: NullOrder,
    pub comparator: ComparatorId,
    pub compare_text: fn(&str, &str) -> Ordering,
    pub remote_supported: bool,
}

impl fmt::Debug for SortRule {
    /// <summary>比較函式以已註冊的識別及版次追蹤，避免輸出每次執行都會改變的位址。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SortRule")
            .field("kind", &self.kind)
            .field("nulls", &self.nulls)
            .field("comparator", &self.comparator)
            .field("remote_supported", &self.remote_supported)
            .finish_non_exhaustive()
    }
}
impl SortRule {
    /// <summary>預設按通用字元編碼的位元組序比較。提供區域化排序時另指定語系、版本與比較函式。</summary>
    pub const fn new(kind: SortKind) -> Self {
        Self {
            kind,
            nulls: NullOrder::Last,
            comparator: ComparatorId {
                locale: "und",
                version: 1,
            },
            compare_text: str::cmp,
            remote_supported: false,
        }
    }
    /// <summary>先檢查所有欄位，即使只有一列或較高優先序已分勝負也拒絕非數值與錯誤型別。</summary>
    fn validate(self, value: SortValue<'_>) -> Result<(), BricksError> {
        if matches!(value,SortValue::Real(n) if !n.is_finite()) {
            return Err(BricksError::invalid("list.sort_non_finite"));
        }
        if self.kind != SortKind::Mixed && value.kind().is_some_and(|kind| kind != self.kind) {
            return Err(BricksError::invalid("list.sort_type"));
        }
        if matches!(value,SortValue::Text(t) if !(self.compare_text)(t,t).is_eq()) {
            return Err(BricksError::invalid("list.comparator_contract"));
        }
        Ok(())
    }
    /// <summary>比較整數與浮點數時先比較擴寬的整數部分。只在整數部分相等時比較小數，避免大型識別碼失去低位。</summary>
    fn number(a: i64, b: f64) -> Ordering {
        let integer = b as i128;
        i128::from(a)
            .cmp(&integer)
            .then_with(|| (integer as f64).partial_cmp(&b).unwrap_or(Ordering::Equal))
    }
    /// <summary>只翻轉非空值比較。未設定的時間與空字串永遠不混為一類。</summary>
    fn compare(
        self,
        a: SortValue<'_>,
        b: SortValue<'_>,
        direction: SortDirection,
    ) -> Result<Ordering, BricksError> {
        use SortValue::*;
        let order = match (a, b) {
            (Null, Null) => return Ok(Ordering::Equal),
            (Null, _) => {
                return Ok(if self.nulls == NullOrder::First {
                    Ordering::Less
                } else {
                    Ordering::Greater
                });
            }
            (_, Null) => {
                return Ok(if self.nulls == NullOrder::First {
                    Ordering::Greater
                } else {
                    Ordering::Less
                });
            }
            (Integer(a), Integer(b)) => a.cmp(&b),
            (Real(a), Real(b)) => a
                .partial_cmp(&b)
                .ok_or_else(|| BricksError::invalid("list.sort_non_finite"))?,
            (Integer(a), Real(b)) => Self::number(a, b),
            (Real(a), Integer(b)) => Self::number(b, a).reverse(),
            (Time(a, u), Time(b, v)) => u.nanos(a).cmp(&v.nanos(b)),
            (Text(a), Text(b)) => {
                let ordering = (self.compare_text)(a, b);
                if ordering != (self.compare_text)(b, a).reverse() {
                    return Err(BricksError::invalid("list.comparator_contract"));
                }
                ordering
            }
            (Bytes(a), Bytes(b)) => a.cmp(b),
            _ => a.kind().cmp(&b.kind()),
        };
        Ok(if direction == SortDirection::Asc {
            order
        } else {
            order.reverse()
        })
    }
}

/// <summary>有效鍵依優先序緊密排列。顯示與隱藏不改變欄位識別。</summary>
#[derive(Debug, Clone, Copy)]
pub struct SortKey {
    pub column: ColumnKey,
    pub direction: SortDirection,
    pub rule: SortRule,
}

#[derive(Debug, Clone)]
pub struct SortSpec<const N: usize> {
    keys: [Option<SortKey>; N],
    execution: SortExecution,
}

impl<const C: usize, const N: usize> TableEngine<C, N> {
    /// <summary>在應用端以正式結構解析每一鍵。真正移除、未授權的遠端比較及不完整的本地資料都不可降級。</summary>
    pub fn sort_spec(
        &self,
        execution: SortExecution,
        mut lookup: impl FnMut(ColumnKey) -> Option<SortRule>,
    ) -> Result<SortSpec<N>, BricksError> {
        let mut keys = [None; N];
        if !self.sorts().is_empty() && execution == (SortExecution::Local { complete: false }) {
            return Err(BricksError::invalid("list.sort_incomplete"));
        }
        for (out, sort) in keys.iter_mut().zip(self.sorts()) {
            let column = ColumnKey(sort.column_id);
            let rule =
                lookup(column).ok_or_else(|| BricksError::stale("list.sort_schema_changed"))?;
            if rule.comparator.locale.is_empty() || rule.comparator.version == 0 {
                return Err(BricksError::invalid("list.comparator_contract"));
            }
            if execution == SortExecution::Remote && !rule.remote_supported {
                return Err(BricksError::invalid("list.sort_unsupported"));
            }
            *out = Some(SortKey {
                column,
                direction: sort.direction,
                rule,
            });
        }
        Ok(SortSpec { keys, execution })
    }
}
impl<const N: usize> SortSpec<N> {
    /// <summary>供應者可取得有序的欄位、方向、空值政策與比較器識別。</summary>
    pub fn keys(&self) -> impl Iterator<Item = &SortKey> {
        self.keys.iter().flatten()
    }

    /// <summary>僅操作應用提供的暫存索引。錯誤時不得發布暫存區。取得值與鍵的函式必須在整輪保持純粹。</summary>
    pub fn order_indices<'a, K: Ord>(
        &self,
        scratch: &mut [usize],
        key: impl Fn(usize) -> K,
        value: impl Fn(usize, ColumnKey) -> SortValue<'a>,
    ) -> Result<(), BricksError> {
        // 遠端與未指定排序時保留輸入順序。來源下標嚴格遞增時可在核對後按下標復原，無須建立第二份緩衝。
        if self.execution == SortExecution::Remote || self.keys().next().is_none() {
            if scratch.windows(2).all(|p| p[0] < p[1]) {
                scratch.sort_unstable_by_key(|&i| key(i));
                if scratch.windows(2).any(|p| key(p[0]) == key(p[1])) {
                    return Err(BricksError::invalid("list.duplicate_row_key"));
                }
                scratch.sort_unstable();
                return Ok(());
            }
            for (i, &index) in scratch.iter().enumerate() {
                if scratch[..i].iter().any(|&other| key(other) == key(index)) {
                    return Err(BricksError::invalid("list.duplicate_row_key"));
                }
            }
            return Ok(());
        }
        for &idx in scratch.iter() {
            for field in self.keys() {
                field.rule.validate(value(idx, field.column))?;
            }
        }
        scratch.sort_unstable_by_key(|&idx| key(idx));
        if scratch.windows(2).any(|pair| key(pair[0]) == key(pair[1])) {
            return Err(BricksError::invalid("list.duplicate_row_key"));
        }
        let compare = |a: usize, b: usize| -> Result<Ordering, BricksError> {
            for field in self.keys() {
                let cmp = field.rule.compare(
                    value(a, field.column),
                    value(b, field.column),
                    field.direction,
                )?;
                if !cmp.is_eq() {
                    return Ok(cmp);
                }
            }
            Ok(key(a).cmp(&key(b)))
        };
        // 可失敗的堆排序只在暫存區內交換下標，應用比較器不遵守對稱性時立即停止。
        let sift = |items: &mut [usize], mut i: usize| -> Result<(), BricksError> {
            while i < items.len() / 2 {
                let mut child = i * 2 + 1;
                if child + 1 < items.len() && compare(items[child], items[child + 1])?.is_lt() {
                    child += 1;
                }
                if !compare(items[i], items[child])?.is_lt() {
                    break;
                }
                items.swap(i, child);
                i = child;
            }
            Ok(())
        };
        for i in (0..scratch.len() / 2).rev() {
            sift(scratch, i)?;
        }
        for end in (1..scratch.len()).rev() {
            scratch.swap(0, end);
            sift(&mut scratch[..end], 0)?;
        }
        for pair in scratch.windows(2) {
            if compare(pair[0], pair[1])?.is_gt() {
                return Err(BricksError::invalid("list.comparator_contract"));
            }
        }
        Ok(())
    }
}
