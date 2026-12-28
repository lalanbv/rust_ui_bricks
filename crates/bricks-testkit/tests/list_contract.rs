//! 以公開列表介面驗證集合、選取與查詢之間的交錯。
use bricks_list_data::{ListNavKey, ListStore, SelectionScope};
use bricks_tokens::{BricksError, CollectionId, RequestId};

type Store = ListStore<u32, 4>;

/// <summary>獨立掛載使用相同集合與鍵，避免用不同業務編號掩蓋跨掛載錯誤。</summary>
fn mounted() -> Result<Store, BricksError> {
    let mut s = Store::new(CollectionId::try_from(1)?);
    s.publish_collection(&[(1, true), (2, true), (3, false), (4, true)])?;
    s.publish_order(&[1, 2, 3, 4])?;
    Ok(s)
}

/// <summary>LIST-22、INV-34。同號集合的獨立掛載即使同時查詢，不能接收對方的回覆。</summary>
#[test]
fn matching_identifiers_are_not_authority() -> Result<(), BricksError> {
    let mut a = mounted()?;
    let mut b = mounted()?;
    let req = RequestId::try_from(10)?;
    let foreign = a.begin_query(req);
    let current = b.begin_query(req);
    assert!(!b.accept_query_result(foreign, &[(9, true)], &[9])?);
    assert_eq!(b.current_query(), Some(current));
    assert!(b.accept_query_result(current, &[(8, true)], &[8])?);
    Ok(())
}

/// <summary>API-27、LIST-23。查詢後先有背景更新或排序時，晚到回覆不可跨過基準發布。</summary>
#[test]
fn background_publication_retires_an_older_query() -> Result<(), BricksError> {
    for reorder in [true, false] {
        let mut s = mounted()?;
        let pending = s.begin_query(RequestId::try_from(1)?);
        if reorder {
            s.publish_order(&[4, 3, 2, 1])?;
        } else {
            s.publish_collection(&[(1, true), (2, true), (3, true), (4, true)])?;
        }
        let before = (
            s.order_revision(),
            s.collection_revision(),
            s.current_query(),
        );
        assert!(!s.accept_query_result(pending, &[(27, true)], &[27])?);
        assert_eq!(
            before,
            (
                s.order_revision(),
                s.collection_revision(),
                s.current_query()
            )
        );
        assert_eq!(s.current_query(), None);
    }
    Ok(())
}

/// <summary>INV-33、LIST-01、LIST-K。刪除後即刻收回導覽與錨點。舊分離項不會因整頁全選而改綁新世代。</summary>
#[test]
fn removal_cannot_reanimate_navigation_or_selection() -> Result<(), BricksError> {
    let mut s = mounted()?;
    assert!(s.toggle_row(1, false));
    let revision = s.selection_revision();
    s.publish_collection(&[(2, true), (3, false), (4, true)])?;
    assert_eq!(s.current_row(), None);
    assert_eq!(s.handle_key(ListNavKey::Home), Some(2));
    s.publish_collection(&[(1, true), (2, true), (3, false), (4, true)])?;
    s.publish_order(&[1, 2, 3, 4])?;
    s.select_scope(SelectionScope::CurrentPage, &[1], true);
    assert!(!s.is_selected(1));
    assert_eq!(s.selection_revision(), revision);
    assert_eq!(s.prepare_action_ticket(&[]).excluded_detached_count, 1);
    assert_eq!(s.prune_detached_selections(), 1);
    assert_eq!(s.selection_revision(), revision + 1);
    Ok(())
}

/// <summary>LIST-02、INV-32。重複設定相同的範圍與清空狀態，不得使仍有效的票過期。</summary>
#[test]
fn semantic_noops_leave_revisions_and_tickets_unchanged() -> Result<(), BricksError> {
    let mut s = mounted()?;
    s.select_scope(SelectionScope::CurrentPage, &[1, 3], true);
    let stable = s.prepare_action_ticket(&[1]);
    s.select_scope(SelectionScope::CurrentPage, &[1, 3], true);
    s.select_scope(SelectionScope::CurrentPage, &[3], false);
    assert_eq!(s.prepare_action_ticket(&[1]), stable);
    s.clear_selection();
    let empty = s.selection_revision();
    s.clear_selection();
    assert_eq!(s.selection_revision(), empty);
    Ok(())
}

/// <summary>API-30、LIST-N。滿載時不得為新選取驅逐舊世代。整批操作失敗時舊項和版本完整保留。</summary>
#[test]
fn detached_items_do_not_pay_for_a_new_selection() -> Result<(), BricksError> {
    let mut s = mounted()?;
    s.select_scope(SelectionScope::All, &[], true);
    s.publish_collection(&[(5, true), (6, true)])?;
    let before = s.prepare_action_ticket(&[]);
    s.select_scope(SelectionScope::All, &[], true);
    assert_eq!(s.prepare_action_ticket(&[]), before);
    assert!(s.toggle_row(5, false));
    assert!(!s.toggle_row(6, false));
    assert_eq!(s.selected_count(), 4);
    s.clear_selection();
    assert!(s.toggle_row(6, false));
    Ok(())
}

use bricks_list_data::{
    ContentStatus, Continuity, CursorToken, HeaderCheckState, LoadingKind,
    PageContinuation::{End, More},
    PageMode, ScopeCommand, SelectionChange, SelectionMode,
    SelectionScope::{All, CurrentPage, Filtered},
    TotalHint, compensate_scroll_on_insert, compute_virtual_range,
};
use bricks_tokens::ActionId;

/// <summary>LIST-A、LIST-B、LIST-06、LIST-08。停用列保留並排除，整頁停用時仍能讀取核取狀態。</summary>
#[test]
fn same_page_rules_drive_the_header_and_targets() -> Result<(), BricksError> {
    let mut s = ListStore::<u32, 6>::new(CollectionId::try_from(2)?);
    let mut rows = [
        (1, true),
        (2, true),
        (3, false),
        (4, true),
        (5, true),
        (6, true),
    ];
    let page = [1, 2, 3, 4];
    s.publish_collection(&rows)?;
    s.publish_order(&[1, 2, 3, 4, 5, 6])?;
    for key in [1, 2, 5] {
        assert!(s.toggle_row(key, false));
    }
    assert_eq!(s.header_check_state(&page), HeaderCheckState::Indeterminate);
    s.apply_scope(CurrentPage, &page, ScopeCommand::Select)?;
    let ticket = s.prepare_action_ticket(&page);
    assert_eq!((ticket.ready_count, ticket.off_page_count), (4, 1));
    assert!(
        ticket
            .ready_slice()
            .iter()
            .flatten()
            .map(|v| v.key)
            .eq([1, 2, 5, 4])
    );
    let before = s.selection_revision();
    rows[3].1 = false;
    s.publish_collection(&rows)?;
    assert_eq!(s.selection_revision(), before);
    assert!(!s.toggle_row(4, false));
    let report = s.prepare_action_ticket(&page);
    assert!(
        report
            .ready_slice()
            .iter()
            .flatten()
            .map(|v| v.key)
            .eq([1, 2, 5])
    );
    assert_eq!((report.excluded_disabled_count, s.selected_count()), (1, 4));
    assert_eq!(
        s.scope_header(CurrentPage, &page).state,
        HeaderCheckState::Checked
    );
    for (keys, expected) in [
        (&[3, 4][..], HeaderCheckState::Indeterminate),
        (&[4], HeaderCheckState::Checked),
        (&[], HeaderCheckState::Unchecked),
    ] {
        let header = s.scope_header(CurrentPage, keys);
        assert_eq!(header.state, expected);
        assert!(!header.command_enabled);
        assert!(
            s.apply_scope(CurrentPage, keys, ScopeCommand::Invert)
                .is_err()
        );
    }
    s.apply_scope(CurrentPage, &page, ScopeCommand::Invert)?;
    assert!(s.is_selected(4) && s.is_selected(5));
    assert_eq!(s.selected_count(), 2);
    assert!(s.try_toggle(6, false, SelectionMode::Single).is_err());
    s.clear_selection();
    assert_eq!(s.selected_count(), 0);
    Ok(())
}

/// <summary>LIST-07、LIST-02。以獨立位元集合重播範圍選取，逐筆核對範圍外資料、改動次數和表頭。</summary>
#[test]
fn scope_replay_matches_an_independent_bitset() -> Result<(), BricksError> {
    let mut s = mounted()?;
    s.publish_order(&[4, 3, 2])?;
    let mut seed = 0x198534ab_u32;
    let mut bits = 0_u32;
    let mut revision = s.selection_revision();
    for _ in 0..4096 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let (scope, mask) = match (seed >> 16) % 3 {
            0 => (CurrentPage, 0b0010),
            1 => (Filtered, 0b1010),
            _ => (All, 0b1011),
        };
        let (command, next) = match seed % 3 {
            0 => (ScopeCommand::Invert, bits ^ mask),
            1 => (ScopeCommand::Clear, bits & !mask),
            _ => (ScopeCommand::Select, bits | mask),
        };
        s.apply_scope(scope, &[2, 3], command)?;
        revision += u64::from(next != bits);
        bits = next;
        assert_eq!(s.selection_revision(), revision);
        for key in 1..=4 {
            assert_eq!(s.is_selected(key), bits & (1 << (key - 1)) != 0);
        }
        let header = s.scope_header(scope, &[2, 3]);
        assert_eq!(
            header.selected_eligible,
            (bits & mask).count_ones() as usize
        );
        assert_eq!(
            header.state,
            if (bits & mask) == 0 {
                HeaderCheckState::Unchecked
            } else if bits & mask == mask {
                HeaderCheckState::Checked
            } else {
                HeaderCheckState::Indeterminate
            }
        );
    }
    Ok(())
}

/// <summary>API-26、LIST-C、LIST-D、LIST-09。換序、停用或頁面方向改變後都不得延伸舊錨點。</summary>
#[test]
fn ranges_use_one_publication_and_current_anchors() -> Result<(), BricksError> {
    let mut s = mounted()?;
    for _ in 0..2 {
        assert!(s.toggle_row(1, false));
    }
    assert_eq!(s.selected_count(), 0);
    let before = s.selection_revision();
    assert_eq!(
        s.try_toggle(4, true, SelectionMode::Multiple)?,
        SelectionChange::Range
    );
    assert_eq!(s.selection_revision(), before + 1);
    assert!(s.is_selected(1) && s.is_selected(2) && s.is_selected(4) && !s.is_selected(3));
    for change in 0..4 {
        let mut list = mounted()?;
        assert!(list.toggle_row(1, false));
        match change {
            0 => {
                list.publish_order(&[4, 3, 2, 1])?;
            }
            1 => {
                list.publish_collection(&[(1, false), (2, true), (3, false), (4, true)])?;
            }
            2 => {
                list.publish_collection(&[(2, true), (3, false), (4, true)])?;
                list.publish_collection(&[(1, true), (2, true), (3, false), (4, true)])?;
                list.publish_order(&[1, 2, 3, 4])?;
            }
            _ => {
                list.publish_order(&[2, 4])?;
            }
        }
        assert_eq!(
            list.try_toggle(4, true, SelectionMode::Multiple)?,
            SelectionChange::RangeAnchorStale
        );
        assert!(list.is_selected(4) && !list.is_selected(2));
    }
    s.clear_selection();
    assert!(s.toggle_row(1, false));
    assert!(s.toggle_in_scope(4, true, &[4, 3, 2, 1]));
    assert!(!s.is_selected(2));
    Ok(())
}

/// <summary>LIST-04、LIST-M、LIST-05。控制式提議不能搶先顯示，不得覆蓋較新焦點或同鍵新掛載。</summary>
#[test]
fn optional_and_controlled_rows_wait_for_the_owner() -> Result<(), BricksError> {
    let mut a = mounted()?;
    let mut b = mounted()?;
    a.set_current(Some(2));
    b.set_current(Some(2));
    let first = a.propose_selection(1, false, SelectionMode::Single)?;
    assert_eq!(first.proposed().len(), 1);
    assert_eq!(a.selected_count(), 0);
    assert_eq!(
        a.resolve_selection(first, false)?,
        SelectionChange::Unchanged
    );
    assert_eq!((a.current_row(), a.selected_count()), (Some(2), 0));
    let stale = a.propose_selection(1, false, SelectionMode::Single)?;
    let _ = b.propose_selection(1, false, SelectionMode::Single)?;
    let current = b.propose_selection(1, false, SelectionMode::Single)?;
    assert!(b.resolve_selection(stale, true).is_err());
    b.resolve_selection(current, true)?;
    let previous = b.selection_revision();
    assert_eq!(
        b.try_toggle(1, false, SelectionMode::Single)?,
        SelectionChange::Unchanged
    );
    assert_eq!(b.selection_revision(), previous);
    b.try_toggle(2, false, SelectionMode::Single)?;
    assert_eq!(b.selected_count(), 1);
    assert!(b.is_selected(2));
    b.try_toggle(2, false, SelectionMode::SingleOptional)?;
    assert_eq!(b.selected_count(), 0);
    let p = b.propose_selection(4, false, SelectionMode::Multiple)?;
    b.set_current(Some(1));
    assert!(b.resolve_selection(p, true).is_err());
    assert_eq!(b.current_row(), Some(1));
    Ok(())
}

/// <summary>LIST-J、INV-35、LIST-13。純排序保留全部與篩選目標。換頁、改選、換動作或改資料需重新簽發。</summary>
#[test]
fn scoped_actions_check_their_own_basis() -> Result<(), BricksError> {
    let mut s = mounted()?;
    let id = ActionId::try_from(9)?;
    s.apply_scope(All, &[], ScopeCommand::Select)?;
    let page = [1, 2];
    let local = s.prepare_selection_action(id, CurrentPage, &page)?;
    let other = s.prepare_selection_action(id, CurrentPage, &page)?;
    assert_eq!(local.report().ready_count, 2);
    assert!(s.deliver_selection_action(other, id, &[2, 4]).is_err());
    let global = s.prepare_selection_action(id, All, &page)?;
    let matched = s.prepare_selection_action(id, Filtered, &page)?;
    s.publish_order(&[4, 3, 2, 1])?;
    assert!(s.deliver_selection_action(local, id, &page).is_err());
    assert_eq!(s.deliver_selection_action(global, id, &[])?.ready_count, 3);
    assert_eq!(s.deliver_selection_action(matched, id, &[])?.ready_count, 3);
    let matched = s.prepare_selection_action(id, Filtered, &page)?;
    s.publish_order(&[4, 1])?;
    assert!(s.deliver_selection_action(matched, id, &[]).is_err());
    let filtered = s.prepare_selection_action(id, Filtered, &page)?;
    assert_eq!(filtered.report().ready_count, 2);
    assert!(
        s.deliver_selection_action(filtered, ActionId::try_from(8)?, &[])
            .is_err()
    );
    for change in [true, false] {
        let local = s.prepare_selection_action(id, CurrentPage, &[4, 1])?;
        let global = s.prepare_selection_action(id, All, &page)?;
        if change {
            assert!(s.toggle_row(1, false));
        } else {
            s.publish_collection(&[(1, true), (2, true), (3, false), (4, true)])?;
        }
        assert!(s.deliver_selection_action(local, id, &[4, 1]).is_err());
        assert!(s.deliver_selection_action(global, id, &[]).is_err());
    }
    Ok(())
}

/// <summary>API-29、LC-39、LIST-K、LIST-01、LIST-12、INV-31。同鍵取代與先刪後加都需要顯式核對，重複或缺失鍵必須整批回滾。</summary>
#[test]
fn replacement_and_reconciliation_never_revive_old_tickets() -> Result<(), BricksError> {
    let id = ActionId::try_from(3)?;
    for continuity in [Continuity::Continuous, Continuity::Replacement] {
        let mut s = mounted()?;
        assert!(s.toggle_row(1, false));
        let old = s.prepare_selection_action(id, All, &[])?;
        let previous = *old.report();
        assert!(s.publish_order(&[9]).is_err());
        assert!(
            s.publish_snapshot(&[(1, true), (1, true)], continuity)
                .is_err()
        );
        assert_eq!(s.prepare_action_ticket(&[]), previous);
        if continuity == Continuity::Continuous {
            s.publish_collection(&[])?;
        }
        s.publish_snapshot(&[(1, true)], continuity)?;
        assert!(!s.toggle_row(1, false));
        assert!(s.prepare_selection_action(id, All, &[]).is_err());
        assert_eq!(s.prepare_action_ticket(&[]).excluded_detached_count, 1);
        s.reconcile_selection(1)?;
        assert!(s.deliver_selection_action(old, id, &[]).is_err());
        let current = s.prepare_selection_action(id, All, &[])?;
        let expected = *current.report();
        assert_eq!(s.deliver_selection_action(current, id, &[])?, expected);
        assert!(s.is_selected(1));
        assert_ne!(
            s.prepare_action_ticket(&[]).ready_slice(),
            previous.ready_slice()
        );
    }
    Ok(())
}

/// <summary>LC-37、LIST-F、LIST-22、LIST-23、LIST-24、API-27。三輪查詢依六種次序返回，只允許最新資料和當下選取同時發布。</summary>
#[test]
fn three_queries_finish_in_every_order() -> Result<(), BricksError> {
    for indices in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut s = mounted()?;
        assert!(s.toggle_row(1, false));
        let mut request = 1;
        let mut start = |s: &mut Store| -> Result<_, BricksError> {
            let ticket = s.try_begin_query(RequestId::try_from(request)?, true)?;
            request += 1;
            Ok(ticket)
        };
        for _ in 0..2 {
            let unused = start(&mut s)?;
            assert!(s.cancel_query(unused));
        }
        let pending = [start(&mut s)?, start(&mut s)?, start(&mut s)?];
        assert_eq!(
            (pending[1].condition_revision, pending[2].condition_revision),
            (5, 6)
        );
        assert!(s.toggle_row(1, false) && s.toggle_row(2, false));
        let before = s.selection_revision();
        for i in indices {
            let stable = (s.collection_revision(), s.order_revision(), s.query_state());
            let accepted =
                s.accept_query_result(pending[i], &[(1, true), (2, true), (4, true)], &[4, 1, 2])?;
            assert_eq!(accepted, i == 2);
            assert_eq!(s.selection_revision(), before);
            if !accepted {
                assert_eq!(
                    stable,
                    (s.collection_revision(), s.order_revision(), s.query_state())
                );
            }
        }
        assert!(s.is_selected(2) && !s.is_selected(1));
        assert_eq!(s.handle_key(ListNavKey::Home), Some(4));
        assert_eq!(s.handle_key(ListNavKey::Down), Some(1));
        assert!(!s.accept_query_result(pending[2], &[], &[])?);
    }
    Ok(())
}

/// <summary>API-28、LC-38、LIST-G、LIST-21、LIST-31。供應者只收到自己的游標。空白頁可前進，跨頁重鍵、循環與舊排序一律拒絕。</summary>
#[test]
fn cursor_progress_is_bound_to_the_accepted_chain() -> Result<(), BricksError> {
    let mut s = mounted()?;
    let token = CursorToken::<32>::new(b"hidden-provider-value")?;
    assert!(!format!("{token:?}").contains("hidden"));
    assert!(CursorToken::<2>::new(b"abc").is_err());
    let second = CursorToken::new(b"second")?;
    let root = s.begin_query(RequestId::try_from(1)?);
    let mut chain =
        s.accept_cursor_root::<32, 3>(root, &[(8, true), (7, true)], &[8, 7], More(token))?;
    assert!(s.toggle_row(8, false));
    let stable = s.prepare_action_ticket(&[8]);
    let (first, value) = s.begin_next_page(&chain, RequestId::try_from(2)?)?;
    assert_eq!(value.bytes(), token.bytes());
    assert!(s.begin_next_page(&chain, RequestId::try_from(3)?).is_err());
    assert!(!s.accept_query_result(first, &[], &[])?);
    assert!(s.accept_next_page(&mut chain, first, &[], More(second))?);
    assert_eq!(stable, s.prepare_action_ticket(&[8]));
    let (cycle, _) = s.begin_next_page(&chain, RequestId::try_from(3)?)?;
    assert!(
        s.accept_next_page(&mut chain, cycle, &[(9, true)], More(token))
            .is_err()
    );
    let (duplicate, _) = s.begin_next_page(&chain, RequestId::try_from(4)?)?;
    assert!(
        s.accept_next_page(&mut chain, duplicate, &[(8, true)], End)
            .is_err()
    );
    assert_eq!(stable, s.prepare_action_ticket(&[8]));
    let (late, _) = s.begin_next_page(&chain, RequestId::try_from(5)?)?;
    s.publish_order(&[7, 8])?;
    assert!(!s.accept_next_page(&mut chain, late, &[(9, true)], End)?);
    assert!(s.begin_next_page(&chain, RequestId::try_from(6)?).is_err());
    let root = s.begin_query(RequestId::try_from(6)?);
    let mut new = s.accept_cursor_root::<32, 1>(root, &[(8, true)], &[8], More(second))?;
    let (pending, _) = s.begin_next_page(&new, RequestId::try_from(7)?)?;
    assert!(
        s.accept_next_page(&mut new, pending, &[(9, true)], More(token))
            .is_err()
    );
    let (pending, _) = s.begin_next_page(&new, RequestId::try_from(8)?)?;
    assert!(s.accept_next_page(&mut new, pending, &[(9, true)], End)?);
    assert!(s.begin_next_page(&new, RequestId::try_from(9)?).is_err());
    assert!(s.is_selected(8));
    assert_eq!(s.handle_key(ListNavKey::End), Some(9));
    Ok(())
}

/// <summary>API-28、LC-38、LIST-H、LIST-19。第 3 頁只有 10 筆時，不虛構第 75 筆或最後一頁，錯誤的頁長與溢位直接拒絕。</summary>
#[test]
fn exact_ranges_use_the_actual_page_length() -> Result<(), BricksError> {
    let mode = PageMode::Offset { index: 2, size: 25 };
    for hint in [
        TotalHint::Unknown,
        TotalHint::AtLeast(120),
        TotalHint::Exact(60),
    ] {
        let range = mode.range(10, hint)?;
        assert_eq!((range.first, range.last), (Some(51), Some(60)));
        assert_eq!(
            range.pages,
            if hint == TotalHint::Exact(60) {
                Some(3)
            } else {
                None
            }
        );
    }
    assert!(mode.range(26, TotalHint::Unknown).is_err());
    assert!(mode.range(10, TotalHint::Exact(59)).is_err());
    assert!(
        PageMode::Offset {
            index: usize::MAX,
            size: 2
        }
        .range(1, TotalHint::Unknown)
        .is_err()
    );
    assert!(
        PageMode::Cursor { loaded: usize::MAX }
            .range(1, TotalHint::Unknown)
            .is_err()
    );
    assert_eq!(PageMode::All.range(0, TotalHint::Exact(0))?.last, None);
    Ok(())
}

/// <summary>API-30、LC-37、LIST-L、LIST-28、LIST-N、INV-34。初始失敗、背景失敗、零列、取消、重試和關閉均為可識別狀態。</summary>
#[test]
fn failed_empty_cancelled_and_closed_are_distinct() -> Result<(), BricksError> {
    let mut s = Store::new(CollectionId::try_from(1)?);
    let a = s.begin_query(RequestId::try_from(1)?);
    assert_eq!(s.query_state().loading, Some(LoadingKind::Initial));
    assert!(s.fail_query(a));
    assert_eq!(s.query_state().content, ContentStatus::Failed);
    assert!(!s.query_state().empty && !s.fail_query(a));
    assert!(s.retry_query(a.request).is_err());
    let b = s.retry_query(RequestId::try_from(2)?)?;
    assert_eq!(b.condition_revision, a.condition_revision);
    assert_eq!(s.query_state().loading, Some(LoadingKind::Retry));
    assert!(s.accept_query_result(b, &[(1, true)], &[1])?);
    assert!(s.toggle_row(1, false));
    let c = s.try_begin_query(RequestId::try_from(3)?, false)?;
    assert_eq!(s.query_state().content, ContentStatus::Refreshing);
    assert!(s.accept_query_result(c, &[(2, true)], &[3]).is_err());
    assert!(!s.accept_query_result(c, &[], &[])?);
    assert_eq!(s.query_state().content, ContentStatus::Stale);
    assert!(s.is_selected(1) && !s.has_actionable_selection());
    let d = s.retry_query(RequestId::try_from(4)?)?;
    assert!(s.cancel_query(d));
    assert!(!s.accept_query_result(d, &[], &[])?);
    assert!(s.query_state().cancelled && !s.query_state().empty);
    let e = s.begin_query(RequestId::try_from(5)?);
    assert!(s.accept_query_result(e, &[], &[])?);
    assert!(s.query_state().empty && !s.query_state().cancelled);
    let f = s.begin_query(RequestId::try_from(6)?);
    s.close();
    s.close();
    s.clear_selection();
    assert!(s.query_state().closed && s.current_query().is_none());
    assert!(!s.accept_query_result(f, &[(1, true)], &[1])?);
    assert!(s.try_begin_query(RequestId::try_from(7)?, true).is_err());
    assert!(s.publish_collection(&[(1, true)]).is_err());
    Ok(())
}

/// <summary>INV-36、LIST-25。最大視口與極端插入數在 32、64 位元都不能回繞。移動視口不影響資料或選取。</summary>
#[test]
fn scrolling_preserves_logical_keys_and_saturates_extremes() -> Result<(), BricksError> {
    let mut s = mounted()?;
    s.toggle_row(2, false);
    let stable = s.prepare_action_ticket(&[2]);
    let order = s.order_revision();
    for offset in [0, 44 * 90_000, 44 * 99_999, 0] {
        let range = compute_virtual_range(100_000, 44, offset, 700, 3);
        assert!(
            range.start_index <= range.end_index_exclusive && range.end_index_exclusive <= 100_000
        );
        s.advance_viewport();
        assert_eq!(stable, s.prepare_action_ticket(&[2]));
        assert_eq!(order, s.order_revision());
    }
    assert_eq!(
        compute_virtual_range(100_000, 1, 0, u32::MAX, 0).end_index_exclusive,
        100_000
    );
    assert_eq!(
        compensate_scroll_on_insert(40, 1, 0, (u32::MAX as usize).saturating_add(1)),
        u32::MAX
    );
    Ok(())
}

/// <summary>LIST-02、LIST-22。相同鍵序不增加排序版次，但會關閉上一次畫面的輸入和查詢權。</summary>
#[test]
fn republication_retires_input_without_reordering() -> Result<(), BricksError> {
    let mut s = mounted()?;
    let publication = s.navigation_publication();
    let order = s.order_revision();
    let query = s.begin_query(RequestId::try_from(1)?);
    let proposal = s.propose_selection(1, false, SelectionMode::Multiple)?;
    s.publish_order(&[1, 2, 3, 4])?;
    assert_eq!(s.order_revision(), order);
    assert_ne!(s.navigation_publication(), publication);
    assert!(!s.accept_query_result(query, &[], &[])?);
    assert!(s.resolve_selection(proposal, true).is_err());
    assert_eq!(s.selected_count(), 0);
    Ok(())
}

/// <summary>API-07、API-08、LC-12。切換排序或篩選重建索引，同一個選取鍵改變位置。關閉後的查詢與舊量測不能更新新掛載。</summary>
#[test]
fn reusing_row_storage_cannot_reuse_measurements_or_queries() -> Result<(), BricksError> {
    use bricks_list_data::{LogicalRows, RowAccess};
    let access = RowAccess::Virtual {
        height: 32,
        overscan: 0,
    };
    let mut scratch = [0; 4];
    for order in [&[4, 3, 2, 1][..], &[4, 1, 2][..], &[2, 1][..]] {
        let mut data = mounted()?;
        assert!(data.toggle_row(1, false));
        let first = {
            let mut rows = LogicalRows::<_, 1>::new(&[1, 2, 3, 4], &mut scratch, access)?;
            rows.scroll(0, 32)?;
            rows.set_checked(1, true)?;
            rows.focus_key(1)?;
            let old = rows.measure(0)?;
            rows.scroll(64, 32)?;
            old
        };
        data.publish_order(order)?;
        let row = data.row_semantics(1).unwrap();
        assert!(row.selected);
        let i = row.position - 1;
        assert!(i > 0);
        let stale = {
            let mut rows = LogicalRows::<_, 1>::new(order, &mut scratch, access)?;
            rows.scroll(0, 32)?;
            rows.set_checked(1, row.selected)?;
            let window = rows.focus_key(1)?;
            let measurement = rows.measure(i)?;
            assert!(!rows.accept_measurement(first, 900));
            assert_eq!((rows.window(), rows.measured()), (window, None));
            assert!(rows.accept_measurement(measurement, 33));
            let (key, selected) = rows.at(i).unwrap();
            assert!(key == 1 && selected.focused && selected.selected);
            rows.measure(i)?
        };
        let q = data.try_begin_query(RequestId::try_from(1)?, false)?;
        data.close();
        let mut live = mounted()?;
        let mut rows = LogicalRows::<_, 1>::new(&[1, 2, 3, 4], &mut scratch, access)?;
        rows.scroll(0, 128)?;
        rows.focus_key(2)?;
        let current = rows.measure(i)?;
        assert!(!data.accept_query_result(q, &[], &[])?);
        assert!(!live.accept_query_result(q, &[], &[])?);
        assert!(!rows.accept_measurement(stale, 800));
        assert!(rows.at(1).unwrap().1.focused);
        assert!(rows.accept_measurement(current, 32));
        assert!(data.row_semantics(1).is_none() && !live.is_selected(1));
    }
    Ok(())
}

/// <summary>API-25。範圍外與停用列都在準備時核對，核准快照必須和最終交付的業務鍵、列世代及次序完全相同。</summary>
#[test]
fn scoped_delivery_preserves_the_frozen_eligible_set() -> Result<(), BricksError> {
    let mut s = mounted()?;
    let action = ActionId::try_from(1)?;
    let page = [1, 2, 3];
    assert!(s.toggle_row(4, false));
    s.apply_scope(CurrentPage, &page, ScopeCommand::Select)?;
    assert_eq!(s.header_check_state(&page), HeaderCheckState::Checked);
    assert!(s.is_selected(4) && !s.is_selected(3));
    for (scope, expected) in [(All, &[4, 1, 2][..]), (CurrentPage, &[1, 2][..])] {
        let ticket = s.prepare_selection_action(action, scope, &page)?;
        let frozen = *ticket.report();
        assert!(
            frozen
                .ready_slice()
                .iter()
                .flatten()
                .map(|v| v.key)
                .eq(expected.iter().copied())
        );
        assert_eq!(s.deliver_selection_action(ticket, action, &page)?, frozen);
    }
    Ok(())
}
