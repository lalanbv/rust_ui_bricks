//! 單端與雙端滑桿共用同一套格點。
/// <summary>刻度滑桿吸附：非整數倍區間後半吸附至 max，前半吸附至最後整步（i64 全程防溢位）。</summary>
pub const fn snap_slider_value(min: i32, max: i32, step: i32, raw: i32) -> i32 {
    if max <= min || step <= 0 {
        return min;
    }
    // 保留常數建構能力，讓建構和拖曳使用完全相同的四捨五入規則。
    let min64 = min as i64;
    let max64 = max as i64;
    let step64 = step as i64;
    let clamped = if raw < min {
        min64
    } else if raw > max {
        max64
    } else {
        raw as i64
    };
    let span = max64 - min64;
    let last_full = min64 + (span / step64) * step64;
    if clamped >= last_full {
        // 最後一格也採等距向上。比較距離避免先取整中點，兼顧負值與奇數餘數。
        return if clamped - last_full >= max64 - clamped {
            max
        } else {
            last_full as i32
        };
    }
    let offset = clamped - min64;
    let snapped = ((offset + step64 / 2) / step64) * step64;
    (min64 + snapped) as i32
}
