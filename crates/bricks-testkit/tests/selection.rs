//! 匯出與本頁選取的範圍分開驗證，空態與停用列不可誤報完成。
use bricks_components::apps::RecordsModel;
use bricks_tokens::{BricksError, CollectionId, SemanticTone};

/// <summary>頁外筆數與匯出票一致，停用列不參加百分比計算。</summary>
#[test]
fn page_and_export_counts() -> Result<(), BricksError> {
    let mut model = RecordsModel::new(CollectionId::try_from(1)?)?;
    assert_eq!(model.summary().badge.count, Some(0));
    assert!(model.store.toggle_row(2418, false));
    let one = model.summary();
    assert_eq!((one.eligible, one.selected, one.off_page), (5, 1, 0));
    assert_eq!(one.progress.map(|p| p.percent), Some(20));
    model.select_current_page(true);
    assert_eq!(
        model.summary().progress.map(|p| (p.percent, p.tone)),
        Some((100, SemanticTone::Success))
    );
    model.page = 1;
    assert!(model.store.toggle_row(2412, false));
    let next = model.summary();
    assert_eq!(
        (next.selected, next.off_page, next.badge.count),
        (1, 5, Some(6))
    );
    model.filter("不存在的編號")?;
    let empty = model.summary();
    assert_eq!(empty.off_page, 6);
    assert!(empty.progress.is_none());
    assert_eq!(empty.empty.and_then(|e| e.action_label), Some("清除搜尋"));
    assert_eq!(empty.badge_text(), "可匯出 6 筆");
    assert_eq!(empty.page_text(), "頁外 6 筆");
    model.filter("")?;
    assert_eq!(model.summary().selected, 5);
    Ok(())
}

/// <summary>命中停用印件仍須保留該列，與沒有搜尋結果分別顯示。</summary>
#[test]
fn disabled_only_page_is_not_empty_search() -> Result<(), BricksError> {
    let mut model = RecordsModel::new(CollectionId::try_from(1)?)?;
    model.filter("2414")?;
    model.select_current_page(true);
    let state = model.summary();
    assert_eq!(state.eligible, 0);
    assert_eq!(state.badge.count, Some(0));
    assert_eq!(state.progress, None);
    assert!(state.empty.is_some_and(|e| e.action_label.is_none()));
    assert_eq!(model.current_page_slice().1, 1);
    Ok(())
}
