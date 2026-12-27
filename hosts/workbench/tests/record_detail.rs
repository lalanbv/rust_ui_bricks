//! 本頁範圍與可讀資格和匯出資格分離的紀錄明細。
use bricks_workbench::{Action, Screen, Workbench};
use std::error::Error;

/// <summary>跨頁保留選取，但不能拿上一頁的錨點圈選兩頁之間的印件。</summary>
#[test]
fn shift_after_page_change_only_toggles_target() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    app.dispatch(Action::Toggle(2418, false));
    app.dispatch(Action::Next);
    app.dispatch(Action::Toggle(2411, true));
    assert_eq!(app.records.store.selected_count(), 2);
    assert!(app.records.store.is_selected(2418) && app.records.store.is_selected(2411));
    app.dispatch(Action::Toggle(2409, true));
    assert_eq!(app.records.store.selected_count(), 4);
    app.dispatch(Action::Previous);
    app.dispatch(Action::Next);
    app.dispatch(Action::Toggle(2408, true));
    assert_eq!(app.records.store.selected_count(), 5);
    Ok(())
}

use bricks_tokens::MountId;
use bricks_workbench::{CopyResult, RecordViewMode, RowEvent, RowKey};

/// <summary>從當前畫面取得來源，只有可見列能發起鍵盤事件。</summary>
fn key(app: &mut Workbench, k: u32, op: RowKey) -> Option<MountId> {
    let intent = app.row_intent(k)?;
    app.row_event(RowEvent::Key(intent, op), |_| CopyResult::Failed)
}

/// <summary>從取消列仍可開啟資料。輸入隔離、取消重開和跨視窗回呼都不能寫入剪貼簿。</summary>
#[test]
fn detail_is_bound_to_window_and_generation() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut a = Workbench::at(Screen::Records, dir.path().into())?;
    let mut b = Workbench::at(Screen::Records, dir.path().into())?;
    let old = a.row_intent(2414).ok_or("缺少取消列")?;
    let focus = key(&mut a, 2414, RowKey::Open);
    let d = a.detail().ok_or("缺少明細")?;
    assert!(!d.info.row.eligible && d.fields()[4].1.contains("無法匯出"));
    assert_eq!(d.info.appointment, "12/23 15:45");
    a.edit("2418");
    a.dispatch(Action::Next);
    a.dispatch(Action::SelectPage);
    assert!(a.open_palette().is_err() && a.text().is_empty() && a.records.page == 0);
    assert_eq!(a.records.store.selected_count(), 0);
    key(&mut b, 2414, RowKey::Open);
    let mut count = 0;
    let mut sink = |_code: &str| {
        count += 1;
        CopyResult::Confirmed
    };
    assert!(b.row_event(RowEvent::Copy(d.id), &mut sink).is_none());
    assert_eq!(a.row_event(d.activate(), &mut sink), focus);
    assert!(
        a.row_event(RowEvent::Key(old, RowKey::Open), &mut sink)
            .is_none()
    );
    key(&mut a, 2414, RowKey::Open);
    assert!(a.row_event(RowEvent::Copy(d.id), &mut sink).is_none());
    assert!(a.row_event(RowEvent::Close(d.id), &mut sink).is_none());
    let new = a.detail().ok_or("已被舊票關閉")?;
    a.stop_input();
    assert!(a.row_event(RowEvent::Copy(new.id), &mut sink).is_none());
    assert_eq!(count, 0);
    Ok(())
}

/// <summary>三種檢視複製相同編號，失敗和只排程的回覆不誤報成功。</summary>
#[test]
fn copy_status_and_stale_rows() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    for view in [
        RecordViewMode::CardGrid,
        RecordViewMode::Table,
        RecordViewMode::List,
    ] {
        let old = app.row_intent(2418).ok_or("來源")?;
        app.dispatch(Action::Layout(view));
        assert!(
            app.row_event(RowEvent::Key(old, RowKey::Open), |_| CopyResult::Failed)
                .is_none()
        );
        key(&mut app, 2418, RowKey::Open);
        let d = app.detail().ok_or("明細")?;
        for result in [
            CopyResult::Submitted,
            CopyResult::Failed,
            CopyResult::Confirmed,
        ] {
            let mut sink = String::new();
            app.row_event(RowEvent::Copy(d.id), |code| {
                sink.push_str(code);
                result
            });
            assert_eq!(sink, "PK-2418");
            let current = app.detail().ok_or("遺失明細")?;
            assert_eq!(
                current.copy_button().copied,
                result == CopyResult::Confirmed
            );
            assert!(!current.feedback().is_empty());
        }
        app.row_event(RowEvent::Close(d.id), |_| CopyResult::Failed);
    }
    Ok(())
}

/// <summary>重複全選不會取消，方向鍵不穿越頁界，移動可停在取消列且範圍略過它。</summary>
#[test]
fn row_keys_respect_page_order_and_cancelled_rows() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    key(&mut app, 2418, RowKey::Up(true));
    assert_eq!(app.records.store.selected_count(), 0);
    key(&mut app, 2416, RowKey::Toggle(false));
    let focus = key(&mut app, 2415, RowKey::Down(true)).ok_or("焦點")?;
    assert_eq!(app.focused_row(focus), app.row_intent(2414));
    key(&mut app, 2414, RowKey::Down(true));
    assert_eq!(app.records.store.selected_count(), 3);
    assert!(!app.records.store.is_selected(2414));
    key(&mut app, 2413, RowKey::Reset);
    key(&mut app, 2418, RowKey::Toggle(true));
    assert_eq!(app.records.store.selected_count(), 4);
    key(&mut app, 2418, RowKey::All);
    let ticket = app.records.prepare_export();
    key(&mut app, 2418, RowKey::All);
    assert_eq!(app.records.prepare_export(), ticket);
    assert_eq!(ticket.ready_count, 5);
    app.dispatch(Action::Next);
    assert!(key(&mut app, 2418, RowKey::Open).is_none());
    Ok(())
}
