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

/// <summary>ARCH-18 每種過期原因阻止業務交付，釋放凍結值和在途動作槽。</summary>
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

/// <summary>ARCH-19 舊視窗已交付的操作不在新掛載重送，兩代即使用同一請求數字也不互相解鎖。</summary>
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

/// <summary>ARCH-20、22、28 完成、取消與退出的次序分離。位置只在兩類責任都結案時歸還。</summary>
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
