//! 同步宿主在準備、安裝、回復與關窗之間的交錯。
use bricks_resolve::{ThemePublisher, ThemeSpec};
use bricks_tokens::{BricksError, IdAllocator, ThemeMode};
use bricks_workbench::{Action, NativeResult, Screen, Workbench};
use std::{cell::RefCell, error::Error};

/// <summary>LC-17、LC-19、INV-21。同一個換色應用動作最多執行一次。通知中重入的操作不能提早改動草稿或提交第二個候選。</summary>
#[test]
fn publish_or_recover_without_replaying_commands() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    for screen in [Screen::Settings, Screen::Records] {
        for fault in 0..5 {
            let state = RefCell::new(Workbench::at(screen, dir.path().into())?);
            let before = state.borrow().theme().clone();
            let old = before.publication_id.raw();
            let mut staged = Vec::new();
            let mut writes = Vec::new();
            // 兩個原生節點分次安裝。失敗分支留下可觀察的第一個不可逆寫入，不能只依呼叫次數判斷。
            let mut nodes = [before.appearance.mode; 2];
            let broken = BricksError::host_failure("test.write");
            let result = Workbench::dispatch_native(
                &state,
                Action::Mode,
                |theme| {
                    staged.push(theme.publication_id.raw());
                    assert!(!state.borrow().accepts_input());
                    assert_eq!(state.borrow().theme().publication_id, before.publication_id);
                    if fault == 1 || (fault == 3 && staged.len() == 2) {
                        return Err(broken);
                    }
                    Ok(theme.clone())
                },
                |theme| {
                    writes.push((theme.publication_id.raw(), theme.appearance.mode));
                    assert_eq!(state.borrow().theme().publication_id, before.publication_id);
                    state.borrow_mut().edit("不可重入");
                    assert_eq!(
                        Workbench::dispatch_native(
                            &state,
                            Action::Mode,
                            |_| Ok(()),
                            |_| Err(broken)
                        ),
                        NativeResult::Unchanged
                    );
                    if fault == 4 && writes.len() == 2 {
                        // 回復也失敗，兩個節點仍不一致。此時必須停收輸入。
                        return Err(broken);
                    }
                    nodes[0] = theme.appearance.mode;
                    if fault >= 2 && writes.len() == 1 {
                        std::panic::resume_unwind(Box::new(()));
                    }
                    nodes[1] = theme.appearance.mode;
                    Ok(())
                },
            );
            let mut app = state.borrow_mut();
            assert_ne!(app.text(), "不可重入");
            assert_eq!(app.accepts_input(), fault < 3);
            if fault >= 3 {
                assert_eq!(nodes, [ThemeMode::Dark, ThemeMode::Light]);
            } else {
                assert_eq!(nodes, [app.theme().appearance.mode; 2]);
            }
            assert_eq!(
                app.theme().appearance.mode,
                if fault == 0 {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                }
            );
            match fault {
                0 => {
                    assert_eq!(result, NativeResult::Installed(app.theme().publication_id));
                    assert_eq!(writes, [(old + 1, ThemeMode::Dark)]);
                }
                1 => {
                    assert_eq!(result, NativeResult::Rejected(broken));
                    assert_eq!(app.theme().publication_id.raw(), old);
                    assert!(writes.is_empty());
                }
                2 => {
                    assert!(
                        matches!(result,NativeResult::Recovered{rejected,restored,cause} if rejected.raw()==old+1 && restored.raw()==old+2 && cause.code=="host.callback_unwind")
                    );
                    assert_eq!(app.theme().publication_id.raw(), old + 2);
                    assert_eq!(
                        writes,
                        [(old + 1, ThemeMode::Dark), (old + 2, ThemeMode::Light)]
                    );
                }
                _ => {
                    assert_eq!(result, NativeResult::Isolated(broken));
                    assert_eq!(writes.len(), if fault == 3 { 1 } else { 2 });
                }
            }
            if screen == Screen::Settings {
                assert!(!app.settings.publisher.has_pending_preparation());
                assert_eq!(app.settings.is_dirty(), fault == 0);
            }
            let current = app.theme().publication_id;
            app.dispatch(Action::Mode);
            assert_eq!(app.theme().publication_id != current, fault < 3);
        }
    }
    Ok(())
}

/// <summary>準備和安裝的任一回合都可要求關窗。關閉後不再執行候選、回復或保存。</summary>
#[test]
fn close_during_native_steps_wins() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    for close_at in 1..=4 {
        let state = RefCell::new(Workbench::at(Screen::Settings, dir.path().into())?);
        let step = std::cell::Cell::new(0);
        let advance = || {
            step.set(step.get() + 1);
            if step.get() == close_at {
                state.borrow_mut().stop_input();
            }
        };
        let result = Workbench::dispatch_native(
            &state,
            Action::Mode,
            |_| {
                advance();
                Ok(())
            },
            |_| {
                advance();
                if step.get() == 2 {
                    return Err(BricksError::host_failure("test.write"));
                }
                Ok(())
            },
        );
        assert_eq!(step.get(), close_at);
        assert!(matches!(result, NativeResult::Isolated(_)));
        let model = state.borrow();
        assert!(!model.accepts_input() && !model.settings.publisher.has_pending_preparation());
        assert!(!model.settings.is_dirty());
    }
    Ok(())
}

/// <summary>LC-25。回復配額不夠時不能繼續操作，也不能讓同一資料目錄的其他視窗一併隔離。</summary>
#[test]
fn no_recovery_id_stops_only_the_affected_window() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let state = RefCell::new(Workbench::at(Screen::Settings, dir.path().into())?);
    let mut peer = Workbench::at(Screen::Settings, dir.path().into())?;
    state.borrow_mut().settings.publisher = ThemePublisher::with_allocators(
        &ThemeSpec::default(),
        IdAllocator::with_limit(2),
        IdAllocator::new(),
    )?;
    let mut attempts = 0;
    let result = Workbench::dispatch_native(
        &state,
        Action::Mode,
        |_| Ok(()),
        |_| {
            attempts += 1;
            Err(BricksError::host_failure("test.write"))
        },
    );
    assert!(matches!(result, NativeResult::Isolated(_)));
    assert_eq!(attempts, 1);
    assert!(!state.borrow().accepts_input());
    assert_eq!(
        state.borrow().settings.publisher.health(),
        bricks_resolve::PublishHealth::Degraded
    );
    assert_eq!(state.borrow().theme().publication_id.raw(), 1);
    assert!(!state.borrow().settings.publisher.has_pending_preparation());
    state.borrow_mut().dispatch(Action::Mode);
    assert_eq!(state.borrow().theme().publication_id.raw(), 1);
    state.borrow_mut().stop_input();
    peer.dispatch(Action::Mode);
    assert_eq!(peer.theme().appearance.mode, ThemeMode::Dark);
    Ok(())
}

/// <summary>還原預覽失敗不清空未儲存草稿，同票不能重答，新開對話可成功還原。</summary>
#[test]
fn failed_discard_keeps_draft_for_retry() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    for early in [false, true] {
        let state = RefCell::new(Workbench::at(Screen::Settings, dir.path().into())?);
        let prompt = || -> Result<Action, Box<dyn Error>> {
            let mut model = state.borrow_mut();
            model.dispatch(Action::Discard);
            Ok(Action::Reply(
                model.prompt.as_ref().ok_or("還原未開啟")?.id,
                true,
            ))
        };
        let baseline = state.borrow().text().to_owned();
        state.borrow_mut().edit("暫存");
        let reply = prompt()?;
        let mut count = 0;
        let error = BricksError::host_failure("test.restore");
        let result = Workbench::dispatch_native(
            &state,
            reply,
            |_| {
                if early {
                    return Err(error);
                }
                Ok(())
            },
            |_| {
                count += 1;
                if count == 1 {
                    return Err(error);
                }
                Ok(())
            },
        );
        assert!(match result {
            NativeResult::Rejected(_) => early,
            NativeResult::Recovered { .. } => !early,
            _ => false,
        });
        assert!(!state.borrow().enabled(reply));
        assert_eq!(state.borrow().text(), "暫存");
        let again = prompt()?;
        assert_ne!(reply, again);
        assert!(matches!(
            Workbench::dispatch_native(&state, again, |_| Ok(()), |_| Ok(())),
            NativeResult::Installed(_)
        ));
        assert_eq!(state.borrow().text(), baseline);
    }
    Ok(())
}
