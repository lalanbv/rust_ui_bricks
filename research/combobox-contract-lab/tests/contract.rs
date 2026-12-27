//! 交叉檢查組字、查詢、投影、受控值與送出邊界。
use bricks_combobox_contract_lab::{Combo, Delay, Gate, Input, Popup, Proposal, Query, Route, Row};

const ORIGINAL: Row<'static> = Row {
    key: 0,
    incarnation: 1,
    label: "南站",
    enabled: true,
};
const NORTH: Row<'static> = Row {
    key: 7,
    label: "北站",
    ..ORIGINAL
};
const NAMESAKE: Row<'static> = Row { key: 8, ..NORTH };
const DISABLED: Row<'static> = Row {
    key: 9,
    enabled: false,
    ..NORTH
};
const PAGE: &[Row<'static>] = &[NORTH, DISABLED, NAMESAKE];

/// <summary>只從可觀察快照取得目前等待票。</summary>
fn timer(combo: &Combo<'_>) -> Delay {
    let Popup::Waiting(delay) = combo.view().popup else {
        panic!("應有待發送查詢");
    };
    delay
}

/// <summary>從已正式編輯的文字啟動一次查詢。</summary>
fn send(combo: &mut Combo<'_>) -> Query {
    combo.start(timer(combo)).unwrap()
}

/// <summary>以相同可見標籤和相異鍵建立可導覽清單。</summary>
fn ready(mount: u64) -> Combo<'static> {
    let mut combo = Combo::new(mount, Some(ORIGINAL));
    combo.input(1, Input::Edit("北"));
    let query = send(&mut combo);
    assert!(combo.finish(query, Some(PAGE)));
    combo
}

/// <summary>建立已交付但尚未有應用回覆的提議。</summary>
fn pending(mount: u64) -> (Combo<'static>, Proposal<'static>) {
    let mut combo = ready(mount);
    combo.input(2, Input::Down);
    assert!(combo.expose(combo.view().target.unwrap()));
    let Route::Propose(ticket) = combo.input(3, Input::Enter) else {
        panic!("預期一次提議");
    };
    (combo, ticket)
}

/// <summary>CMB-01、CMB-02。組字確認、退出與方向鍵皆留給編輯器，同序號和過期組字無法重送。</summary>
#[test]
fn ime_owns_keys_across_composition_end() {
    let mut combo = ready(1);
    combo.input(2, Input::Down);
    let old = combo.view().target.unwrap();
    combo.input(3, Input::Compose);
    assert!(!combo.expose(old));
    assert_eq!(combo.view().popup, Popup::Closed);
    let before = combo.view();
    for (id, key) in [
        (4, Input::Enter),
        (5, Input::Escape),
        (6, Input::Down),
        (7, Input::Up),
    ] {
        assert_eq!(combo.input(id, key), Route::Editor);
        assert_eq!(combo.view(), before);
        assert!(combo.freeze().is_none());
    }
    assert_eq!(
        combo.input(8, Input::Finish(3, Some("北站"))),
        Route::Handled
    );
    let delay = timer(&combo);
    assert_eq!(combo.input(8, Input::Enter), Route::Ignored);
    assert_eq!(combo.input(9, Input::ConsumedByIme), Route::Editor);
    assert_eq!(timer(&combo), delay);
    combo.input(10, Input::Compose);
    assert_eq!(
        combo.input(11, Input::Finish(3, Some("舊"))),
        Route::Ignored
    );
    assert_eq!(combo.view().composition, Some(10));
    combo.input(12, Input::Finish(10, None));
    assert_eq!(combo.view().draft, Some("北站"));
    assert!(combo.start(delay).is_none());
    assert_eq!(combo.gate(), Gate::Blocked);
}

/// <summary>CMB-03、CMB-05。顯示相同文字的重試與重掛，計時器及回覆皆不可串用。</summary>
#[test]
fn delays_and_queries_are_single_use_and_mount_scoped() {
    let mut combo = Combo::new(1, None);
    let mut other = Combo::new(2, None);
    for c in [&mut combo, &mut other] {
        c.input(1, Input::Edit("北"));
        let old = timer(c);
        c.input(2, Input::Retry);
        assert_eq!(c.start(old), None);
    }
    let delay = timer(&combo);
    assert_eq!(other.start(delay), None);
    let first = send(&mut combo);
    let foreign = send(&mut other);
    assert_eq!(combo.start(delay), None);
    assert!(!combo.finish(foreign, None));
    combo.input(3, Input::Retry);
    assert!(!combo.finish(first, Some(PAGE)));
    let second = send(&mut combo);
    assert!(combo.finish(second, None));
    assert!(!combo.finish(second, Some(PAGE)));
    assert_eq!(combo.view().popup, Popup::Failed);
}

/// <summary>CMB-06。缺少結果、真空頁、重鍵、超額與全停用均不產生暗示選取。</summary>
#[test]
fn invalid_empty_and_disabled_are_distinct() {
    let duplicate = [
        NORTH,
        Row {
            incarnation: 2,
            ..NORTH
        },
    ];
    let huge = std::array::from_fn::<_, 65, _>(|i| Row {
        key: i as u64,
        ..NORTH
    });
    for (result, expected) in [
        (None, Popup::Failed),
        (Some(&[][..]), Popup::Ready(&[])),
        (Some(&duplicate[..]), Popup::DuplicateKey),
        (Some(&huge[..]), Popup::OverCapacity),
        (Some(&[DISABLED][..]), Popup::Ready(&[DISABLED])),
    ] {
        let mut combo = Combo::new(1, Some(ORIGINAL));
        combo.input(1, Input::Edit(""));
        let q = send(&mut combo);
        assert!(combo.finish(q, result));
        assert_eq!(combo.view().popup, expected);
        assert!(!combo.finish(q, Some(PAGE)));
        assert_eq!(combo.view().popup, expected);
        combo.input(2, Input::Up);
        combo.input(3, Input::Down);
        assert!(combo.view().target.is_none());
        assert_eq!(combo.input(4, Input::Enter), Route::Handled);
        assert_eq!(combo.view().value, Some(ORIGINAL));
        assert!(combo.freeze().is_none());
    }
}

/// <summary>CMB-07、CMB-08、CMB-09。同名列以鍵區分，跳過停用項，走回原列與回收節點都要更新投影票。</summary>
#[test]
fn navigation_requires_current_exposure() {
    let mut combo = ready(1);
    assert_eq!(combo.input(2, Input::Enter), Route::Handled);
    combo.input(3, Input::Down);
    let first = combo.view().target.unwrap();
    assert_eq!(first.row(), NORTH);
    combo.input(4, Input::Down);
    let last = combo.view().target.unwrap();
    assert_eq!(last.row(), NAMESAKE);
    combo.input(5, Input::Down);
    assert_eq!(combo.view().target, Some(last));
    combo.input(6, Input::Up);
    let back = combo.view().target.unwrap();
    assert_ne!(back, first);
    assert!(!combo.expose(first));
    assert!(combo.expose(back));
    assert!(!combo.expose(last));
    assert!(!combo.expose(first));
    assert_eq!(combo.view().active, Some(NORTH));
    let fresh = combo.recycle(back).unwrap();
    assert_eq!(combo.view().active, None);
    assert_eq!(combo.input(7, Input::Enter), Route::Handled);
    assert!(!combo.expose(back));
    assert!(combo.expose(fresh));
    assert!(!combo.expose(fresh));
    let Route::Propose(proposal) = combo.input(8, Input::Enter) else {
        panic!("應確認首個北站");
    };
    assert_eq!(proposal.row(), NORTH);
    assert_eq!(combo.view().active, None);
}

/// <summary>CMB-11。同一次確認即使在應用同步接受後重送，也不會落入父表單。</summary>
#[test]
fn acknowledgement_and_submit_require_distinct_inputs() {
    let (mut combo, proposal) = pending(1);
    assert_eq!(combo.view().value, Some(ORIGINAL));
    assert_eq!(combo.gate(), Gate::Blocked);
    assert!(combo.resolve(proposal, true));
    assert!(!combo.resolve(proposal, false));
    assert_eq!(combo.gate(), Gate::Stable(Some(NORTH)));
    assert_eq!(combo.input(3, Input::Enter), Route::Ignored);
    assert_eq!(combo.input(4, Input::Enter), Route::Parent);
    let ticket = combo.freeze().unwrap();
    assert!(combo.freeze().is_none());
    assert!(combo.deliver(ticket));
    assert!(!combo.deliver(ticket));
}

/// <summary>CMB-12。應用拒絕後失焦仍不可送出舊值。退出一次回復，下一個退出才交父層。</summary>
#[test]
fn rejected_or_unresolved_text_blocks_submit_after_blur() {
    let (mut combo, proposal) = pending(1);
    assert!(combo.resolve(proposal, false));
    assert_eq!(combo.input(4, Input::Leave), Route::Parent);
    assert_eq!(combo.view().draft, Some("北"));
    assert_eq!(combo.view().value, Some(ORIGINAL));
    assert!(combo.freeze().is_none());
    assert_eq!(combo.input(5, Input::Escape), Route::Handled);
    assert_eq!(combo.gate(), Gate::Stable(Some(ORIGINAL)));
    assert_eq!(combo.input(6, Input::Escape), Route::Parent);
}

/// <summary>CMB-13。編輯、退出、應用重設和同鍵重掛皆撤銷舊提議，失焦本身保留待答覆提議。</summary>
#[test]
fn stale_responses_cannot_approve_a_different_proposal() {
    let (mut other, foreign) = pending(2);
    for change in [Input::Edit("北"), Input::Escape, Input::Compose] {
        let (mut combo, proposal) = pending(1);
        assert!(!other.resolve(proposal, true));
        assert!(!combo.resolve(foreign, true));
        combo.input(4, change);
        assert!(!combo.resolve(proposal, true));
    }
    other.input(4, Input::Leave);
    assert!(other.resolve(foreign, true));
    let (mut combo, old) = pending(1);
    combo.reset(Some(Row {
        incarnation: 2,
        ..NORTH
    }));
    assert!(!combo.resolve(old, true));
    assert_eq!(combo.view().value.unwrap().incarnation, 2);
    combo.reset(Some(DISABLED));
    assert_eq!(combo.gate(), Gate::Blocked);
}

/// <summary>CMB-14。送出已凍結後再改字或開始組字，即使回復成原值也不可重用舊送出票。</summary>
#[test]
fn rollback_never_revives_a_submission() {
    for edit in [Input::Edit("南站"), Input::Compose] {
        let mut combo = Combo::new(1, Some(ORIGINAL));
        let first = combo.freeze().unwrap();
        combo.input(1, edit);
        assert!(combo.freeze().is_none());
        combo.input(2, Input::Finish(1, None));
        combo.input(3, Input::Escape);
        let second = combo.freeze().unwrap();
        assert!(!combo.deliver(first));
        assert!(combo.deliver(second));
    }
}

/// <summary>CMB-10。離開時取消舊查詢，重開後即使同鍵也只接受新世代的節點證據。</summary>
#[test]
fn leave_and_reopen_invalidate_query_and_projection() {
    let mut combo = ready(1);
    combo.input(2, Input::Down);
    let target = combo.view().target.unwrap();
    combo.input(3, Input::Retry);
    let old = send(&mut combo);
    combo.input(4, Input::Leave);
    assert!(combo.freeze().is_none());
    combo.input(5, Input::Retry);
    let current = send(&mut combo);
    assert!(!combo.finish(old, None));
    assert!(combo.finish(
        current,
        Some(&[Row {
            incarnation: 2,
            ..NORTH
        }])
    ));
    combo.input(6, Input::Down);
    assert!(!combo.expose(target));
    assert_eq!(combo.input(7, Input::Enter), Route::Handled);
    let new = combo.view().target.unwrap();
    assert!(combo.expose(new));
    assert_eq!(new.row().incarnation, 2);
    combo.input(8, Input::Leave);
    assert_eq!(combo.view().active, None);
    assert_eq!(combo.gate(), Gate::Blocked);
    assert_eq!(combo.input(9, Input::Enter), Route::Handled);
}

/// <summary>CMB-10、CMB-12。回到未解草稿按方向鍵只重搜。提議待答期間按鍵也不能穿透至父清單。</summary>
#[test]
fn returning_to_a_draft_does_not_navigate_the_parent() {
    for key in [Input::Up, Input::Down] {
        let (mut combo, ticket) = pending(1);
        assert_eq!(combo.input(4, key), Route::Handled);
        assert_eq!(combo.view().pending, Some(ticket));
        assert!(combo.resolve(ticket, false));
        combo.input(5, Input::Leave);
        assert_eq!(combo.input(6, key), Route::Handled);
        let query = send(&mut combo);
        assert_eq!(combo.input(7, key), Route::Handled);
        assert!(combo.finish(query, Some(PAGE)));
        assert!(combo.view().target.is_none());
        assert_eq!(combo.input(8, key), Route::Handled);
        let row = if key == Input::Down { NORTH } else { NAMESAKE };
        assert_eq!(combo.view().target.unwrap().row(), row);
    }
}
