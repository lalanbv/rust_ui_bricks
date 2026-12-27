//! 以有界通道控制真實寫入及退出次序。每個案例都等到工作執行緒結束才離開，無休眠猜測或分離工作。
use super::*;
use crate::{DesktopWindow, Screen, WindowRemoval};
use bricks_behavior::{CompletionPool, Terminal};
use bricks_tokens::RequestId;
use std::{error::Error, sync::mpsc::sync_channel, thread, time::Duration};

type ResultOfTest = Result<(), Box<dyn Error>>;
const WAIT: Duration = Duration::from_secs(10);

/// <summary>ARCH-17。未裁決、舊視窗回填、重送均不能開始寫入，僅有一次明確操作才會持久化。</summary>
#[test]
fn pending_validation_never_autosaves() -> ResultOfTest {
    let dir = tempfile::tempdir()?;
    let mut old = Workbench::at(Screen::Settings, dir.path().into())?;
    let mut new = Workbench::at(Screen::Settings, dir.path().into())?;
    old.edit("舊視窗");
    new.edit("新視窗");
    let late = old.begin_name_check()?.ok_or("缺少舊票")?;
    let live = new.begin_name_check()?.ok_or("缺少新票")?;
    assert_eq!(late.request(), live.request());
    old.stop_input();
    assert!(!new.finish_name_check(late));
    assert!(!new.enabled(Action::Save));
    new.dispatch(Action::Save);
    assert!(new.finish_name_check(live));
    assert!(new.enabled(Action::Save));
    assert_eq!(dir.path().read_dir()?.count(), 0);
    let write = new.prepare_write()?;
    assert!(new.prepare_write().is_err());
    new.dispatch(Action::Save);
    assert_eq!(dir.path().read_dir()?.count(), 0);
    let receipt = write.execute(dir.path(), None);
    new.apply_receipt(receipt)?;
    assert_eq!(
        storage::load(dir.path())?,
        Some(new.settings.baseline.clone())
    );
    assert!(!new.enabled(Action::Save));
    Ok(())
}

/// <summary>ARCH-18。關窗在交付前撤銷原票、動作槽及驗證，不觸碰磁碟或同步草稿。</summary>
#[test]
fn close_abandons_undelivered_write() -> ResultOfTest {
    let dir = tempfile::tempdir()?;
    let (mut host, mut model) = DesktopWindow::at(Screen::Settings, dir.path().into())?;
    model.edit("關閉前敏感樣本");
    let ticket = model.settings.freeze_save(model.ids.next_id()?)?;
    model.notice = "敏感樣本".into();
    assert!(!format!("{model:#?}").contains("敏感樣本"));
    model.stop_input();
    model.stop_input();
    assert!(!model.settings.save_slot.is_busy());
    assert!(model.settings.deliver_save(ticket, true).is_err());
    assert!(model.settings.settle_save(ticket, true).is_err());
    assert!(model.prepare_write().is_err());
    assert!(model.settings.is_dirty());
    assert_eq!(dir.path().read_dir()?.count(), 0);
    drop(model);
    host.confirm_removed(WindowRemoval::NativeDestroyed)?;
    host.finish(false)?;
    Ok(())
}

/// <summary>ARCH-19、20。強制控制寫入和退出的邊界，在工作者退出前檢查完成位置和視窗清理票。</summary>
fn delayed_write(cancel_first: bool, conflict: bool) -> ResultOfTest {
    let dir = tempfile::tempdir()?;
    let path = dir.path();
    let (mut host, mut model) = DesktopWindow::at(Screen::Settings, path.into())?;
    model.edit("第一版");
    let mut pool = CompletionPool::<1>::new()?;
    let slot = pool.reserve(RequestId::try_from(1)?)?;
    let lease = host.track_worker()?;
    let write = model.prepare_write()?;
    let original = write.ticket;
    let frozen = write.next.clone();
    let (start, started) = sync_channel(1);
    let (send, receive) = sync_channel(1);
    let (release, released) = sync_channel(1);
    thread::scope(|scope| -> ResultOfTest {
        let worker = scope.spawn(move || -> Result<(), &'static str> {
            let _lease = lease;
            started
                .recv_timeout(WAIT)
                .map_err(|_| "未收到開始寫入的通知")?;
            send.send(write.execute(path, None))
                .map_err(|_| "未接收寫入回覆")?;
            released.recv_timeout(WAIT).map_err(|_| "未收到退出通知")
        });
        assert_eq!(host.progress()?.workers, 1);
        model.edit("尚未提交的第二版");
        assert!(!model.enabled(Action::Save));
        let mut other = Workbench::at(Screen::Settings, path.into())?;
        other.edit("其他視窗");
        if conflict {
            other.dispatch(Action::Save);
            assert!(other.has_saved_settings());
        }
        if cancel_first {
            assert!(pool.settle(slot, Terminal::Cancelled));
            model.stop_input();
            assert!(!model.settings.save_slot.is_busy());
            host.confirm_removed(WindowRemoval::NativeDestroyed)?;
        }
        // 重掛採獨立配置器，刻意讓新舊掛載號與動作號相同。
        let mut fresh = Workbench::at(Screen::Settings, path.into())?;
        assert_eq!(
            fresh.settings.form.form_mount,
            model.settings.form.form_mount
        );
        fresh.edit("重掛的新草稿");
        let retry = fresh.prepare_write()?;
        let baseline = fresh.settings.baseline.clone();
        start.send(())?;
        let receipt = receive.recv_timeout(WAIT)?;
        assert_eq!(receipt.ticket, original);
        let stored = if conflict {
            other.settings.baseline.clone()
        } else {
            frozen.clone()
        };
        assert_eq!(storage::load(path)?, Some(stored.clone()));
        let expected = if conflict {
            Err(BricksError::stale("storage.conflict"))
        } else {
            Ok(())
        };
        assert_eq!(receipt.result, expected);
        let publish = pool.settle(slot, Terminal::Completed);
        assert_eq!(publish, !cancel_first);
        assert!(!pool.settle(slot, Terminal::Completed));
        assert!(!pool.settle(slot, Terminal::Cancelled));
        assert!(fresh.settings.settle_save(original, !conflict).is_err());
        assert!(fresh.settings.save_slot.is_busy());
        assert_eq!(fresh.settings.baseline, baseline);
        assert_eq!(fresh.text(), "重掛的新草稿");
        if publish {
            assert_eq!(model.apply_receipt(receipt), expected);
            assert_eq!(model.has_saved_settings(), !conflict);
            assert_eq!(model.settings.baseline == frozen, !conflict);
            model.stop_input();
            host.confirm_removed(WindowRemoval::NativeDestroyed)?;
        } else {
            assert_eq!(
                model.apply_receipt(receipt),
                Err(BricksError::stale("desktop.closing"))
            );
            assert!(!model.has_saved_settings());
            assert_ne!(model.settings.baseline, frozen);
        }
        assert!(!model.settings.save_slot.is_busy());
        assert_eq!(model.text(), "尚未提交的第二版");
        assert!(model.settings.is_dirty());
        assert!(model.settings.settle_save(original, true).is_err());
        drop(model);
        assert!(host.track_worker().is_err());
        assert_eq!(host.progress()?.workers, 1);
        assert_eq!(host.progress()?.resources, 0);
        assert_eq!(
            host.finish(false),
            Err(BricksError::invalid("desktop.resources_pending"))
        );
        assert_eq!(pool.begin_close(), 0);
        assert_eq!(pool.occupied(), 1);
        release.send(())?;
        worker.join().map_err(|_| "寫入工作未能正常退出")??;
        assert!(pool.worker_exited(slot));
        assert!(!pool.worker_exited(slot));
        assert!(pool.is_closed());
        assert_eq!(host.progress()?.workers, 0);
        host.finish(false)?;
        // 重掛後由使用者明確發起的儲存仍只認原基準。其他人已替換檔案時不可覆寫。
        let followup = retry.execute(path, fresh.has_saved_settings().then_some(&baseline));
        assert_eq!(fresh.apply_receipt(followup).is_ok(), conflict);
        assert!(!fresh.settings.save_slot.is_busy());
        let final_value = if conflict {
            fresh.settings.baseline.clone()
        } else {
            stored
        };
        assert_eq!(storage::load(path)?, Some(final_value));
        println!(
            "儲存順序 取消先到={} 寫入衝突={} 可發布={} 峰值=1 剩餘工作={} 剩餘位置={}",
            u8::from(cancel_first),
            u8::from(conflict),
            u8::from(publish),
            host.progress()?.workers,
            pool.occupied()
        );
        Ok(())
    })
}

/// <summary>逐一驗證取消先到、完成先到，分別結合持久化成功與確定的版本衝突。</summary>
#[test]
fn independent_writer_settles_once_and_exits_before_cleanup() -> ResultOfTest {
    for cancel in [false, true] {
        for conflict in [false, true] {
            delayed_write(cancel, conflict)?;
        }
    }
    Ok(())
}

/// <summary>FORM-24、FORM-16。以隔離目錄量測應用端延後驗證和檔案保存，核對拒收及下一代草稿。非核心配置計數。</summary>
#[test]
fn measured_checks_and_writes_keep_new_edits() -> ResultOfTest {
    use bricks_components::apps::FIELD_WORKSPACE_NAME as NAME;
    use std::time::Instant;
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Settings, dir.path().into())?;
    let mut validation = Vec::new();
    let mut saving = Vec::new();
    for i in 0..32 {
        let text = format!("工作區 {i}");
        app.edit(&text);
        let stamp = Instant::now();
        let check = app.begin_name_check()?.ok_or("缺少工作票")?;
        assert!(!format!("{check:?}").contains(&text));
        let result = thread::scope(|s| s.spawn(move || check.evaluate()).join())
            .map_err(|_| "名稱驗證執行緒異常中止")?;
        assert!(app.publish_name_check(result));
        validation.push(stamp.elapsed().as_micros());
        let stamp = Instant::now();
        let write = app.prepare_write()?;
        let baseline = app
            .has_saved_settings()
            .then(|| app.settings.baseline.clone());
        let directory = dir.path();
        let receipt = thread::scope(|s| {
            let worker = s.spawn(move || write.execute(directory, baseline.as_ref()));
            app.edit("下一輪草稿");
            worker.join()
        })
        .map_err(|_| "設定寫入執行緒異常中止")?;
        app.apply_receipt(receipt)?;
        saving.push(stamp.elapsed().as_micros());
        assert_eq!(app.settings.draft.name, "下一輪草稿");
        assert_eq!(app.settings.baseline.name, text);
        assert_eq!(storage::load(dir.path())?.ok_or("未保存")?.name, text);
    }
    validation.sort_unstable();
    saving.sort_unstable();
    println!(
        "32 次應用延後驗證與寫入，微秒，中位數與最大值 {} {} {} {}",
        validation[15], validation[31], saving[15], saving[31]
    );
    app.settings.form.set_external_error(NAME, "taken")?;
    assert!(
        app.begin_name_check()?.is_none(),
        "失焦不可用本機檢查覆蓋伺服器錯誤"
    );
    assert_eq!(app.settings.form.first_error_field(), Some(NAME));
    app.edit("短名稱");
    let late = app.begin_name_check()?.ok_or("未啟動驗證")?.evaluate();
    app.edit(&"長".repeat(256));
    app.edit("短名稱");
    assert!(!app.publish_name_check(late));
    assert!(!app.settings.form.has_validating_fields());
    Ok(())
}
