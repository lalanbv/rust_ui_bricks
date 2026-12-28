use bricks_behavior::{CompletionPool, FieldValidationState, Terminal};
use bricks_components::apps::{
    FIELD_STATION as STATION, FIELD_WORKSPACE_NAME as NAME, SettingsPresenter,
};
use bricks_tokens::{BricksError, IdAllocator, RequestId};

/// <summary>每次重掛使用同一執行期的新識別。</summary>
fn settings(ids: &mut IdAllocator) -> Result<SettingsPresenter, BricksError> {
    SettingsPresenter::new(
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
    )
}

/// <summary>ARCH-17 警告只確認一次，排序不改凍結值，提交前不得用假完成更新基準。</summary>
#[test]
fn warning_review_keeps_navigation_separate() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut app = settings(&mut ids)?;
    app.edit_name("乙")?;
    for (key, code) in [(NAME, "name.check"), (STATION, "station.check")] {
        let t = app.form.begin_field_validation(key, ids.next_id()?)?;
        assert!(
            app.form
                .apply_validation(t, FieldValidationState::Warning { code })
        );
    }
    let req = ids.next_id()?;
    let ticket = app.freeze_save(req)?;
    assert!(app.freeze_save(ids.next_id()?).is_err());
    assert!(app.finish_save(req, true).is_err());
    assert!(app.deliver_save(ticket, false).is_err());
    assert!(app.form.reorder(&[NAME, NAME]).is_err());
    assert_eq!(app.form.warnings().next(), Some((NAME, "name.check")));
    app.form.reorder(&[STATION, NAME])?;
    assert_eq!(
        app.form.warnings().collect::<Vec<_>>(),
        [(STATION, "station.check"), (NAME, "name.check")]
    );
    assert_eq!(app.deliver_save(ticket, true)?.name, "乙");
    assert!(app.deliver_save(ticket, true).is_err());
    assert!(app.settle_save(ticket, true)?);
    assert_eq!(app.baseline.name, "乙");
    assert!(!app.save_slot.is_busy());
    Ok(())
}

/// <summary>API-23、ARCH-18 每種過期原因阻止業務交付，釋放凍結值和在途動作槽。</summary>
#[test]
fn pre_dispatch_changes_invalidate_candidate() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    for reason in [
        "form.edited",
        "form.rules_changed",
        "form.registration_changed",
        "form.feedback_changed",
        "settings.stale_candidate",
        "settings.draft_changed",
    ] {
        let mut app = settings(&mut ids)?;
        let baseline = app.baseline.clone();
        app.edit_name("乙")?;
        let request = ids.next_id()?;
        let ticket = app.freeze_save(request)?;
        match reason {
            "form.edited" => {
                app.edit_name("丙")?;
            }
            "form.rules_changed" => {
                app.form.bump_rules();
            }
            "form.registration_changed" => {
                assert!(app.form.unregister_field(STATION));
            }
            "form.feedback_changed" => {
                app.form.set_external_error(NAME, "name.taken")?;
            }
            "settings.draft_changed" => {
                app.preview_mode(bricks_tokens::ThemeMode::Dark)?;
            }
            _ => {
                assert!(app.cancel_save(request));
            }
        }
        assert_eq!(
            app.deliver_save(ticket, true),
            Err(BricksError::stale(reason))
        );
        assert!(!app.save_slot.is_busy() && !app.form.abort_submission());
        assert!(app.settle_save(ticket, true).is_err());
        assert_eq!(app.baseline, baseline);
    }
    Ok(())
}

/// <summary>ARCH-19、LC-04。舊視窗已交付的操作不在新掛載重送，兩代即使用同一請求數字也不互相解鎖。</summary>
#[test]
fn post_dispatch_late_result_does_not_touch_new_form() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let request = RequestId::try_from(77)?;
    let mut old = settings(&mut ids)?;
    old.edit_name("乙")?;
    let first = old.freeze_save(request)?;
    let saved = old.deliver_save(first, false)?;
    assert!(old.cancel_save(request));
    drop(old);
    let mut new = settings(&mut ids)?;
    new.edit_name("丙")?;
    let current = new.freeze_save(request)?;
    new.deliver_save(current, false)?;
    for ok in [true, false] {
        assert!(new.settle_save(first, ok).is_err());
        assert!(new.save_slot.is_busy());
        assert_eq!(new.draft.name, "丙");
    }
    assert!(new.settle_save(current, true)?);
    assert_eq!(
        (saved.name.as_str(), new.baseline.name.as_str()),
        ("乙", "丙")
    );
    Ok(())
}

/// <summary>INV-05、ARCH-20、22、28、LC-07。完成、取消與退出的次序分離。位置只在兩類責任都結案時歸還。</summary>
#[test]
fn completion_and_cleanup_have_separate_lifetimes() -> Result<(), BricksError> {
    use Terminal::*;
    for first in [Completed, Cancelled] {
        for early_exit in [false, true] {
            let mut ids = IdAllocator::new();
            let mut pool = CompletionPool::<2>::new()?;
            let a = pool.reserve(ids.next_id()?)?;
            assert_eq!(pool.occupied(), 1);
            let b = pool.reserve(ids.next_id()?)?;
            assert_eq!(pool.occupied(), 2);
            assert_eq!(
                pool.reserve(ids.next_id()?),
                Err(BricksError::quota("completion.full"))
            );
            let mut other = CompletionPool::<2>::new()?;
            other.reserve(RequestId::try_from(1)?)?;
            assert!(!other.worker_exited(a));
            if early_exit {
                assert!(pool.worker_exited(a));
                assert_eq!(pool.occupied(), 2);
            }
            assert!(pool.settle(a, first));
            for terminal in [Cancelled, Completed] {
                assert!(!pool.settle(a, terminal));
            }
            if !early_exit {
                assert_eq!(pool.occupied(), 2);
                assert!(pool.worker_exited(a));
            }
            assert_eq!(pool.occupied(), 1);
            let c = pool.reserve(ids.next_id()?)?;
            assert!(!pool.worker_exited(a) && !pool.settle(a, Completed));
            assert!(pool.worker_exited(b));
            assert_eq!(pool.begin_close(), 2);
            assert_eq!(pool.begin_close(), 0);
            assert!(!pool.is_closed() && !pool.settle(c, Completed));
            assert!(pool.reserve(ids.next_id()?).is_err());
            assert!(pool.worker_exited(c));
            assert!(pool.is_closed() && pool.occupied() == 0);
            assert!(!pool.worker_exited(c));
        }
    }
    Ok(())
}

/// <summary>API-23、ARCH-19。兩個執行期會各自從第一個掛載和請求開始，遲到的成功與失敗都不能解鎖新頁。</summary>
#[test]
fn independent_windows_cannot_settle_each_others_save() -> Result<(), BricksError> {
    for succeeded in [true, false] {
        let mut old = settings(&mut IdAllocator::new())?;
        let mut current = settings(&mut IdAllocator::new())?;
        assert_eq!(old.form.form_mount, current.form.form_mount);
        let request = RequestId::try_from(77)?;
        old.edit_name("舊草稿")?;
        current.edit_name("新草稿")?;
        let stale = old.freeze_save(request)?;
        let live = current.freeze_save(request)?;
        old.deliver_save(stale, false)?;
        drop(old);
        current.deliver_save(live, false)?;
        let before = current.baseline.clone();
        assert_eq!(
            current.settle_save(stale, succeeded),
            Err(BricksError::stale("settings.stale_result"))
        );
        assert!(current.save_slot.is_busy());
        assert_eq!(current.baseline, before);
        assert!(current.settle_save(live, true)?);
        assert_eq!(current.baseline.name, "新草稿");
    }
    Ok(())
}

/// <summary>FORM-08。各版次和請求號完全相同也不能把別張表單的欄位回覆當成自己的。</summary>
#[test]
fn independent_windows_cannot_consume_each_others_validation() -> Result<(), BricksError> {
    let mut old = settings(&mut IdAllocator::new())?;
    let mut live = settings(&mut IdAllocator::new())?;
    let request = RequestId::try_from(91)?;
    let a = old.form.begin_field_validation(NAME, request)?;
    let b = live.form.begin_field_validation(NAME, request)?;
    assert!(!live.form.apply_validation(a, FieldValidationState::Valid));
    assert!(live.form.has_validating_fields());
    assert!(live.form.apply_validation(b, FieldValidationState::Valid));
    Ok(())
}

/// <summary>FORM-12。兩次凍結即使值完全一致也不可復活先前已拋棄的候選。</summary>
#[test]
fn cancelled_review_never_revives_on_repeated_identifiers() -> Result<(), BricksError> {
    let mut presenter = settings(&mut IdAllocator::new())?;
    let request = RequestId::try_from(5)?;
    let action = presenter.save_slot.action;
    let a = presenter.form.freeze(action, request)?;
    assert!(presenter.form.abort_submission());
    let b = presenter.form.freeze(action, request)?;
    assert_eq!(
        presenter.form.check_review(&a),
        Err(BricksError::stale("form.stale_submission"))
    );
    assert!(!presenter.form.abort_review(a.key()));
    assert!(presenter.form.complete_review(a.key()).is_err());
    presenter.form.check_review(&b)?;
    assert!(presenter.form.complete_review(b.key())?);
    assert!(presenter.form.complete_review(b.key()).is_err());
    Ok(())
}

/// <summary>FORM-05。零欄位無法形成有效提交，拒絕時沒有需要額外清理的候選。</summary>
#[test]
fn empty_form_has_no_successful_submission() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut form = bricks_behavior::FormEngine::<4>::new(ids.next_id()?);
    assert!(form.freeze(ids.next_id()?, ids.next_id()?).is_err());
    assert!(!form.abort_submission());
    Ok(())
}

/// <summary>FORM-23。公開偵錯格式不得包含已存名稱、草稿及待交付快照的原文。</summary>
#[test]
fn submission_diagnostics_omit_values() -> Result<(), BricksError> {
    let mut presenter = settings(&mut IdAllocator::new())?;
    presenter.baseline.name = "前一個敏感樣本".into();
    presenter.edit_name("新的敏感樣本")?;
    presenter.freeze_save(RequestId::try_from(11)?)?;
    assert!(!format!("{presenter:?}").contains("敏感樣本"));
    Ok(())
}

/// <summary>搜尋、組字或變更外觀設定再還原都不能復活舊確認，單純檢視清單則不影響資格。</summary>
#[test]
fn transient_edits_retire_undelivered_reviews() -> Result<(), BricksError> {
    for mode in 0..5 {
        let mut presenter = settings(&mut IdAllocator::new())?;
        presenter.edit_name("可儲存")?;
        let pending = presenter.freeze_save(RequestId::try_from(12)?)?;
        match mode {
            0 => {
                presenter.combobox.on_edit();
                presenter.combobox.escape();
            }
            1 => {
                presenter.form.set_composing(Some(NAME));
                assert!(presenter.form.finish_composing(NAME));
            }
            2 => {
                presenter.combobox.set_composing(true);
                presenter.combobox.blur();
            }
            3 => {
                presenter.preview_mode(bricks_tokens::ThemeMode::Dark)?;
                presenter.preview_mode(bricks_tokens::ThemeMode::Light)?;
            }
            _ => {
                presenter.combobox.open();
                presenter.combobox.escape();
            }
        }
        assert_eq!(
            presenter.deliver_save(pending, true).is_ok(),
            mode == 4,
            "情境 {mode}"
        );
        if mode == 4 {
            assert!(presenter.settle_save(pending, true)?);
        }
        assert!(!presenter.save_slot.is_busy());
    }
    Ok(())
}
