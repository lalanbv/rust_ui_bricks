//! 由已知印件鍵獨立重建一百二十八種的搜尋和篩選組合，包含沒有任何符合印件的條件。
use bricks_components::{RecordColumn, RecordFacet, RecordFilters, apps::RecordsModel};
use bricks_tokens::{BricksError, CollectionId, MountId};

/// <summary>以印件編號獨立驗算所有三區兩狀態組合，逐頁檢查選取與匯出是否守恆。</summary>
#[test]
fn all_facets_with_search_and_sort() -> Result<(), BricksError> {
    let mut model = RecordsModel::new(CollectionId::try_from(1)?)?;
    model.select_current_page(true);
    model.change_page_size(3)?;
    model.sort_column(RecordColumn::Number, false)?;
    for mask in 0u8..32 {
        let mut filters = RecordFilters::default();
        for (i, facet) in RecordFacet::ALL.into_iter().enumerate() {
            let active = mask & (1 << i) != 0;
            filters = filters.with(facet, active);
            let chip = filters.chip(facet, MountId::try_from(1)?);
            assert_eq!(chip.pressed, active);
            let change = chip
                .choice(false)
                .activate()
                .ok_or_else(|| BricksError::invalid("test.filter_choice"))?;
            assert_eq!(change.desired, !active);
            assert!(!chip.choice(true).accepts(change));
            assert!(
                !filters
                    .with(facet, !active)
                    .chip(facet, chip.mount)
                    .choice(false)
                    .accepts(change)
            );
        }
        for query in ["", " 241 ", "2407", "99"] {
            model.apply_filters(query, filters)?;
            assert_eq!(model.filters(), filters);
            assert_eq!(model.page, 0);
            let expected = (2405u32..=2418)
                .filter(|id| {
                    let area = match id {
                        2417 | 2414 | 2412 | 2408 | 2405 => 1,
                        2416 | 2413 | 2410 | 2407 => 2,
                        _ => 4,
                    };
                    let status = if matches!(id, 2414 | 2407) { 16 } else { 8 };
                    (mask & 7 == 0 || mask & area != 0)
                        && (mask & 24 == 0 || mask & status != 0)
                        && id.to_string().contains(query.trim())
                })
                .collect::<Vec<_>>();
            let selected = |id: &&u32| [2418, 2417, 2416, 2415, 2413].contains(id);
            let inside = expected.iter().filter(selected).count();
            for id in 2404..=2419 {
                assert_eq!(model.result_contains(id), expected.contains(&id));
            }
            assert_eq!(model.page_count(), expected.len().div_ceil(3).max(1));
            for page in 0..model.page_count() {
                model.page = page;
                let visible = &expected[page * 3..((page + 1) * 3).min(expected.len())];
                assert!(
                    model
                        .current_page_slice()
                        .0
                        .iter()
                        .map(|r| r.id)
                        .eq(visible.iter().copied()),
                    "mask={mask} query={query} page={page}"
                );
                let counts = model.scope_counts();
                assert_eq!(counts.matched, expected.len());
                assert_eq!(
                    counts.eligible,
                    expected
                        .iter()
                        .filter(|id| !matches!(id, 2414 | 2407))
                        .count()
                );
                assert_eq!(counts.on_page, visible.iter().filter(selected).count());
                assert_eq!(counts.other_pages, inside - counts.on_page);
                assert_eq!(counts.hidden, 5 - inside);
                assert_eq!(counts.warning().is_some(), inside != 5);
                assert_eq!(
                    counts.other_pages + counts.hidden,
                    model.prepare_export().off_page_count
                );
                assert_eq!(model.prepare_export().ready_count, 5);
                assert_eq!(
                    model.summary().empty.is_some(),
                    visible.iter().all(|id| matches!(id, 2414 | 2407))
                );
            }
        }
    }
    Ok(())
}

/// <summary>編輯關鍵字只更動搜尋。拒絕新順序時保留已發布的條件、頁碼及資料。</summary>
#[test]
fn failed_filter_keeps_snapshot() -> Result<(), BricksError> {
    let mut model = RecordsModel::new(CollectionId::try_from(2)?)?;
    let harbor = RecordFilters::default().with(RecordFacet::Harbor, true);
    model.apply_filters("南境", harbor)?;
    assert_eq!(model.scope_counts().matched, 0);
    model.filter("")?;
    model.change_page_size(3)?;
    model.page = 1;
    let before = model.current_page_keys();
    model.store.publish_collection(&[])?;
    assert!(model.apply_filters("", RecordFilters::default()).is_err());
    assert_eq!(model.filters(), harbor);
    assert_eq!(model.scope_counts().matched, 5);
    assert_eq!(model.page, 1);
    assert_eq!(model.current_page_keys(), before);
    Ok(())
}
