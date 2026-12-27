//! 從消費端操作設定中心與公開表單。每輪以同步注入結果控制亂序，無需等待計時器或實體輸入裝置。
use bricks_behavior::{
    CompletionPool, FieldOwnership, FieldValidationState as State, Terminal, TextField, TextQueue,
};
use bricks_components::apps::{
    FIELD_STATION as STATION, FIELD_WORKSPACE_NAME as NAME, SettingsPresenter,
};
use bricks_tokens::{BricksError, FieldKey, IdAllocator};
use bricks_workbench::{Action, DesktopWindow, Screen, WindowRemoval, Workbench};
use std::error::Error;

type Outcome = Result<(), Box<dyn Error>>;
const INVALID: State = State::Error {
    code: "probe.invalid",
    external: false,
};

/// <summary>每個消費者使用自己的識別範圍，允許不同視窗碰巧持有相同的欄位編號。</summary>
fn settings(ids: &mut IdAllocator) -> Result<SettingsPresenter, BricksError> {
    SettingsPresenter::new(
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
    )
}

/// <summary>FORM-08、API-22、LC-31。三輪驗證的六種完成順序，逐步核對第一錯誤、編輯版本、提交資格及重複回覆。</summary>
#[test]
fn latest_check_wins_in_every_order() -> Outcome {
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        for interrupt in ["無", "規則", "程式設值", "同鍵重掛"] {
            let mut ids = IdAllocator::new();
            let mut app = settings(&mut ids)?;
            app.edit_name("測試站")?;
            let a = app.form.begin_field_validation(NAME, ids.next_id()?)?;
            let b = app.form.begin_field_validation(NAME, ids.next_id()?)?;
            match interrupt {
                "規則" => {
                    app.form.bump_rules();
                }
                "程式設值" => {
                    app.edit_name("新站")?;
                }
                "同鍵重掛" => {
                    app.form.remount_field(NAME, ids.next_id()?)?;
                }
                _ => {}
            }
            let c = app.form.begin_field_validation(NAME, ids.next_id()?)?;
            let pending = app.form.field(NAME).copied().ok_or("缺少名稱欄位")?;
            let mut done = false;
            for i in order {
                let ticket = [a, b, c][i];
                let before = app.form.field(NAME).copied();
                let outcome = if i == 2 { State::Valid } else { INVALID };
                assert_eq!(app.form.apply_validation(ticket, outcome), i == 2);
                assert!(!app.form.apply_validation(ticket, INVALID));
                if i != 2 {
                    assert_eq!(app.form.field(NAME).copied(), before);
                }
                done |= i == 2;
                let live = app.form.field(NAME).ok_or("欄位遺失")?;
                assert_eq!(
                    (live.edit_revision, live.mount),
                    (pending.edit_revision, pending.mount)
                );
                assert_eq!(
                    live.validation,
                    if done {
                        State::Valid
                    } else {
                        pending.validation
                    }
                );
                assert_eq!(app.form.first_error_field(), None);
                assert_eq!(app.form.has_validating_fields(), !done);
                if !done {
                    assert_eq!(
                        app.freeze_save(ids.next_id()?),
                        Err(BricksError::action_busy("form.validation_in_flight"))
                    );
                    assert!(!app.save_slot.is_busy());
                }
            }
            let req = ids.next_id()?;
            let review = app.freeze_save(req)?;
            let saved = app.deliver_save(review, false)?;
            assert_eq!(
                saved.name,
                if interrupt == "程式設值" {
                    "新站"
                } else {
                    "測試站"
                }
            );
            assert!(app.settle_save(review, true)?);
        }
    }
    Ok(())
}

/// <summary>FORM-01、FORM-15、INV-29。相同鍵和數字的兩張表單反向回覆。刪除、重掛及重排後仍依穩定鍵定址。</summary>
#[test]
fn remount_and_reorder_preserve_field_identity() -> Outcome {
    let mut ids = IdAllocator::new();
    let mut a = settings(&mut ids)?;
    let mut other = IdAllocator::new();
    let mut b = settings(&mut other)?;
    let old = a.form.begin_field_validation(NAME, ids.next_id()?)?;
    let peer = b.form.begin_field_validation(NAME, other.next_id()?)?;
    assert_eq!(old.field_mount, peer.field_mount);
    assert_eq!(old.request, peer.request);
    assert!(a.form.unregister_field(NAME));
    assert!(a.form.field(NAME).is_none());
    let next = ids.next_id()?;
    assert_ne!(old.field_mount, next);
    a.form
        .register_field(NAME, next, FieldOwnership::Local, true)?;
    let fresh = a.form.begin_field_validation(NAME, old.request)?;
    let revision = a.form.registration_revision();
    let edit = a.form.edit_revision();
    a.form.reorder(&[NAME, STATION])?;
    assert_eq!(
        (a.form.registration_revision(), a.form.edit_revision()),
        (revision, edit)
    );
    for stale in [old, peer] {
        assert!(!a.form.apply_validation(stale, INVALID));
    }
    assert!(!b.form.apply_validation(old, State::Valid));
    assert!(b.form.apply_validation(peer, INVALID));
    assert!(a.form.apply_validation(fresh, State::Valid));
    assert_eq!(b.form.first_error_field(), Some(NAME));
    assert_eq!(a.form.first_error_field(), None);
    Ok(())
}

/// <summary>API-02、FORM-02。先編輯受控文字，再同步應用程式正式值。過期提議與驗證均不能覆寫，也不發出第二個意圖。</summary>
#[test]
fn authoritative_replacement_retires_both_replies() -> Outcome {
    let mut ids = IdAllocator::new();
    let mut app = settings(&mut ids)?;
    let mount = app.form.field(STATION).ok_or("缺少站名")?.mount;
    let mut field = TextField::new(mount, FieldOwnership::Controlled, "原站")?;
    let mut queue = TextQueue::<1>::default();
    let check = app.form.begin_field_validation(STATION, ids.next_id()?)?;
    assert!(field.edit(field.stamp(), "甲", &mut queue)?);
    assert_eq!(field.value(), "原站");
    let proposal = queue.pop().ok_or("缺少提議")?;
    assert_eq!(proposal.text(), "甲");
    assert!(field.reset(field.stamp(), "乙")?);
    app.form.record_edit(STATION)?;
    let stamp = field.stamp();
    let prior = app.form.field(STATION).copied();
    assert!(field.resolve(proposal.stamp, true).is_err());
    assert!(!app.form.apply_validation(check, INVALID));
    assert_eq!(app.form.field(STATION).copied(), prior);
    assert_eq!((field.value(), field.stamp()), ("乙", stamp));
    assert!(queue.pop().is_none() && field.can_submit());
    Ok(())
}

/// <summary>FORM-06、FORM-16、FORM-17。錯誤逆序抵達，修正第一欄或移除目標，不得順便清除另一個欄位的伺服器錯誤。</summary>
#[test]
fn errors_follow_live_navigation_and_related_edits() -> Outcome {
    let mut ids = IdAllocator::new();
    for remove in [false, true] {
        let mut app = settings(&mut ids)?;
        app.edit_name("新名稱")?;
        let station = app.form.begin_field_validation(STATION, ids.next_id()?)?;
        let name = app.form.begin_field_validation(NAME, ids.next_id()?)?;
        app.form.set_external_error(STATION, "station.occupied")?;
        assert!(!app.form.apply_validation(station, State::Valid));
        assert!(app.form.apply_validation(name, INVALID));
        assert_eq!(app.form.first_error_field(), Some(NAME));
        let retained = app.form.field(STATION).copied().ok_or("站點沒有回饋")?;
        assert_eq!(
            retained.validation,
            State::Error {
                code: "station.occupied",
                external: true
            }
        );
        app.form.reorder(&[STATION, NAME])?;
        assert_eq!(app.form.first_error_field(), Some(STATION));
        app.form.reorder(&[NAME, STATION])?;
        if remove {
            assert!(app.form.unregister_field(NAME));
        } else {
            app.edit_name("已修正")?;
            let fix = app.form.begin_field_validation(NAME, ids.next_id()?)?;
            assert!(app.form.apply_validation(fix, State::Valid));
        }
        assert_eq!(app.form.first_error_field(), Some(STATION));
        assert_eq!(app.form.field(STATION).copied(), Some(retained));
        assert_eq!(
            app.form.freeze(app.save_slot.action, ids.next_id()?).err(),
            Some(BricksError::invalid("form.has_errors"))
        );
        app.form.record_edit(STATION)?;
        assert_eq!(app.form.first_error_field(), None);
        assert!(!app.form.apply_validation(station, INVALID));
        assert!(
            app.form
                .begin_submission(app.save_slot.action, ids.next_id()?)
                .is_ok()
        );
        assert!(app.form.abort_submission());
    }
    Ok(())
}

/// <summary>LC-32、INV-30。重設草稿或只清除回饋後，遲到的成功及失敗僅能歸還工作資源，不能再次結案。</summary>
#[test]
fn reset_and_clear_separate_feedback_from_worker_cleanup() -> Outcome {
    for discard in [false, true] {
        for late in [State::Valid, INVALID] {
            let mut ids = IdAllocator::new();
            let mut pool = CompletionPool::<1>::new()?;
            let mut app = settings(&mut ids)?;
            let baseline = app.baseline.clone();
            app.edit_name("暫存")?;
            let req = ids.next_id()?;
            let job = pool.reserve(req)?;
            let ticket = app.form.begin_field_validation(NAME, req)?;
            let revision = app.form.edit_revision();
            if discard {
                app.discard_changes()?;
                assert_eq!(app.draft, baseline);
            } else {
                app.form.clear_feedback(NAME)?;
                assert_eq!(app.draft.name, "暫存");
                assert_eq!(app.form.edit_revision(), revision);
            }
            assert!(pool.settle(job, Terminal::Cancelled));
            assert_eq!(pool.occupied(), 1);
            let stable = app.form.field(NAME).copied();
            assert!(!app.form.apply_validation(ticket, late));
            assert!(!pool.settle(job, Terminal::Completed));
            assert_eq!(app.form.field(NAME).copied(), stable);
            assert_eq!(app.baseline, baseline);
            assert!(pool.worker_exited(job));
            assert!(!pool.worker_exited(job));
            assert_eq!(pool.occupied(), 0);
        }
    }
    Ok(())
}

/// <summary>LC-33、FORM-12。交付前的值、規則、成員異動使凍結快照過期。單純移動導覽位置保留唯一交付權。</summary>
#[test]
fn only_navigation_preserves_an_undelivered_save() -> Outcome {
    for change in ["值", "規則", "新增", "刪除", "重排"] {
        let mut ids = IdAllocator::new();
        let mut app = settings(&mut ids)?;
        app.edit_name("新稿")?;
        let saved = app.baseline.clone();
        let ticket = app.freeze_save(ids.next_id()?)?;
        assert!(app.freeze_save(ids.next_id()?).is_err());
        match change {
            "值" => {
                app.edit_name("再改")?;
            }
            "規則" => {
                app.form.bump_rules();
            }
            "新增" => {
                app.form.register_field(
                    FieldKey::try_from(3)?,
                    ids.next_id()?,
                    FieldOwnership::Local,
                    false,
                )?;
            }
            "刪除" => {
                assert!(app.form.unregister_field(STATION));
            }
            _ => {
                app.form.reorder(&[STATION, NAME])?;
            }
        }
        let issued = app.deliver_save(ticket, true);
        assert!(app.deliver_save(ticket, true).is_err());
        if change == "重排" {
            assert_eq!(issued?.name, "新稿");
            assert!(app.settle_save(ticket, true)?);
            assert_eq!(app.baseline.name, "新稿");
        } else {
            assert!(issued.is_err());
            assert!(app.settle_save(ticket, true).is_err());
            assert_eq!(app.baseline, saved);
        }
        assert!(!app.save_slot.is_busy());
    }
    Ok(())
}

/// <summary>LC-34、FORM-20、FORM-13、INV-28。視窗的撤銷只影響畫面。業務在交付後才取得資料，失敗、重複結果與關閉皆不得誤覆寫。</summary>
#[test]
fn business_ownership_changes_only_at_delivery() -> Outcome {
    for close in ["交付前", "交付後", "保留"] {
        for success in [true, false] {
            let mut ids = IdAllocator::new();
            let dir = tempfile::tempdir()?;
            let (mut host, mut page) = DesktopWindow::at(Screen::Settings, dir.path().into())?;
            let original = page.settings.baseline.clone();
            page.edit("已送出");
            let ticket = page.settings.freeze_save(ids.next_id()?)?;
            if close == "交付前" {
                host.begin_close();
                page.stop_input();
                assert!(!page.accepts_input());
            }
            let business = page.settings.deliver_save(ticket, false);
            assert_eq!(business.is_ok(), close != "交付前");
            if close == "交付後" {
                host.begin_close();
                page.stop_input();
                assert!(!page.accepts_input());
            }
            assert!(page.settings.deliver_save(ticket, false).is_err());
            if close == "保留" {
                assert_eq!(page.settings.settle_save(ticket, success)?, success);
            } else {
                assert!(page.settings.settle_save(ticket, success).is_err());
            }
            assert!(page.settings.settle_save(ticket, !success).is_err());
            assert_eq!(page.settings.draft.name, "已送出");
            if success && close == "保留" {
                assert_eq!(page.settings.baseline.name, "已送出");
            } else {
                assert_eq!(page.settings.baseline, original);
            }
            if let Ok(snapshot) = business {
                assert_eq!(snapshot.name, "已送出");
            }
            assert!(!page.settings.save_slot.is_busy());
            host.begin_close();
            page.stop_input();
            page.dispatch(Action::Save);
            assert!(!dir.path().join("settings.json").exists());
            drop(page);
            host.confirm_removed(WindowRemoval::EventLoopReturned)?;
            host.finish(false)?;
        }
    }
    Ok(())
}

/// <summary>FORM-04、FORM-19。模擬貼上與組字確認後的已提交字串，保留完整多位元組文字。組字期間與超額時均不可寫檔。</summary>
#[test]
fn committed_text_survives_overflow_without_persisting_a_prefix() -> Outcome {
    for composing in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut app = Workbench::at(Screen::Settings, dir.path().into())?;
        app.edit("先前有效值");
        if composing {
            app.settings.form.set_composing(Some(NAME));
            assert!(!app.settings.form.finish_composing(STATION));
            app.dispatch(Action::Save);
            assert!(!dir.path().join("settings.json").exists());
            assert!(app.settings.form.finish_composing(NAME));
        }
        for n in [25, 86] {
            let input = "磚".repeat(n);
            app.edit(&input);
            app.dispatch(Action::Save);
            assert_eq!(app.text(), input);
            assert!(app.error);
            assert!(!dir.path().join("settings.json").exists());
        }
        let exact = "磚".repeat(24);
        app.edit(&exact);
        app.dispatch(Action::Save);
        assert!(!app.error);
        let reopened = Workbench::at(Screen::Settings, dir.path().into())?;
        assert_eq!(reopened.text(), exact);
    }
    Ok(())
}

/// <summary>FORM-14。原生表單可直接交付警告。設定中心須明確確認，等待時改稿即失效，舊確認也不能替新稿放行。</summary>
#[test]
fn warnings_follow_the_consumer_policy_and_review() -> Outcome {
    for edit in [false, true] {
        let mut ids = IdAllocator::new();
        let mut app = settings(&mut ids)?;
        app.edit_name("警告初稿")?;
        let warning = app.form.begin_field_validation(STATION, ids.next_id()?)?;
        assert!(app.form.apply_validation(
            warning,
            State::Warning {
                code: "station.check"
            }
        ));
        // 不要求確認的消費者直接接受可交付快照，回饋仍可讀取。
        let direct = app.form.freeze(app.save_slot.action, ids.next_id()?)?;
        app.form.check_review(&direct)?;
        assert!(app.form.complete_review(direct.key())?);
        assert_eq!(app.form.warnings().next(), Some((STATION, "station.check")));
        assert_eq!(
            app.begin_save(ids.next_id()?),
            Err(BricksError::invalid("settings.confirm_warnings"))
        );
        assert!(!app.save_slot.is_busy());
        let first = app.freeze_save(ids.next_id()?)?;
        assert_eq!(
            app.deliver_save(first, false),
            Err(BricksError::invalid("settings.confirm_warnings"))
        );
        let current = if edit {
            app.edit_name("警告新稿")?;
            assert!(app.deliver_save(first, true).is_err());
            let retry = app.freeze_save(ids.next_id()?)?;
            assert!(app.deliver_save(first, true).is_err());
            assert!(app.save_slot.is_busy());
            retry
        } else {
            first
        };
        let accepted = app.deliver_save(current, true)?;
        assert_eq!(accepted.name, if edit { "警告新稿" } else { "警告初稿" });
        assert!(app.settle_save(current, true)?);
        assert_eq!(app.form.warnings().next(), Some((STATION, "station.check")));
    }
    Ok(())
}

/// <summary>LC-36、FORM-22。工作、欄位、快照與請求識別滿載時仍可關閉。用一個真實的設定中心掛載驗證回饋及清理。</summary>
#[test]
fn close_is_independent_of_exhausted_form_budgets() -> Outcome {
    use bricks_behavior::SnapshotPool;
    let dir = tempfile::tempdir()?;
    let (mut host, mut page) = DesktopWindow::at(Screen::Settings, dir.path().into())?;
    let mut ids = IdAllocator::new();
    let mut other = settings(&mut ids)?;
    let mut last = IdAllocator::with_limit(1);
    let req = last.next_id()?;
    let mut workers = CompletionPool::<1>::new()?;
    let active = workers.reserve(req)?;
    assert_eq!(
        workers.reserve(ids.next_id()?),
        Err(BricksError::quota("completion.full"))
    );
    let pool = SnapshotPool::<1, 4>::default();
    let values = [(NAME, "名稱"), (STATION, "站點")];
    let lease = pool.freeze(&mut other.form, other.save_slot.action, req, &values)?;
    page.edit("目前草稿");
    let settings = &mut page.settings;
    assert_eq!(
        pool.freeze(&mut settings.form, settings.save_slot.action, req, &values)
            .err(),
        Some(BricksError::quota("snapshot.full"))
    );
    assert!(!settings.form.abort_submission());
    for key in [3, 4] {
        settings.form.register_field(
            FieldKey::try_from(key)?,
            ids.next_id()?,
            FieldOwnership::Local,
            true,
        )?;
    }
    settings.form.set_external_error(NAME, "name.in_use")?;
    let pending = settings.form.begin_field_validation(STATION, req)?;
    let before = settings.form.field(NAME).copied();
    let revision = settings.form.registration_revision();
    assert_eq!(
        settings.form.register_field(
            FieldKey::try_from(5)?,
            ids.next_id()?,
            FieldOwnership::Local,
            true
        ),
        Err(BricksError::quota("form.max_fields"))
    );
    assert_eq!(last.next_raw(), Err(BricksError::quota("id.exhausted")));
    assert_eq!(settings.form.registration_revision(), revision);
    assert_eq!(settings.form.field(NAME).copied(), before);
    assert!(settings.form.has_validating_fields());
    host.begin_close();
    page.stop_input();
    assert!(!page.settings.form.apply_validation(pending, State::Valid));
    assert_eq!(page.settings.form.field(NAME).copied(), before);
    assert_eq!(page.text(), "目前草稿");
    assert_eq!(workers.begin_close(), 1);
    assert!(!workers.settle(active, Terminal::Completed));
    assert!(workers.worker_exited(active));
    assert_eq!(pool.begin_close(), 1);
    assert_eq!(
        lease.deliver(false).err(),
        Some(BricksError::stale("snapshot.closing"))
    );
    assert!(!other.form.abort_submission());
    assert_eq!((workers.occupied(), pool.occupied()), (0, 0));
    drop(page);
    host.confirm_removed(WindowRemoval::EventLoopReturned)?;
    host.finish(false)?;
    assert!(!dir.path().join("settings.json").exists());
    Ok(())
}
