//! 鍵盤和原生控制項都提交目標值，業務邊界重驗失效與選取保留。
use bricks_workbench::{Action, NumberStep::*, Screen, Workbench};
use std::error::Error;

/// <summary>六種頁長互換時保留先前頁首與全部有效選取。空結果仍能改變顯示筆數。</summary>
#[test]
fn keeps_page_anchor_and_selection() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut model = Workbench::at(Screen::Records, dir.path().into())?;
    model.dispatch(Action::SelectPage);
    model.dispatch(Action::Next);
    model.dispatch(Action::Toggle(2412, false));
    for n in [5, 2, 1, 6, 3, 4] {
        let first = model.records.current_page_keys()[0];
        let edit = model.page_size_control().action(Set(n)).ok_or("缺少目標")?;
        model.dispatch(edit);
        assert!(model.records.current_page_keys().contains(&first));
        assert_eq!(model.records.page_size, n as usize);
        assert_eq!(model.records.store.selected_count(), 6);
        assert!(!model.enabled(edit));
    }
    model.edit("空結果");
    model.dispatch(model.page_size_control().action(Minimum).ok_or("最小值")?);
    assert_eq!(model.records.page_count(), 1);
    assert_eq!(model.records.page_size, 1);
    assert!(model.page_size_control().action(Decrement).is_none());
    model.edit("");
    assert_eq!(model.records.store.selected_count(), 6);
    Ok(())
}

/// <summary>重送、不同視窗、改回相同值、模態開關及關窗不能復活舊操作。</summary>
#[test]
fn rejects_cross_window_replay_and_stale_layout() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut model = Workbench::at(Screen::Records, dir.path().into())?;
    let old = model
        .page_size_control()
        .action(Decrement)
        .ok_or("初始值")?;
    for screen in [Screen::Settings, Screen::Records] {
        let peer = Workbench::at(screen, dir.path().into())?;
        assert!(!peer.enabled(old));
    }
    model.dispatch(old);
    model.dispatch(old);
    assert_eq!(model.records.page_size, 5);
    model.dispatch(model.page_size_control().action(Maximum).ok_or("最大值")?);
    assert_eq!(model.records.page_size, 6);
    assert!(!model.enabled(old));
    let before = model
        .page_size_control()
        .action(Decrement)
        .ok_or("模態前")?;
    model.dispatch(Action::SelectPage);
    model.dispatch(Action::Export);
    let id = model.prompt.as_ref().ok_or("匯出確認")?.id;
    assert!(!model.enabled(before));
    assert!(model.page_size_control().action(Decrement).is_none());
    model.dispatch(Action::Reply(id, false));
    assert!(!model.enabled(before));
    let last = model
        .page_size_control()
        .action(Decrement)
        .ok_or("關閉前")?;
    model.stop_input();
    assert!(!model.enabled(last));
    Ok(())
}
