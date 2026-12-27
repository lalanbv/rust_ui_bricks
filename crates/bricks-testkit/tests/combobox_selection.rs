//! 直接透過公開入口重播表單、目錄、待答與有限工作位置。
use bricks_components::{
    ChoiceIssue as Issue, ChoiceProposal, ComboboxAction as Action, ComboboxCatalog as Catalog,
    ComboboxJobs, ComboboxPage as Page, ControlledCombobox, EditError,
    apps::STATIONS,
    behavior::ComboboxOption,
    tokens::{CollectionId, MountId, RowIncarnation},
};

type Field<'a> = ControlledCombobox<'a, &'static str>;

/// <summary>目錄顯示順序為南、河東、山城、港區，索引則按業務鍵排列。</summary>
fn stations() -> Catalog<'static> {
    const FIRST: RowIncarnation = RowIncarnation::from_raw(1).unwrap();
    Catalog::new(
        CollectionId::from_raw(5).unwrap(),
        &STATIONS,
        &[FIRST; 4],
        &[0, 2, 1, 3],
    )
    .unwrap()
}

/// <summary>所有測試都從合法的零鍵開始，兩個掛載分開分配。</summary>
fn start<'a>(mount: u64, remote: bool) -> Field<'a> {
    let catalog = stations();
    let id = MountId::from_raw(mount).unwrap();
    if remote {
        Field::remote(id, catalog, catalog.identity(0)).unwrap()
    } else {
        Field::new(id, catalog, catalog.identity(0)).unwrap()
    }
}

/// <summary>捕捉建立該次事件的來源。</summary>
fn send(field: &mut Field<'_>, action: Action<&'static str>) -> Option<ChoiceProposal> {
    field.update(field.field().stamp().propose(action)).unwrap()
}

/// <summary>CMB-16。刪光、清除被拒、清除成功及重設有不同效果，合法零鍵從未被當作空值。</summary>
#[test]
fn empty_text_clear_reject_and_reset_are_distinct() {
    let mut field = start(1, false);
    let old = field.freeze(true).unwrap();
    send(&mut field, Action::Input("北"));
    send(&mut field, Action::Input(""));
    send(&mut field, Action::Blur);
    assert_eq!(field.field().confirmed_key(), Some(0));
    assert_eq!(field.freeze(false).unwrap_err(), Issue::Unresolved);
    let first = field.clear(field.field().stamp()).unwrap();
    assert_eq!(first.previous(), stations().identity(0));
    assert!(first.target().is_none());
    assert_eq!(field.freeze(false).unwrap_err(), Issue::Pending);
    assert_eq!(field.reject(first, " "), Err(EditError::Invalid));
    field.reject(first, "此工作區需要取件站").unwrap();
    assert_eq!(field.reason(), Some("此工作區需要取件站"));
    assert_eq!(field.summary(), Some(STATIONS[0]));
    assert_eq!(field.revision(), 0);
    assert_eq!(field.deliver(old), Err(Issue::Stale));
    field.freeze(true).unwrap();
    let clear = field.clear(field.field().stamp()).unwrap();
    assert_eq!(field.accept(first), Err(EditError::Stale));
    assert_eq!(field.accept(clear), Ok(true));
    assert_eq!(field.revision(), 1);
    assert_eq!(field.field().confirmed_key(), None);
    assert_eq!(field.summary(), None);
    assert_eq!(field.freeze(true).unwrap_err(), Issue::Required);
    let ready = field.freeze(false).unwrap();
    assert_eq!(field.deliver(ready), Ok(None));
    let late = field.freeze(false).unwrap();
    assert_eq!(field.reset(None), Ok(false));
    assert_eq!(field.deliver(late), Err(Issue::Stale));
    assert_eq!(field.reset(stations().identity(0)), Ok(true));
    assert_eq!(field.revision(), 2);
    assert_eq!(field.field().confirmed_key(), Some(0));
}

/// <summary>CMB-17。當頁缺值、權威刪除、同鍵重加及手動重選依次驗證，舊按鍵與刪除前提交均不能復活。</summary>
#[test]
fn authoritative_removal_and_readd_require_new_selection() {
    let replacement = [RowIncarnation::from_raw(2).unwrap(); 4];
    let mut field = start(2, true);
    let original = field.freeze(true).unwrap();
    send(&mut field, Action::Open);
    let first = field.field().stamp();
    assert_eq!(
        field.resolve(first.propose(Some(&STATIONS[1..])), &mut [0; 3]),
        Ok(Page::Ready)
    );
    assert_eq!(field.field().confirmed_key(), Some(0));
    assert_eq!(field.deliver(original), Ok(stations().identity(0)));
    let stale = field.freeze(true).unwrap();
    let old = field.field().stamp().propose(Action::Choose(7));
    let collection = CollectionId::from_raw(5).unwrap();
    field
        .publish(Catalog::new(collection, &[], &[], &[]).unwrap())
        .unwrap();
    assert_eq!(field.freeze(true).unwrap_err(), Issue::Detached);
    assert_eq!(field.summary().unwrap().label, "南站");
    assert_eq!(field.field().confirmed_key(), None);
    field.publish(stations()).unwrap();
    assert_eq!(field.freeze(false).unwrap_err(), Issue::Detached);
    let catalog = Catalog::new(collection, &STATIONS, &replacement, &[0, 2, 1, 3]).unwrap();
    field.publish(catalog).unwrap();
    assert_eq!(field.update(old), Err(EditError::Stale));
    assert_eq!(field.reset(stations().identity(0)), Err(EditError::Invalid));
    assert_eq!(field.freeze(false).unwrap_err(), Issue::Detached);
    assert_eq!(field.revision(), 0);
    let now = field.field().stamp();
    field
        .resolve(now.propose(Some(&STATIONS)), &mut [0; 4])
        .unwrap();
    let proposal = send(&mut field, Action::Choose(0)).unwrap();
    assert_ne!(proposal.previous(), proposal.target());
    assert_eq!(field.accept(proposal), Ok(true));
    assert_eq!(field.deliver(stale), Err(Issue::Stale));
    assert_eq!(
        field.deliver(field.freeze(true).unwrap()),
        Ok(catalog.identity(0))
    );
    assert_eq!(field.revision(), 1);
}

/// <summary>CMB-18。換語言時保留草稿，換標籤只更新摘要。舊查詢不能污染新頁，同值核准不推進值版次。</summary>
#[test]
fn translated_summary_and_same_choice_do_not_edit_value() {
    let rows = [ComboboxOption {
        label: "South",
        secondary: "South district",
        ..STATIONS[0]
    }];
    let generations = [RowIncarnation::from_raw(1).unwrap()];
    let mut field = start(3, true);
    send(&mut field, Action::Input("南"));
    let old = field.field().stamp();
    field
        .publish(
            Catalog::new(
                CollectionId::from_raw(5).unwrap(),
                &rows,
                &generations,
                &[0],
            )
            .unwrap(),
        )
        .unwrap();
    let (new, text) = field.field().request().unwrap();
    assert_ne!(old, new);
    assert_eq!(text, "南");
    assert_eq!(field.summary(), Some(rows[0]));
    let mut scratch = [99; 4];
    assert_eq!(
        field.resolve(old.propose(Some(&STATIONS)), &mut scratch),
        Err(EditError::Stale)
    );
    assert_eq!(scratch, [99; 4]);
    assert_eq!(
        field.resolve(new.propose(Some(&rows)), &mut scratch),
        Ok(Page::Ready)
    );
    send(&mut field, Action::Next);
    let choice = send(&mut field, Action::Confirm).unwrap();
    assert_eq!(field.accept(choice), Ok(false));
    assert_eq!(field.revision(), 0);
    assert_eq!(field.field().query(), "");
    assert!(field.freeze(true).is_ok());
}

/// <summary>CMB-11、CMB-12、CMB-13。待答只容一份。失焦保留，改字、退出、重設、停用、替換目錄或跨掛載都不能代收。</summary>
#[test]
fn proposal_is_bound_to_the_field_and_formal_basis() {
    for branch in 0..7 {
        let mut field = start(4, false);
        send(&mut field, Action::Input("北"));
        let press = field.field().stamp().propose(Action::Choose(8));
        let choice = field.update(press.clone()).unwrap().unwrap();
        assert_eq!(field.update(press), Err(EditError::Stale));
        assert_eq!(field.value(), stations().identity(0));
        assert_eq!(choice.target(), stations().identity(8));
        assert_eq!(field.clear(field.field().stamp()), Err(EditError::Invalid));
        send(&mut field, Action::Blur);
        assert_eq!(field.freeze(false).unwrap_err(), Issue::Pending);
        let mut other = start(5, false);
        send(&mut other, Action::Input("北"));
        let _own = send(&mut other, Action::Choose(8)).unwrap();
        assert_eq!(other.accept(choice), Err(EditError::Stale));
        match branch {
            0 => {
                assert_eq!(field.accept(choice), Ok(true));
            }
            1 => {
                send(&mut field, Action::Input("港"));
            }
            2 => {
                send(&mut field, Action::Cancel);
            }
            3 => {
                field.reset(stations().identity(7)).unwrap();
            }
            4 => {
                field.set_enabled(false).unwrap();
                field.set_enabled(true).unwrap();
            }
            5 => {
                field.publish(stations()).unwrap();
            }
            _ => {
                field.reject(choice, "不可申請港區").unwrap();
                send(&mut field, Action::Blur);
                assert_eq!(field.field().query(), "北");
                assert_eq!(field.freeze(false).unwrap_err(), Issue::Unresolved);
                assert!(!format!("{field:?} {choice:?}").contains(['北', '港', '南']));
                send(&mut field, Action::Cancel);
                assert_eq!(
                    field.update(field.field().stamp().propose(Action::Cancel)),
                    Err(EditError::Invalid)
                );
                assert_eq!(
                    field.deliver(field.freeze(true).unwrap()),
                    Ok(stations().identity(0))
                );
            }
        }
        assert_eq!(field.accept(choice), Err(EditError::Stale));
        assert_eq!(field.reject(choice, "晚回"), Err(EditError::Stale));
    }
}

/// <summary>CMB-14。組字或草稿復原不增加值版次，不能恢復組字前的提交。</summary>
#[test]
fn composing_and_rollback_retire_undelivered_reviews() {
    let mut field = start(6, false);
    let before = field.freeze(true).unwrap();
    field.set_composing(true).unwrap();
    assert_eq!(field.freeze(true).unwrap_err(), Issue::Composing);
    assert_eq!(
        field.update(field.field().stamp().propose(Action::Input("x"))),
        Err(EditError::Invalid)
    );
    field.set_composing(false).unwrap();
    assert_eq!(field.deliver(before), Err(Issue::Stale));
    let before = field.freeze(true).unwrap();
    send(&mut field, Action::Input("x"));
    send(&mut field, Action::Cancel);
    assert_eq!(field.deliver(before), Err(Issue::Stale));
    assert_eq!(field.revision(), 0);
    assert!(field.freeze(true).is_ok());
}

/// <summary>CMB-23。第一個工作被取消但仍在使用位置，滿載時不啟動新工作，重試後卸載只讓供應者清理。</summary>
#[test]
fn exhausted_worker_and_unmount_publish_nothing() {
    let mut field = start(7, true);
    let mut pool = ComboboxJobs::<1>::new(field.field().stamp().mount()).unwrap();
    send(&mut field, Action::Input("河"));
    let first = field.field().stamp();
    let job = pool.start(&mut field, first).unwrap();
    assert_eq!(pool.start(&mut field, first), Err(EditError::Unchanged));
    send(&mut field, Action::Input("港"));
    let second = field.field().stamp();
    assert_eq!(pool.start(&mut field, first), Err(EditError::Stale));
    assert_eq!(pool.start(&mut field, second), Err(EditError::Exhausted));
    assert_eq!(field.field().page(), Page::Failed);
    assert_eq!(field.field().query(), "港");
    assert_eq!(pool.occupied(), 1);
    let mut scratch = [99; 4];
    assert_eq!(
        pool.complete(job, &mut field, Some(&STATIONS), &mut scratch),
        Err(EditError::Stale)
    );
    assert!(pool.exited(job));
    send(&mut field, Action::Open);
    let next = field.field().stamp();
    let last = pool.start(&mut field, next).unwrap();
    assert!(!pool.exited(job));
    pool.close();
    pool.close();
    assert_eq!(pool.start(&mut field, next), Err(EditError::Disabled));
    assert_eq!(
        pool.complete(last, &mut field, Some(&STATIONS), &mut scratch),
        Err(EditError::Stale)
    );
    assert_eq!(field.value(), stations().identity(0));
    assert_eq!(scratch, [99; 4]);
    assert!(!pool.closed());
    let _released = field;
    assert!(pool.exited(last));
    assert!(pool.closed());
    assert_eq!(pool.occupied(), 0);
}

/// <summary>工作者可先退出。晚回與重複完成不能覆寫第二頁或清掉其他掛載的待答。</summary>
#[test]
fn completion_and_exit_are_independent() {
    let mut field = start(8, true);
    let mut other = start(9, true);
    let mut jobs = ComboboxJobs::<1>::new(field.field().stamp().mount()).unwrap();
    for stale in [true, false] {
        send(&mut field, Action::Input("北"));
        let source = field.field().stamp();
        let job = jobs.start(&mut field, source).unwrap();
        if stale {
            send(&mut field, Action::Input("南"));
        }
        assert!(jobs.exited(job));
        assert_eq!(jobs.occupied(), 1);
        assert_eq!(
            jobs.complete(job, &mut other, None, &mut []),
            Err(EditError::ForeignMount)
        );
        let result = jobs.complete(job, &mut field, Some(&STATIONS), &mut [0; 4]);
        assert_eq!(
            result,
            if stale {
                Err(EditError::Stale)
            } else {
                Ok(Page::Ready)
            }
        );
        assert_eq!(jobs.occupied(), 0);
        assert_eq!(
            jobs.complete(job, &mut field, None, &mut []),
            Err(EditError::Stale)
        );
    }
    assert_eq!(field.rows(), STATIONS);
}

/// <summary>無效索引、重鍵、無效世代及假冒啟用資料都在正式值改變之前拒絕。</summary>
#[test]
fn catalog_rejects_broken_indexes_and_untrusted_pages() {
    let id = CollectionId::from_raw(5).unwrap();
    let generations = [RowIncarnation::from_raw(1).unwrap(); 4];
    for order in [&[0, 1, 2, 3][..], &[0, 2, 2, 3], &[0, 2, 1, 4], &[0, 2, 1]] {
        assert!(Catalog::new(id, &STATIONS, &generations, order).is_err());
    }
    assert!(Catalog::new(id, &STATIONS, &[RowIncarnation::INVALID; 4], &[0, 2, 1, 3]).is_err());
    assert!(Catalog::indexed(id, &STATIONS, &generations, &mut [0; 3]).is_err());
    assert!(Catalog::indexed(id, &[STATIONS[0]; 4], &generations, &mut [0; 4]).is_err());
    let fake = [ComboboxOption {
        enabled: true,
        ..STATIONS[2]
    }];
    let mut index = [0; 4];
    let catalog = Catalog::indexed(id, &STATIONS, &generations, &mut index).unwrap();
    assert_eq!(catalog.identity(4), None);
    assert_eq!(index, [0, 2, 1, 3]);
    let mut field = start(10, true);
    send(&mut field, Action::Open);
    let source = field.field().stamp();
    assert_eq!(
        field.resolve(source.propose(Some(&fake)), &mut [0; 1]),
        Ok(Page::Failed)
    );
    assert!(field.rows().is_empty());
    assert_eq!(field.field().confirmed_key(), Some(0));
}
