//! 單獨檢查關閉要求、原生視窗移除、訂閱歸還和工作台失效，各自能否阻止過早結案。
use bricks_tokens::{BricksError, ThemeMode};
use bricks_workbench::{Action, DesktopWindow, Screen, WindowRemoval};
use std::error::Error;

/// <summary>關閉前已接受的欄位檢查和外觀候選不得在停止後提交，舊命令也不能寫入設定。</summary>
#[test]
fn close_revokes_draft_validation_and_publication() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let (mut host, mut app) = DesktopWindow::at(Screen::Settings, dir.path().into())?;
    app.edit("保留草稿");
    let check = app.begin_name_check()?.ok_or("缺少驗證")?;
    let visual = app.prepare_visual(Action::Mode)?.ok_or("缺少候選")?;
    assert_eq!(visual.preview().appearance.mode, ThemeMode::Dark);
    host.begin_close();
    assert!(!app.accepts_input());
    assert!(app.begin_name_check().is_err());
    assert!(!app.finish_name_check(check));
    assert!(!app.settings.form.has_validating_fields());
    assert!(app.commit_visual(visual).is_err());
    assert!(app.prepare_visual(Action::Mode).is_err());
    app.edit("過期輸入");
    app.search_station("港區");
    app.dispatch(Action::Station(8));
    app.dispatch(Action::Save);
    assert_eq!(app.theme().appearance.mode, ThemeMode::Light);
    assert_eq!(app.text(), "保留草稿");
    assert!(app.station_query().is_empty());
    assert_eq!(app.settings.draft.station_id, 0);
    assert_eq!(dir.path().read_dir()?.count(), 0);
    drop(app);
    assert!(host.track_resource().is_err());
    assert_eq!(
        host.finish(false),
        Err(BricksError::invalid("desktop.host_pending"))
    );
    host.confirm_removed(WindowRemoval::EventLoopReturned)?;
    host.finish(false)?;
    Ok(())
}

/// <summary>關閉時有匯出確認，驗證延遲的同一張確認票不能建立任何檔案。</summary>
#[test]
fn stale_modal_is_never_a_file_operation() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    for stop_at_window in [false, true] {
        let (mut host, mut app) = DesktopWindow::at(Screen::Records, dir.path().into())?;
        app.dispatch(Action::SelectPage);
        app.dispatch(Action::Export);
        let id = app.prompt.as_ref().ok_or("未建立確認")?.id;
        if stop_at_window {
            host.begin_close();
        } else {
            app.stop_input();
            assert!(app.prompt.is_none());
        }
        assert!(!app.enabled(Action::Reply(id, true)));
        app.dispatch(Action::Reply(id, true));
        app.dispatch(Action::Clear);
        assert_eq!(app.records.store.selected_count(), 5);
        assert_eq!(dir.path().read_dir()?.count(), 0);
        assert!(host.track_subscription().is_err());
        host.confirm_removed(WindowRemoval::NativeDestroyed)?;
        assert_eq!(
            host.finish(false),
            Err(BricksError::invalid("desktop.resources_pending"))
        );
        drop(app);
        host.finish(false)?;
    }
    Ok(())
}

/// <summary>原生移除與釋放先後不固定。工作台和訂閱各自有一份獨立憑據，重報相同證據無副作用。</summary>
#[test]
fn receipt_waits_for_the_actual_last_holder() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    for proof in [
        WindowRemoval::NativeDestroyed,
        WindowRemoval::EventLoopReturned,
        WindowRemoval::RemovedFromRegistry,
    ] {
        let (mut host, app) = DesktopWindow::at(Screen::Records, dir.path().into())?;
        let subscription = host.track_subscription()?;
        let sheet = host.track_resource()?;
        let before = host.progress()?;
        assert_eq!(
            (before.hosts, before.resources, before.subscriptions),
            (1, 2, 1)
        );
        host.confirm_removed(proof)?;
        host.confirm_removed(proof)?;
        assert_eq!(host.progress()?.hosts, 0);
        assert!(!app.accepts_input());
        drop(app);
        drop(sheet);
        let after = host.progress()?;
        assert_eq!((after.resources, after.subscriptions), (0, 1));
        assert!(host.finish(false).is_err());
        drop(subscription);
        host.finish(false)?;
        host.finish(false)?;
        let wrong = if proof == WindowRemoval::NativeDestroyed {
            WindowRemoval::EventLoopReturned
        } else {
            WindowRemoval::NativeDestroyed
        };
        assert!(host.confirm_removed(wrong).is_err());
    }
    Ok(())
}

/// <summary>清理表滿載時拒絕新增，不排擠既有訂閱。多輪釋放後能重用同一預留容量。</summary>
#[test]
fn lease_limit_is_reusable_and_window_local() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let (mut host, app) = DesktopWindow::at(Screen::Records, dir.path().into())?;
    let (mut peer, other) = DesktopWindow::at(Screen::Records, dir.path().into())?;
    let outside = peer.track_subscription()?;
    for _ in 0..64 {
        let mut resources = Vec::new();
        for _ in 0..7 {
            resources.push(host.track_subscription()?);
        }
        assert!(matches!(host.track_resource(),Err(e) if e.code=="cleanup.full"));
        assert_eq!(host.progress()?.subscriptions, 7);
        drop(resources);
        assert_eq!(host.progress()?.subscriptions, 0);
        assert_eq!(peer.progress()?.subscriptions, 1);
    }
    drop(app);
    assert!(host.track_subscription().is_err());
    host.confirm_removed(WindowRemoval::NativeDestroyed)?;
    host.finish(false)?;
    assert!(other.accepts_input());
    drop(outside);
    drop(peer);
    assert!(!other.accepts_input());
    Ok(())
}

/// <summary>檢查停收前排入的開關訊息、後續按鍵和再次取得命令都失效，旁邊的獨立工作台仍可使用。</summary>
#[test]
fn closing_revokes_pending_choice_without_touching_a_peer() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let (mut host, mut app) = DesktopWindow::at(Screen::Settings, dir.path().into())?;
    let mut other = bricks_workbench::Workbench::at(Screen::Settings, dir.path().into())?;
    let toggle = app
        .groups()
        .into_iter()
        .flat_map(|g| g.controls)
        .find(|control| control.action == Action::Mode)
        .ok_or("缺少開關")?;
    let pending = toggle.intent(&app).ok_or("開關未啟用")?;
    assert_eq!(app.resolve_choice(pending), Some(Action::Mode));
    app.stop_input();
    assert!(app.resolve_choice(pending).is_none());
    assert!(toggle.activation(&app).is_none() && toggle.intent(&app).is_none());
    assert!(app.choice_probe(9).is_none());
    app.dispatch(Action::Mode);
    other.dispatch(Action::Mode);
    assert_eq!(app.theme().appearance.mode, ThemeMode::Light);
    assert_eq!(other.theme().appearance.mode, ThemeMode::Dark);
    drop(app);
    host.confirm_removed(WindowRemoval::RemovedFromRegistry)?;
    host.finish(false)?;
    Ok(())
}
