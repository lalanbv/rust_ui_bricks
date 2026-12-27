//! 由可見資料與選取鍵重算排序結果，避免只檢查表頭位元。
use bricks_components::{
    RecordColumn::{Number, Owner, Station, Title},
    apps::{RecordViewMode, RecordsModel},
};
use bricks_list_data::SortDirection::{Asc, Desc};
use bricks_tokens::{BricksError, CollectionId, MountId};

/// <summary>同區同序以編號決勝。隱藏主排序時移除條件，保留其餘優先序及選取。</summary>
#[test]
fn multi_column_order_and_selection() -> Result<(), BricksError> {
    let mut model = RecordsModel::new(CollectionId::try_from(1)?)?;
    let mount = MountId::try_from(1)?;
    model.select_current_page(true);
    model.sort_column(Station, false)?;
    assert_eq!(
        model.current_page_keys(),
        [2417, 2414, 2412, 2408, 2405, 2416]
    );
    model.sort_column(Number, true)?;
    assert_eq!(model.sort_priority(Station), Some((1, Asc)));
    assert_eq!(model.sort_priority(Number), Some((2, Asc)));
    assert_eq!(
        model.current_page_keys(),
        [2405, 2408, 2412, 2414, 2417, 2407]
    );
    model.filter("沒有匹配的印件")?;
    assert_eq!(model.table_spec(mount).total_rows, 0);
    assert_eq!(model.table_spec(mount).page_count, 1);
    assert_eq!(model.table_spec(mount).active_sorts, 2);
    model.filter("")?;
    assert_eq!(
        model.current_page_keys(),
        [2405, 2408, 2412, 2414, 2417, 2407]
    );
    model.show_column(Station, false)?;
    assert_eq!(model.sort_priority(Station), None);
    assert_eq!(model.sort_priority(Number), Some((1, Asc)));
    assert_eq!(
        model.current_page_keys(),
        [2405, 2406, 2407, 2408, 2409, 2410]
    );
    assert!(model.sort_column(Station, true).is_err());
    assert_eq!(model.table_spec(mount).visible_columns, 3);
    model.sort_column(Number, true)?;
    assert_eq!(model.sort_priority(Number), Some((1, Desc)));
    model.sort_column(Number, true)?;
    assert_eq!(model.table_spec(mount).active_sorts, 0);
    assert_eq!(
        model.current_page_keys(),
        [2418, 2417, 2416, 2415, 2414, 2413]
    );
    assert_eq!(model.summary().selected, 5);
    Ok(())
}

/// <summary>換位與縮放頁長保留當前紀錄。拒絕隱藏、搬移固定欄及無效頁長。</summary>
#[test]
fn layout_and_pagination() -> Result<(), BricksError> {
    let mut model = RecordsModel::new(CollectionId::try_from(2)?)?;
    model.page = 1;
    model.show_column(Owner, false)?;
    model.move_data_column(Station, Title)?;
    assert!(model.visible_columns().eq([Number, Station, Title]));
    assert!(model.show_column(Number, false).is_err());
    assert!(model.move_data_column(Number, Title).is_err());
    assert!(model.move_data_column(Title, Number).is_err());
    assert!(model.move_data_column(Owner, Title).is_err());
    for size in [0, 7, usize::MAX] {
        assert!(model.change_page_size(size).is_err());
    }
    assert_eq!((model.page, model.page_size), (1, 6));
    model.change_page_size(3)?;
    assert_eq!((model.page, model.page_count()), (2, 5));
    for mode in [
        RecordViewMode::CardGrid,
        RecordViewMode::Table,
        RecordViewMode::List,
    ] {
        model.set_view_mode(mode);
        assert_eq!(model.current_page_keys(), [2412, 2411, 2410, 0, 0, 0]);
    }
    model.page = 4;
    model.change_page_size(6)?;
    assert_eq!(model.page, 2);
    assert_eq!(model.current_page_keys(), [2406, 2405, 0, 0, 0, 0]);
    model.show_column(Owner, true)?;
    model.move_data_column(Station, Owner)?;
    assert!(model.visible_columns().eq([Number, Title, Station, Owner]));
    Ok(())
}

/// <summary>資料來源撤銷所有鍵時，不得在拒絕的排序操作後留下新圖示或新方向。</summary>
#[test]
fn rejected_order_keeps_grid_and_rows() -> Result<(), BricksError> {
    let mut model = RecordsModel::new(CollectionId::try_from(3)?)?;
    model.sort_column(Station, false)?;
    model.page = 1;
    let before = model.current_page_keys();
    model.store.publish_collection(&[])?;
    assert!(model.sort_column(Number, true).is_err());
    assert!(model.show_column(Station, false).is_err());
    assert!(model.toggle_sort().is_err());
    assert!(model.visible_columns().eq([Number, Title, Owner, Station]));
    assert_eq!(model.sort_priority(Station), Some((1, Asc)));
    assert_eq!(model.sort_priority(Number), None);
    assert!(model.newest_first);
    assert_eq!(model.page, 1);
    assert_eq!(model.current_page_keys(), before);
    Ok(())
}

/// <summary>以逐欄穩定排序作參考，從最後順位向上套用，與產品使用的一次性多鍵比較分開。</summary>
fn expected_keys(
    query: &str,
    newest: bool,
    sorts: &[(bricks_components::RecordColumn, bool)],
) -> Vec<u32> {
    use bricks_components::apps::{PrintRecord, RECORD_FIXTURES};
    let mut data = RECORD_FIXTURES
        .into_iter()
        .filter(|r| {
            r.title.contains(query) || r.owner.contains(query) || r.id.to_string().contains(query)
        })
        .collect::<Vec<_>>();
    data.sort_by_key(|r| r.id);
    if newest {
        data.reverse();
    }
    for &(col, asc) in sorts.iter().rev() {
        let key = |row: &PrintRecord| match col {
            Number => row.id.to_string(),
            Title => row.title.to_owned(),
            Owner => row.owner.to_owned(),
            Station => match row.station_id {
                0 => "南區",
                7 => "河東區",
                8 => "港區",
                _ => "未指定",
            }
            .to_owned(),
        };
        if asc {
            data.sort_by_cached_key(key);
        } else {
            data.sort_by_cached_key(|r| std::cmp::Reverse(key(r)));
        }
    }
    data.iter().map(|r| r.id).collect()
}

/// <summary>固定種子重播多鍵排序、搜尋、隱藏、顯示和分頁。每步逐頁對照，含同名、空結果、停用與尾頁。</summary>
#[test]
fn replay_mixed_table_commands() -> Result<(), BricksError> {
    use bricks_components::RecordColumn;
    const QUERIES: [&str; 8] = ["", "24", "241", "海", "月光", "2414", "無結果", ""];
    let mount = MountId::try_from(11)?;
    for seed in 1..=100_u64 {
        let mut state = seed;
        let mut model = RecordsModel::new(CollectionId::try_from(seed)?)?;
        model.select_current_page(true);
        let mut newest = true;
        let mut visible = [true; 4];
        let mut sorts: Vec<(RecordColumn, bool)> = Vec::new();
        let mut query = "";
        for step in 0..200 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let event = (state >> 32) as usize;
            let index = (event >> 4) % 4;
            let col = RecordColumn::ALL[index];
            match event % 10 {
                0 => {
                    model.toggle_sort()?;
                    sorts.clear();
                    newest = !newest;
                }
                1 | 2 => {
                    query = QUERIES[(event >> 8) % QUERIES.len()];
                    model.filter(query)?;
                }
                3 if index != 0 => {
                    visible[index] = !visible[index];
                    model.show_column(col, visible[index])?;
                    sorts.retain(|(field, _)| *field != col);
                }
                4 => model.change_page_size(1 + (event >> 8) % 6)?,
                5 => {
                    model.reset_columns_sort()?;
                    sorts.clear();
                }
                _ => {
                    let additive = event % 10 != 6;
                    let result = model.sort_column(col, additive);
                    if visible[index] {
                        result?;
                        let position = sorts.iter().position(|(c, _)| *c == col);
                        let previous = position.map(|i| sorts[i].1);
                        if additive {
                            if let Some(i) = position {
                                sorts.remove(i);
                            }
                        } else {
                            sorts.clear();
                        }
                        if previous != Some(false) {
                            let rank = if additive {
                                position.unwrap_or(sorts.len())
                            } else {
                                0
                            };
                            sorts.insert(rank, (col, previous.is_none()));
                        }
                    } else {
                        assert!(result.is_err());
                    }
                }
            }
            let expected = expected_keys(query, newest, &sorts);
            let spec = model.table_spec(mount);
            assert_eq!(spec.total_rows, expected.len());
            assert_eq!(usize::from(spec.active_sorts), sorts.len());
            assert_eq!(
                usize::from(spec.visible_columns),
                visible.iter().filter(|&&v| v).count()
            );
            assert_eq!(
                spec.page_count,
                expected.len().div_ceil(model.page_size).max(1)
            );
            assert_eq!(model.store.selected_count(), 5);
            let mut observed = Vec::new();
            for page in 0..spec.page_count {
                model.page = page;
                let (rows, n) = model.current_page_slice();
                assert!(
                    rows.iter()
                        .map(|r| r.id)
                        .eq(model.current_page_keys()[..n].iter().copied())
                );
                observed.extend(rows.iter().map(|r| r.id));
            }
            assert_eq!(observed, expected, "seed={seed}, step={step}");
        }
    }
    Ok(())
}
