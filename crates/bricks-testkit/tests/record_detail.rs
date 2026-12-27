//! 印件編號可從查閱轉入搜尋。資料順序變化不影響欄位與取件資格。
use bricks_components::{
    PickupStatus,
    apps::{RECORD_FIXTURES, RecordsModel},
};
use bricks_list_data::ListStore;
use bricks_tokens::{BricksError, CollectionId};

/// <summary>全量樣本按編號回查，兩個同名站分區查驗，正反序和無結果均不借用舊頁。</summary>
#[test]
fn search_copied_keys_and_read_disabled() -> Result<(), BricksError> {
    let mut model = RecordsModel::new(CollectionId::try_from(1)?)?;
    let mut counts = [0; 3];
    for r in RECORD_FIXTURES {
        let info = r
            .info()
            .ok_or_else(|| BricksError::invalid("missing.info"))?;
        counts[info.status as usize] += 1;
        assert_eq!(r.eligible, info.status != PickupStatus::Cancelled);
        assert_eq!(info.code, format!("PK-{}", r.id));
        assert_eq!(
            info.district,
            match r.station_id {
                0 => "南區",
                7 => "河東區",
                _ => "港區",
            }
        );
        model.filter(&info.code.to_lowercase())?;
        assert_eq!(model.current_page_slice().0, &[r]);
        assert_eq!(model.page_info(r.id), Some(info));
        assert_eq!(model.toggle_on_page(r.id, false), r.eligible);
        model.toggle_sort()?;
    }
    assert_eq!(counts, [4, 8, 2]);
    model.filter("PK-241")?;
    assert_eq!(model.page_count(), 2);
    model.filter("PK-9999")?;
    assert_eq!(model.page_info(2418), None);
    assert_eq!(model.prepare_export().ready_count, 12);
    Ok(())
}

/// <summary>即使兩個端點都在查詢中，缺失的中間列也不能被偷偷選取。</summary>
#[test]
fn restricted_range_cannot_bridge_hidden_rows() -> Result<(), BricksError> {
    let mut store = ListStore::<u32, 4>::new(CollectionId::try_from(1)?);
    store.publish_collection(&[(1, true), (2, true), (3, true), (4, false)])?;
    store.publish_order(&[1, 2, 3, 4])?;
    assert!(store.toggle_row(1, false));
    assert!(!store.toggle_in_scope(2, true, &[1, 3]));
    assert!(store.toggle_in_scope(3, true, &[1, 3]));
    assert!(!store.is_selected(2));
    assert_eq!(store.selected_count(), 2);
    Ok(())
}
