//! 用公開資料介面重播原始列表契約。參考模型與實際排序和選取各自維護狀態。
use bricks_list_data::{ColumnPin, ListStore, TableEngine};
use bricks_tokens::{BricksError, CollectionId, RequestId};
type Result = core::result::Result<(), BricksError>;

/// <summary>LIST-20。套用新順序與變更頁長回首頁，重新讀取和單純調整顯隱都不重設位置。</summary>
#[test]
fn reset_sort_is_a_new_order() -> Result {
    let mut grid = TableEngine::<2, 2>::new(2);
    grid.register_column(1, true, false, true, ColumnPin::Left)?;
    grid.register_column(2, true, true, true, ColumnPin::None)?;
    grid.set_total_rows(21);
    grid.toggle_sort(2, false)?;
    grid.set_page_index(4);
    grid.set_column_visible(2, false)?;
    assert_eq!(grid.pagination().page_index, 4);
    assert_eq!(grid.sorts().len(), 1);
    grid.clear_sorts();
    assert_eq!(grid.pagination().page_index, 0, "清除生效排序後要回首頁");
    grid.set_page_index(4);
    let before = grid.state_revision();
    grid.clear_sorts();
    assert_eq!(grid.state_revision(), before);
    Ok(())
}

/// <summary>LIST-20。新頁長回到第一頁。總數減少只校正一次，重播不觸發第二次。</summary>
#[test]
fn size_and_correction_do_not_share_a_policy() -> Result {
    let mut grid = TableEngine::<1, 1>::new(2);
    grid.set_total_rows(21);
    grid.set_page_index(4);
    grid.set_page_size(3)?;
    assert_eq!(grid.pagination().page_index, 0, "頁長改變要重設位置");
    grid.set_page_index(4);
    grid.set_total_rows(8);
    assert_eq!(grid.pagination().page_index, 2);
    let before = grid.state_revision();
    grid.set_total_rows(8);
    grid.set_page_size(3)?;
    assert_eq!(grid.state_revision(), before);
    Ok(())
}

/// <summary>LIST-22、INV-34。未分配的請求號不能取代合法在途查詢。</summary>
#[test]
fn invalid_request_preserves_the_active_query() -> Result {
    let mut store = ListStore::<u32, 3>::new(CollectionId::try_from(1)?);
    let original = store.try_begin_query(RequestId::try_from(1)?, true)?;
    assert!(
        store.try_begin_query(RequestId::INVALID, true).is_err(),
        "無效請求取代了合法工作"
    );
    assert_eq!(store.current_query(), Some(original));
    assert!(store.accept_query_result(original, &[(1, true)], &[1])?);
    Ok(())
}

/// <summary>LIST-10。延伸到邊界停在原列，不能反覆翻轉已選範圍。停用列可取得鍵盤焦點但不改變選取。</summary>
#[test]
fn extending_at_a_boundary_does_not_undo_selection() -> Result {
    use bricks_list_data::ListNavKey::*;
    let mut store = ListStore::<u32, 3>::new(CollectionId::try_from(2)?);
    store.publish_collection(&[(1, true), (2, false), (3, true)])?;
    store.publish_order(&[1, 2, 3])?;
    store.set_current(Some(3));
    store.handle_key(ToggleCurrent);
    let before = store.selection_revision();
    assert_eq!(store.handle_key(ExtendDown), Some(3));
    assert_eq!(store.selection_revision(), before, "邊界按鍵反轉了選取");
    assert_eq!(store.handle_key(ExtendUp), Some(2));
    assert_eq!(store.selection_revision(), before);
    assert_eq!(store.handle_key(ExtendUp), Some(1));
    assert_eq!(store.selected_count(), 2);
    Ok(())
}

/// <summary>LIST-03、LIST-10。外部工具列、編輯器、組字均不消費列表命令。刪除後按舊順序尋找存活列。</summary>
#[test]
fn focus_and_activation_are_not_checkboxes() -> Result {
    use bricks_list_data::{
        Continuity, ListCommand::*, ListFocus::*, ListInput, ListNavKey, ListOutcome,
        SelectionScope,
    };
    let mut s = ListStore::<u32, 6>::new(CollectionId::try_from(1)?);
    s.publish_collection(&[(1, true), (2, true), (3, true), (4, true)])?;
    s.publish_order(&[1, 2, 3, 4])?;
    s.set_current(Some(2));
    assert!(s.toggle_row(4, false));
    s.set_focus(Outside)?;
    let input = ListInput {
        activation_registered: true,
        ..Default::default()
    };
    let command = SelectAll(SelectionScope::CurrentPage);
    assert_eq!(s.list_input(input, command, &[1, 2])?, ListOutcome::Ignored);
    assert_eq!(s.current_row(), Some(2));
    s.set_focus(Row(1))?;
    for guard in [
        ListInput {
            composing: true,
            ..input
        },
        ListInput {
            editing: true,
            ..input
        },
    ] {
        for cmd in [
            Activate,
            Navigate(ListNavKey::Down),
            command,
            ExtendHere,
            Escape,
        ] {
            assert_eq!(s.list_input(guard, cmd, &[1, 2])?, ListOutcome::Ignored);
        }
    }
    assert_eq!((s.current_row(), s.focus()), (Some(2), Row(1)));
    assert_eq!(s.prepare_action_ticket(&[]).ready_count, 1);
    assert_eq!(
        s.list_input(input, Activate, &[])?,
        ListOutcome::Activate(1)
    );
    assert!(!s.is_selected(1));
    s.list_input(input, command, &[1, 2])?;
    assert_eq!(s.selected_count(), 3);
    s.set_focus(Row(2))?;
    s.publish_collection(&[(4, true), (1, true), (5, true), (3, true)])?;
    assert_eq!(s.focus(), Row(3));
    s.publish_order(&[4, 5, 1])?;
    assert_eq!(s.focus(), Row(4));
    s.publish_order(&[5, 1])?;
    assert_eq!(s.focus(), Row(5));
    s.publish_order(&[5])?;
    assert_eq!(s.focus(), Row(5));
    s.publish_snapshot(&[(5, true)], Continuity::Replacement)?;
    assert_eq!(s.focus(), Fallback);
    s.close();
    assert_eq!(s.focus(), Outside);
    Ok(())
}

use bricks_list_data::{HeaderCheckState::*, TreeLink, TreeSelection::*};
/// <summary>以布林標記代表仍有未知分支，不為尚未載入的資料保留列鍵。</summary>
fn link(key: u32, parent: Option<u32>, incomplete: bool) -> TreeLink<u32> {
    TreeLink {
        key,
        parent,
        incomplete,
    }
}

/// <summary>LC-41、LIST-E、LIST-11、INV-31、INV-35。先選父列與已載入的可用子列，延遲資料抵達不派生新選取。</summary>
#[test]
fn lazy_children_never_inherit_a_past_command() -> Result {
    let mut s = ListStore::<u32, 6>::new(CollectionId::try_from(1)?);
    s.publish_collection(&[(1, true), (2, true), (3, false)])?;
    let tree = s.bind_tree(
        &[
            link(1, None, true),
            link(2, Some(1), false),
            link(3, Some(1), false),
        ],
        2,
    )?;
    let rev = s.selection_revision();
    s.check_branch(&tree, 1, true, Cascade)?;
    assert_eq!(s.selection_revision(), rev + 1);
    let state = tree.check(&s, 1, Cascade)?;
    assert!(state.incomplete && state.checked);
    assert_eq!(state.state, Checked);
    assert!(s.is_selected(1) && s.is_selected(2) && !s.is_selected(3));
    s.publish_collection(&[(1, true), (2, true), (3, false), (4, true)])?;
    assert!(s.check_branch(&tree, 1, false, Cascade).is_err());
    let tree = s.bind_tree(
        &[
            link(1, None, false),
            link(2, Some(1), false),
            link(3, Some(1), false),
            link(4, Some(1), false),
        ],
        2,
    )?;
    let state = tree.check(&s, 1, Cascade)?;
    assert!(!state.incomplete);
    assert_eq!(state.state, Indeterminate);
    assert_eq!(s.selection_revision(), rev + 1);
    assert!(!s.is_selected(4));
    let ticket = s.prepare_action_ticket(&[]);
    assert_eq!((ticket.ready_count, ticket.excluded_disabled_count), (2, 0));
    s.check_branch(&tree, 4, true, Cascade)?;
    assert_eq!(tree.check(&s, 1, Cascade)?.state, Checked);
    assert_eq!(s.selected_count(), 3);
    s.check_branch(&tree, 2, false, Cascade)?;
    assert_eq!(s.selected_count(), 1);
    assert!(s.is_selected(4));
    assert!(!tree.check(&s, 1, Cascade)?.checked);
    s.check_branch(&tree, 1, true, Independent)?;
    assert_eq!(s.selected_count(), 2);
    assert!(!s.is_selected(2));
    Ok(())
}

/// <summary>LIST-06、LIST-29、INV-33。錯誤拓撲不覆蓋舊索引，核取後停用的節點在串聯中保持原狀。</summary>
#[test]
fn tree_rejects_cycles_and_orders_siblings_atomically() -> Result {
    use bricks_list_data::ListNavKey::{Down, Home};
    let mut s = ListStore::<u32, 6>::new(CollectionId::try_from(1)?);
    s.publish_collection(&[(1, true), (2, true), (3, true), (4, true), (5, true)])?;
    assert!(s.toggle_row(4, false));
    s.publish_collection(&[(1, true), (2, true), (3, true), (4, false), (5, true)])?;
    let links = [
        link(1, None, false),
        link(2, Some(1), false),
        link(3, Some(2), true),
        link(4, Some(1), false),
        link(5, None, false),
    ];
    let tree = s.bind_tree(&links, 3)?;
    assert!(tree.check(&s, 1, Cascade)?.incomplete);
    assert_eq!(s.bind_tree(&links, 2).unwrap_err().code, "list.tree_depth");
    for (replacement, code) in [
        (link(1, Some(3), false), "list.tree_cycle"),
        (link(2, None, false), "list.tree_duplicate_parent"),
        (link(1, Some(99), false), "list.tree_missing"),
    ] {
        let mut broken = links;
        broken[0] = replacement;
        assert_eq!(s.bind_tree(&broken, 5).unwrap_err().code, code);
    }
    let rev = s.order_revision();
    assert!(s.order_tree(&tree, &[1, 1, 2, 3, 4]).is_err());
    assert_eq!(s.order_revision(), rev);
    s.order_tree(&tree, &[5, 4, 3, 2, 1])?;
    for (i, key) in [5, 1, 4, 2, 3].into_iter().enumerate() {
        assert_eq!(s.handle_key(if i == 0 { Home } else { Down }), Some(key));
    }
    s.check_branch(&tree, 3, true, Cascade)?;
    assert_eq!(s.selected_count(), 4);
    s.check_branch(&tree, 1, false, Cascade)?;
    assert!(s.is_selected(4));
    assert_eq!(s.selected_count(), 1);
    assert_eq!(s.prepare_action_ticket(&[]).excluded_disabled_count, 1);
    assert_eq!(s.prepare_action_ticket(&[]).ready_count, 0);
    assert!(s.check_branch(&tree, 4, false, Cascade).is_err());
    Ok(())
}
use bricks_list_data::{
    ColumnKey, ComparatorId, NullOrder, SortExecution, SortKind, SortRule, SortValue, TimeUnit,
};
const LOCAL: SortExecution = SortExecution::Local { complete: true };

/// <summary>LC-42、LIST-14、LIST-15。明確指定比較語系版本，測試混合數值精度、時間單位、缺值方向與空字串。</summary>
#[test]
fn typed_sort_orders_nulls_numbers_and_localized_text() -> Result {
    use SortValue::*;
    let mut grid = TableEngine::<1, 1>::new(2);
    grid.register_column(1, true, true, true, ColumnPin::None)?;
    grid.toggle_sort(1, false)?;
    let data = [
        Null,
        Text(""),
        Bytes(&[]),
        Real(9_007_199_254_740_992.),
        Integer(9_007_199_254_740_993),
        Time(2, TimeUnit::Seconds),
        Time(1200, TimeUnit::Milliseconds),
        Real(-1.1),
        Integer(-1),
        Text("z"),
        Text("A"),
        Text("a"),
        Time(2_000_000, TimeUnit::Microseconds),
    ];
    let rule = SortRule {
        comparator: ComparatorId {
            locale: "en",
            version: 2,
        },
        compare_text: |a, b| {
            a.bytes()
                .map(|c| c.to_ascii_lowercase())
                .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
        },
        ..SortRule::new(SortKind::Mixed)
    };
    let mut order = [11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 12];
    let spec = grid.sort_spec(LOCAL, |_| Some(rule))?;
    spec.order_indices(&mut order, |i| i, |i, _| data[i])?;
    assert_eq!(order, [7, 8, 3, 4, 6, 5, 12, 1, 10, 11, 9, 2, 0]);
    grid.toggle_sort(1, false)?;
    let spec = grid.sort_spec(LOCAL, |_| Some(rule))?;
    spec.order_indices(&mut order, |i| i, |i, _| data[i])?;
    assert_eq!(order, [2, 9, 10, 11, 1, 5, 12, 6, 4, 3, 8, 7, 0]);
    let spec = grid.sort_spec(LOCAL, |_| {
        Some(SortRule {
            nulls: NullOrder::First,
            ..rule
        })
    })?;
    spec.order_indices(&mut order, |i| i, |i, _| data[i])?;
    assert_eq!(order[0], 0);
    assert_eq!(spec.keys().next().unwrap().rule.comparator.version, 2);
    for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            spec.order_indices(&mut [0], |i| i, |_, _| Real(x))
                .unwrap_err()
                .code,
            "list.sort_non_finite"
        );
    }
    let invalid = grid.sort_spec(LOCAL, |_| {
        Some(SortRule {
            compare_text: |a, b| {
                if a == b {
                    std::cmp::Ordering::Equal
                } else {
                    std::cmp::Ordering::Less
                }
            },
            ..rule
        })
    })?;
    assert_eq!(
        invalid
            .order_indices(&mut [1, 9], |i| i, |i, _| data[i])
            .unwrap_err()
            .code,
        "list.comparator_contract"
    );
    assert!(!format!("{:?}", Text("敏感值")).contains("敏感值"));
    Ok(())
}

/// <summary>LC-42、LIST-16。響應式隱藏保留排序條件，結構移除、供應者不支援與不完整的本地排序分別拒收。</summary>
#[test]
fn remote_keeps_provider_order_and_rejects_missing_schema() -> Result {
    let mut grid = TableEngine::<2, 2>::new(3);
    for col in [1, 2] {
        grid.register_column(col, true, true, true, ColumnPin::None)?;
    }
    grid.toggle_sort(1, false)?;
    grid.set_column_visible(1, false)?;
    let rule = SortRule::new(SortKind::Numeric);
    assert_eq!(
        grid.sort_spec(LOCAL, |_| None).unwrap_err().code,
        "list.sort_schema_changed"
    );
    assert_eq!(
        grid.sort_spec(SortExecution::Remote, |_| Some(rule))
            .unwrap_err()
            .code,
        "list.sort_unsupported"
    );
    assert_eq!(
        grid.sort_spec(SortExecution::Local { complete: false }, |_| Some(rule))
            .unwrap_err()
            .code,
        "list.sort_incomplete"
    );
    let spec = grid.sort_spec(SortExecution::Remote, |_| {
        Some(SortRule {
            remote_supported: true,
            ..rule
        })
    })?;
    assert_eq!(spec.keys().next().unwrap().column, ColumnKey(1));
    for input in [[2, 0, 3, 1], [0, 1, 2, 3]] {
        let mut order = input;
        spec.order_indices(
            &mut order,
            |i| [5, 7, 2, 1][i],
            |_, _| panic!("不能讀取遠端欄位重排"),
        )?;
        assert_eq!(order, input);
    }
    assert!(
        spec.order_indices(&mut [1, 2, 1], |i| i, |_, _| SortValue::Null)
            .is_err()
    );
    Ok(())
}

/// <summary>LIST-14、LIST-32、INV-33。獨立插入排序逐步比對三欄優先序、取消、多鍵替換和任意上輪排列。</summary>
#[test]
fn independent_insertion_sort_matches_multi_column_orders() -> Result {
    let mut grid = TableEngine::<3, 3>::new(7);
    for id in 1..=3 {
        grid.register_column(id, true, true, true, ColumnPin::None)?;
    }
    let mut state = 0xa11c_e55du32;
    let mut next = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        state as usize
    };
    let values = std::array::from_fn::<_, 31, _>(|_| {
        std::array::from_fn::<_, 3, _>(|_| (next() % 4) as i64)
    });
    let mut conditions: Vec<(usize, bool)> = Vec::new();
    let mut actual = [0usize; 31];
    for (i, v) in actual.iter_mut().enumerate() {
        *v = i;
    }
    for step in 0..1024 {
        let col = next() % 3;
        let append = next() % 7 != 0;
        let old = conditions.iter().position(|c| c.0 == col);
        let desc = old.is_some_and(|pos| conditions[pos].1);
        if !append {
            conditions.clear();
        } else if let Some(pos) = old {
            conditions.remove(pos);
        }
        if !desc {
            conditions.insert(
                if append {
                    old.unwrap_or(conditions.len())
                } else {
                    0
                },
                (col, old.is_some()),
            );
        }
        grid.toggle_sort(1 + col as u32, append)?;
        let spec = grid.sort_spec(LOCAL, |_| Some(SortRule::new(SortKind::Numeric)))?;
        actual.rotate_left(next() % 31);
        let mut expected = Vec::<usize>::new();
        for &index in &actual {
            let pos = expected
                .iter()
                .position(|&other| {
                    for &(key, rev) in &conditions {
                        let a = values[index][key];
                        let b = values[other][key];
                        if a != b {
                            return (a < b) != rev;
                        }
                    }
                    !conditions.is_empty() && index < other
                })
                .unwrap_or(expected.len());
            expected.insert(pos, index);
        }
        spec.order_indices(
            &mut actual,
            |i| i,
            |i, c| SortValue::Integer(values[i][c.0 as usize - 1]),
        )?;
        assert_eq!(actual.as_slice(), expected, "step {step}");
    }
    Ok(())
}

use bricks_list_data::{AppliedFilterSet, FilterOwnership, Join, ValueOrder};
type Filters = AppliedFilterSet<u32, 2, 4>;
/// <summary>LIST-17、LIST-18、LIST-20、INV-34。集合及欄位順序正規化，無變更不取請求號，新條件從根頁開始。</summary>
#[test]
fn normalized_filters_own_exactly_one_request() -> Result {
    let mut store = ListStore::<u32, 4>::new(CollectionId::try_from(1)?);
    store.publish_collection(&[(1, true), (2, true)])?;
    store.publish_order(&[1, 2])?;
    store.toggle_row(1, false);
    let original = store.condition_revision();
    let selection = store.selection_revision();
    let empty = Filters::new(Join::All);
    let mut initial = empty;
    initial.replace(2, Join::Any, ValueOrder::Set, &[8, 2, 5, 2])?;
    initial.replace(1, Join::All, ValueOrder::Sequence, &[9, 1])?;
    let mut draft = store.bind_filters(FilterOwnership::Local, initial, empty)?;
    draft.reset()?;
    assert_eq!(draft.applied(), &empty);
    assert!(store.current_query().is_none());
    assert_eq!(store.condition_revision(), original);
    let first = draft
        .apply(&mut store, None, |_| true, || RequestId::try_from(20))?
        .unwrap();
    assert_eq!(first.condition_revision, original + 1);
    let mut reordered = empty;
    reordered.replace(1, Join::All, ValueOrder::Sequence, &[9, 1])?;
    reordered.replace(2, Join::Any, ValueOrder::Set, &[2, 5, 8])?;
    let revision = draft.revision();
    draft.edit(reordered)?;
    assert_eq!(draft.revision(), revision);
    assert_eq!(
        draft.apply(&mut store, None, |_| true, || panic!("相同內容不取請求"))?,
        None
    );
    assert_eq!(store.current_query(), Some(first));
    assert!(initial.matches(|clause| if clause.column() == 1 {
        clause.values().copied().eq([9, 1])
    } else {
        clause.matches(|v| *v == 5)
    }));
    assert!(!initial.matches(|c| c.column() == 1));
    assert!(
        reordered
            .replace(3, Join::All, ValueOrder::Set, &[1])
            .is_err()
    );
    assert!(
        reordered
            .replace(1, Join::All, ValueOrder::Set, &[1, 2, 3, 4, 5])
            .is_err()
    );
    assert_eq!(initial, reordered);
    reordered.replace(1, Join::All, ValueOrder::Sequence, &[1, 9])?;
    draft.edit(reordered)?;
    assert!(
        draft
            .apply(
                &mut store,
                None,
                |c| c != 2,
                || panic!("結構移除不可發請求")
            )
            .is_err()
    );
    assert_eq!(draft.applied(), &initial);
    assert_eq!(store.current_query(), Some(first));
    let ticket = draft
        .apply(&mut store, None, |_| true, || RequestId::try_from(21))?
        .unwrap();
    assert!(!store.accept_query_result(first, &[], &[])?);
    assert!(store.accept_query_result(ticket, &[(1, true), (2, true)], &[2, 1])?);
    assert_eq!(store.selection_revision(), selection);
    draft.clear()?;
    assert_eq!(draft.editing(), &empty);
    draft.cancel()?;
    assert_eq!(draft.editing(), &reordered);
    draft.reset()?;
    assert_eq!(draft.editing(), &initial);
    assert_eq!(draft.applied(), &reordered);
    Ok(())
}

/// <summary>LIST-17、LIST-36。核准者拒絕、同值重編及同鍵重掛分別驗證，記錄不含篩選值。</summary>
#[test]
fn controlled_rejection_preserves_draft_and_retires_old_authority() -> Result {
    let mut store = ListStore::<u32, 4>::new(CollectionId::try_from(2)?);
    let base = Filters::new(Join::Any);
    let mut values = base;
    values.replace(1, Join::Any, ValueOrder::Set, &[938471])?;
    values.replace(2, Join::All, ValueOrder::Set, &[7, 8])?;
    assert!(values.matches(|c| c.column() == 2));
    let mut draft = store.bind_filters(FilterOwnership::Controlled, base, base)?;
    draft.edit(values)?;
    let rejected = draft.propose(&store)?.unwrap();
    assert!(!format!("{rejected:?}").contains("938471"));
    assert_eq!(
        draft.apply(
            &mut store,
            Some((rejected, false)),
            |_| true,
            || panic!("拒絕不發請求")
        )?,
        None
    );
    assert_eq!(draft.editing(), &values);
    assert_eq!(draft.applied(), &base);
    let late = draft.propose(&store)?.unwrap();
    draft.clear()?;
    draft.edit(values)?;
    assert_eq!(
        draft
            .apply(&mut store, Some((late, true)), |_| true, || panic!())
            .unwrap_err()
            .code,
        "list.stale_filter"
    );
    assert!(
        draft
            .apply(&mut store, None, |_| true, || panic!())
            .is_err()
    );
    let current = draft.propose(&store)?.unwrap();
    assert!(
        draft
            .apply(
                &mut store,
                Some((current, true)),
                |_| true,
                || RequestId::try_from(1)
            )?
            .is_some()
    );
    let _replacement = store.bind_filters(FilterOwnership::Local, base, values)?;
    assert!(draft.propose(&store).is_err());
    Ok(())
}

/// <summary>API-26、LC-12、LC-40、LIST-I、LIST-26、INV-36。十萬個實際鍵。焦點與核取可分別在掛載範圍外，晚到量測不得令視口回跳。</summary>
#[test]
fn one_hundred_thousand_keys_outlive_the_window() -> Result {
    use bricks_list_data::{LogicalRows, RowAccess};
    let keys: Vec<u32> = (1..=100_000).collect();
    let mut scratch = vec![0; keys.len()];
    let mut list = LogicalRows::<_, 2>::new(
        &keys,
        &mut scratch,
        RowAccess::Virtual {
            height: 44,
            overscan: 3,
        },
    )?;
    list.scroll(0, 440)?;
    list.set_checked(10, true)?;
    list.set_checked(90_001, true)?;
    let revision = list.selection_revision();
    assert!(list.set_checked(19, true).is_err());
    assert!(list.focus_key(100_001).is_err());
    let window = list.focus_key(90_000)?;
    assert!(window.range.start_index <= 89_999 && window.range.end_index_exclusive > 89_999);
    assert!(window.range.end_index_exclusive - window.range.start_index <= 18);
    let stale = list.measure(89_999)?;
    let top = list.scroll(0, 440)?;
    assert_eq!(top.range.start_index, 0);
    assert!(top.revision > window.revision);
    assert!(list.measure(89_999).is_err());
    let old = list.measure(9)?;
    let ticket = list.measure(9)?;
    assert!(!list.accept_measurement(old, 12));
    assert!(list.accept_measurement(ticket, 45));
    assert!(!list.accept_measurement(stale, 99));
    assert_eq!(list.measured(), Some((9, 45)));
    assert_eq!(list.window(), top);
    assert_eq!(list.keys(), keys);
    assert_eq!(list.selection_revision(), revision);
    for i in 0..keys.len() {
        let (key, s) = list.at(i).unwrap();
        assert_eq!(
            (key, s.position, s.total),
            (i as u32 + 1, i + 1, keys.len())
        );
        assert_eq!(s.selected, matches!(key, 10 | 90_001));
        assert_eq!(s.focused, key == 90_000);
    }
    assert!(list.at(keys.len()).is_none());
    let bottom = list.scroll(u32::MAX, 440)?;
    assert_eq!(bottom.range.end_index_exclusive, 100_000);
    assert!(list.measured().is_none());
    Ok(())
}

/// <summary>LIST-26。沒有完整虛擬輔助集合能力時明確降為普通分頁，同編號的舊量測不能越過重掛界線。</summary>
#[test]
fn accessible_page_fallback_preserves_logical_positions() -> Result {
    use bricks_list_data::{LogicalRows, RowAccess};
    let access = RowAccess::Paged { size: 2 };
    let keys = [90, 10, 40, 19, 20];
    let mut buf = [0; 5];
    assert!(LogicalRows::<_, 1>::new(&[3, 3], &mut buf, access).is_err());
    assert!(LogicalRows::<_, 1>::new(&keys, &mut buf[..4], access).is_err());
    let old = {
        let mut first = LogicalRows::<_, 1>::new(&keys, &mut buf, access)?;
        first.measure(0)?
    };
    let mut list = LogicalRows::<_, 1>::new(&keys, &mut buf, access)?;
    let fresh = list.measure(0)?;
    assert!(!list.accept_measurement(old, 71));
    assert!(list.accept_measurement(fresh, 36));
    list.set_checked(10, true)?;
    assert!(list.scroll(500, 100).is_err());
    let range = list.focus_key(20)?.range;
    assert_eq!((range.start_index, range.end_index_exclusive), (4, 5));
    let (key, row) = list.at(4).unwrap();
    assert_eq!(
        (key, row.position, row.total, row.focused),
        (20, 5, 5, true)
    );
    assert!(list.at(1).unwrap().1.selected);
    assert_eq!(list.focus_key(10)?.range.start_index, 0);
    assert_eq!(list.focus_key(40)?.range.start_index, 2);
    Ok(())
}

/// <summary>LIST-36。以固定種子重播勾選與取消，啟用診斷不改變識別，私有資料不進入格式化記錄。</summary>
#[test]
fn redacted_diagnostics_do_not_advance_revisions() -> Result {
    use bricks_list_data::{ListFocus, SelectionMode, SelectionScope};
    use bricks_tokens::ActionId;
    let keys = ["private:abc", "private:xyz", "private:def"];
    let mut results = Vec::new();
    for diagnostics in [true, false] {
        let mut s = ListStore::<_, 4>::new(CollectionId::try_from(7)?);
        s.publish_collection(&keys.map(|key| (key, true)))?;
        s.publish_order(&keys)?;
        s.set_focus(ListFocus::Row(keys[2]))?;
        let mut seed = 12345u32;
        let mut trace = Vec::new();
        for _ in 0..128 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let key = keys[seed as usize % keys.len()];
            let proposal = s.propose_selection(key, false, SelectionMode::Multiple)?;
            if diagnostics {
                assert!(!format!("{s:?} {proposal:?} {:?}", s.focus()).contains("private:"));
            }
            s.resolve_selection(proposal, seed & 8 == 0)?;
            let ticket = s.prepare_action_ticket(&keys);
            if diagnostics {
                assert!(!format!("{ticket:?}").contains("private:"));
                if ticket.ready_count > 0 {
                    let action = s.prepare_selection_action(
                        ActionId::try_from(4)?,
                        SelectionScope::All,
                        &keys,
                    )?;
                    assert!(!format!("{action:?}").contains("private:"));
                }
            }
            trace.push((
                s.selection_revision(),
                s.condition_revision(),
                s.focus(),
                keys.map(|k| s.row_semantics(k)),
                ticket.ready_count,
            ));
        }
        results.push(trace);
    }
    assert_eq!(results[0], results[1]);
    assert!(!format!("{:?}", SortRule::new(SortKind::Numeric)).contains("0x"));
    Ok(())
}

/// <summary>LIST-35。固定三位元組輸入以舊讀取器逐一解讀，新命令必須雙方選擇，未知版本或借用舊命令號一律拒收。</summary>
#[test]
fn list_commands_require_negotiated_actions() -> Result {
    use bricks_adapters::list::ListProtocol::*;
    use bricks_list_data::{ListCommand::*, ListNavKey::*, SelectionScope::*};
    let old = Actions.negotiate([1, 0])?;
    assert_eq!(old, Navigation);
    assert_eq!(Navigation.negotiate([1, 1])?, Navigation);
    assert!(Actions.negotiate([2, 0]).is_err());
    let current = Actions.negotiate([1, 1])?;
    for (i, key) in [Up, Down, Home, End, ToggleCurrent, ExtendUp, ExtendDown]
        .into_iter()
        .enumerate()
    {
        let golden = [1, 0, 1 + i as u8];
        assert_eq!(old.decode(golden)?, Navigate(key));
        assert_eq!(current.encode(Navigate(key))?, golden);
    }
    for (i, cmd) in [
        ExtendHere,
        SelectAll(CurrentPage),
        SelectAll(Filtered),
        SelectAll(All),
        Activate,
        Escape,
    ]
    .into_iter()
    .enumerate()
    {
        let golden = [1, 1, i as u8 + 8];
        assert_eq!(current.encode(cmd)?, golden);
        assert_eq!(current.decode(golden)?, cmd);
        assert!(old.encode(cmd).is_err());
        assert!(old.decode(golden).is_err());
        assert!(current.decode([1, 0, golden[2]]).is_err());
    }
    for bad in [[1, 1, 1], [1, 0, 0], [0, 0, 1], [1, 2, 12], [1, 0, 254]] {
        assert!(current.decode(bad).is_err());
    }
    Ok(())
}

/// <summary>LIST-30、LIST-26。五個實際適配器執行相同命令，完整資料與狀態一致，視口依各自宣告能力降級。</summary>
#[test]
fn adapters_project_the_same_selection_and_query() -> Result {
    use bricks_adapters::{
        HostAdapter,
        egui::EguiAdapter,
        gpui::GpuiAdapter,
        gtk4::Gtk4Adapter,
        iced::IcedAdapter,
        list::{ListProtocol, access, publish},
        tauri::TauriBridge,
    };
    use bricks_components::CapabilityFlags;
    use bricks_list_data::{ListInput, RowAccess};
    use bricks_resolve::CatalogCoveragePolicy;
    let w = bricks_tokens::WindowId::try_from(8)?;
    let hosts: [&dyn HostAdapter; 5] = [
        &EguiAdapter::<4>::new(),
        &Gtk4Adapter::<4>::new(),
        &IcedAdapter::new(w),
        &GpuiAdapter::new(w),
        &TauriBridge::<4>::new(w, CatalogCoveragePolicy::RequireFullCatalog),
    ];
    let mut baseline = None;
    let mut fallback = 0;
    for host in hosts {
        let requested = RowAccess::Virtual {
            height: 44,
            overscan: 3,
        };
        let mode = access(host, requested, 15)?;
        if !host
            .capability_record()
            .flags
            .has(CapabilityFlags::VIRTUAL_LIST_A11Y | CapabilityFlags::ACCESSIBILITY_TREE)
        {
            fallback += 1;
            assert_eq!(mode, RowAccess::Paged { size: 15 });
            assert!(access(host, requested, 0).is_err());
        } else {
            assert_eq!(mode, requested);
        }
        let mut list = ListStore::<u64, 4>::new(CollectionId::try_from(7)?);
        list.publish_collection(&[(1, true), (2, false), (3, true)])?;
        list.publish_order(&[1, 2, 3])?;
        list.set_current(Some(1));
        let mut trace = Vec::new();
        for bytes in [[1, 0, 5], [1, 0, 2], [1, 0, 2], [1, 1, 9]] {
            list.list_input(
                ListInput::default(),
                ListProtocol::Actions.decode(bytes)?,
                &[2, 3],
            )?;
            trace.push([publish(&list, 1)?, publish(&list, 2)?, publish(&list, 3)?]);
        }
        let q = list.try_begin_query(RequestId::try_from(8)?, false)?;
        let item = publish(&list, 3)?;
        assert!(item.row.focused && item.row.selected && item.row.loading);
        assert_eq!(item.request, Some(q.request));
        trace.push([publish(&list, 1)?, publish(&list, 2)?, item]);
        if let Some(reference) = &baseline {
            assert_eq!(&trace, reference);
        } else {
            baseline = Some(trace);
        }
    }
    assert!(fallback > 0);
    Ok(())
}

/// <summary>API-30、LC-37、LC-43、LIST-30、INV-34。確認綁定頁面、掛載及資料版次，重載只接續穩定選取，所有待決工作失效。</summary>
#[test]
fn list_reload_rejects_pending_work_and_late_acks() -> Result {
    use bricks_adapters::tauri::{HandshakeRequest, TauriBridge};
    use bricks_list_data::{SelectionMode, SelectionScope};
    use bricks_resolve::{CatalogCoveragePolicy, CatalogVersion};
    use bricks_tokens::{ActionId, EnvironmentRevision, MountId, PublicationId, WindowId};
    let window = WindowId::try_from(8)?;
    let mount = MountId::try_from(1)?;
    let collection = CollectionId::try_from(7)?;
    let setup = |bridge: &mut TauriBridge<2>, n: u8| -> std::result::Result<_, BricksError> {
        let h = bridge.begin_handshake(
            HandshakeRequest {
                protocol_major: 1,
                protocol_minor: 0,
                frontend_catalog: CatalogVersion { major: 1, minor: 0 },
                client_challenge: [n; 32],
                frontend_has_uncovered_entries: false,
            },
            [n + 1; 32],
        )?;
        assert!(
            bridge
                .mount_list::<4>(h.page_id, mount, collection)
                .is_err()
        );
        let publication = PublicationId::try_from(1)?;
        let environment = EnvironmentRevision::try_from(1)?;
        bridge.prepare_publish(publication, environment)?;
        bridge.mark_committing()?;
        bridge.accept_applied_ack(h.page_id, h.page_token, publication, environment)?;
        Ok(h)
    };
    let mut bridge = TauriBridge::<2>::new(window, CatalogCoveragePolicy::RequireFullCatalog);
    let mut twin = TauriBridge::<2>::new(window, CatalogCoveragePolicy::RequireFullCatalog);
    let old = setup(&mut bridge, 1)?;
    let other = setup(&mut twin, 9)?;
    let mut list = bridge.mount_list::<4>(old.page_id, mount, collection)?;
    let _second = twin.mount_list::<4>(other.page_id, mount, collection)?;
    assert!(twin.list_input(other.page_id, &mut list).is_err());
    let core = bridge.list_input(old.page_id, &mut list)?;
    core.publish_collection(&[(1, true), (2, true)])?;
    core.publish_order(&[1, 2])?;
    assert!(core.toggle_row(1, false));
    let before = bridge.publish_row(old.page_id, &mut list, 1)?;
    let newer = bridge.publish_row(old.page_id, &mut list, 1)?;
    assert!(
        bridge
            .accept_row_ack(&mut list, old.page_token, before)
            .is_err()
    );
    bridge.accept_row_ack(&mut list, old.page_token, newer)?;
    assert!(
        bridge
            .accept_row_ack(&mut list, old.page_token, newer)
            .is_err()
    );
    let core = bridge.list_input(old.page_id, &mut list)?;
    let proposal = core.propose_selection(2, false, SelectionMode::Multiple)?;
    let action = ActionId::try_from(1)?;
    // 已交付的值由應用持有，換頁不能讓它重送，也不能撤銷應用端資料。
    let sent = core.prepare_selection_action(action, SelectionScope::All, &[1, 2])?;
    let business = core.deliver_selection_action(sent, action, &[1, 2])?;
    let frozen = core.prepare_selection_action(action, SelectionScope::All, &[1, 2])?;
    let q = core.try_begin_query(RequestId::try_from(2)?, false)?;
    let pending = bridge.publish_row(old.page_id, &mut list, 1)?;
    // LC-44。在另一份同頁資料中填滿選取與查詢槽位。拒收新工作後還要能清除、取消與重新掛載。
    let mut full = bridge.mount_list::<2>(old.page_id, MountId::try_from(99)?, collection)?;
    let items = bridge.list_input(old.page_id, &mut full)?;
    items.publish_collection(&[(7, true), (8, true)])?;
    items.publish_order(&[7, 8])?;
    assert!(items.toggle_row(7, false) && items.toggle_row(8, false));
    items.publish_collection(&[(9, true), (10, true)])?;
    items.publish_order(&[9, 10])?;
    let kept = items.prepare_action_ticket(&[]);
    assert!(!items.toggle_row(9, false));
    assert_eq!(items.prepare_action_ticket(&[]), kept);
    let active = items.try_begin_query(RequestId::try_from(42)?, false)?;
    // 一般更新可取代在途查詢，即使外部編號相同，完整的票仍由內部序號隔開。
    let latest = items.try_begin_query(active.request, false)?;
    assert_ne!(latest, active);
    assert!(!items.accept_query_result(active, &[], &[])?);
    assert!(!items.cancel_query(active));
    // 明確重試不可搶佔正在更新的唯一工作槽。
    assert!(items.retry_query(RequestId::try_from(43)?).is_err());
    assert_eq!(items.current_query(), Some(latest));
    assert!(items.cancel_query(latest));
    items.clear_selection();
    assert!(items.toggle_row(10, false));
    let stale = items.try_begin_query(RequestId::try_from(43)?, false)?;
    let old_row = bridge.publish_row(old.page_id, &mut full, 10)?;
    bridge.on_page_load();
    assert!(bridge.list_input(old.page_id, &mut list).is_err());
    let new = setup(&mut bridge, 4)?;
    bridge.restore_list(new.page_id, &mut list)?;
    bridge.restore_list(new.page_id, &mut full)?;
    assert!(
        bridge
            .accept_row_ack(&mut full, old.page_token, old_row)
            .is_err()
    );
    let items = bridge.list_input(new.page_id, &mut full)?;
    assert!(!items.accept_query_result(stale, &[], &[])?);
    assert!(
        items.current_query().is_none() && items.is_selected(10) && items.selected_count() == 1
    );
    items.close();
    assert!(items.row_semantics(10).is_none());
    assert!(
        bridge
            .accept_row_ack(&mut list, old.page_token, pending)
            .is_err()
    );
    let stable = bridge.publish_row(new.page_id, &mut list, 1)?;
    assert!(stable.publication.row.selected && !stable.publication.row.loading);
    assert_ne!(stable.instance, pending.instance);
    assert_eq!(stable.publication.selection, before.publication.selection);
    let mut wrong = stable;
    wrong.publication.selection += 1;
    assert!(
        bridge
            .accept_row_ack(&mut list, new.page_token, wrong)
            .is_err()
    );
    bridge.accept_row_ack(&mut list, new.page_token, stable)?;
    let core = bridge.list_input(new.page_id, &mut list)?;
    assert!(!core.accept_query_result(q, &[(2, true)], &[2])?);
    // 交付票已被消耗，重載後仍能由應用結案的是下方交付結果。
    assert_eq!(
        business
            .ready_slice()
            .iter()
            .flatten()
            .map(|item| item.key)
            .collect::<Vec<_>>(),
        [1]
    );
    assert!(core.resolve_selection(proposal, true).is_err());
    assert!(
        core.deliver_selection_action(frozen, action, &[1, 2])
            .is_err()
    );
    assert!(core.is_selected(1) && !core.is_selected(2));
    Ok(())
}
