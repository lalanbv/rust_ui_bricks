//! 雙向換算與本機數字呈現的精度及邊界檢查。
use bricks_components::{AmountText, CurrencySwapSpec, ExchangeRate};
use bricks_tokens::MountId;

/// <summary>比較最小單位與半單位的四捨五入。雙向比例不能把已捨入數值當作原值。</summary>
#[test]
fn rounding_in_both_directions() -> Result<(), &'static str> {
    assert!(ExchangeRate::new(0, 1).is_none());
    assert!(ExchangeRate::new(1, 0).is_none());
    for left in 1..=25 {
        for right in 1..=25 {
            let rate = ExchangeRate::new(left, right).ok_or("比例無效")?;
            assert_eq!(rate, rate.inverse().inverse());
            for n in -50_i64..=50 {
                // 小範圍的浮點值足以作獨立參照，另測超出浮點精確表示範圍的邊界。
                assert_eq!(
                    rate.convert(n),
                    Some((n as f64 * right as f64 / left as f64).round() as i64)
                );
                assert_eq!(
                    rate.inverse().convert(n),
                    Some((n as f64 * left as f64 / right as f64).round() as i64)
                );
            }
        }
    }
    Ok(())
}

/// <summary>乘積雖超過六十四位，最終值可表示時仍應精確。超額與不支援的精度要明確拒絕。</summary>
#[test]
fn large_negative_and_precision_boundaries() -> Result<(), &'static str> {
    let identity = ExchangeRate::new(u64::MAX, u64::MAX).ok_or("比例無效")?;
    let double = ExchangeRate::new(1, 2).ok_or("比例無效")?;
    for n in [i64::MAX, i64::MIN] {
        assert_eq!(identity.convert(n), Some(n));
        assert_eq!(double.convert(n), None);
    }
    assert_eq!(double.inverse().convert(-1), Some(-1));
    assert_eq!(
        AmountText::new(i64::MIN, 6).ok_or("格式")?.as_str(),
        "-9,223,372,036,854.775808"
    );
    assert!(AmountText::new(123, 7).is_none());
    Ok(())
}

/// <summary>切換方向只改變卡片讀取順序，即使反向換算有餘數，原本的金額也不能漂移。</summary>
#[test]
fn swap_keeps_both_source_values() -> Result<(), &'static str> {
    let rate = ExchangeRate::new(100, 20).ok_or("比例無效")?;
    let left = AmountText::new(50001, 2).ok_or("小數")?;
    let right = AmountText::new(rate.convert(50001).ok_or("換算")?, 0).ok_or("整數")?;
    let mut pair = CurrencySwapSpec {
        mount: MountId::from_raw(1).ok_or("掛載")?,
        from_label: "人民幣",
        from_amount: left.as_str(),
        to_label: "日元",
        to_amount: right.as_str(),
        swapped: false,
    };
    for _ in 0..100 {
        assert_eq!(pair.sides(), [("人民幣", "500.01"), ("日元", "10,000")]);
        pair.swapped = true;
        assert_eq!(pair.sides(), [("日元", "10,000"), ("人民幣", "500.01")]);
        pair.swapped = false;
    }
    Ok(())
}
