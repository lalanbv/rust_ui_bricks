//! 用實際工作台的紀錄資料、設定儲存與命令輸入驗證搜尋單選。
use bricks_components::{ComboboxAction as Action, EditError};
use bricks_workbench::{
    Action as Command, RecordFacet, RecordStationEvent as Event, Screen, Workbench,
};
use std::error::Error;

/// <summary>建立目前站點欄位的單次操作。</summary>
fn edit(app: &Workbench, action: Action<String>) -> Event {
    Event::Edit(app.record_station().field().stamp().propose(action))
}

/// <summary>CMB-24。候選查詢、確認、取消、清空與實際紀錄查詢分開，套用才替換取件區。</summary>
#[test]
fn apply_only_changes_the_area_and_preserves_hidden_selection() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    app.dispatch(Command::SelectPage);
    app.dispatch(Command::Panel(true));
    app.dispatch(Command::Filter(RecordFacet::Available, true));
    app.dispatch(Command::Filter(RecordFacet::South, true));
    app.edit("241");
    let before = app.records.current_page_keys();
    let selected = app.records.prepare_export();
    for action in [
        Action::Input("北".into()),
        Action::Next,
        Action::Next,
        Action::Confirm,
    ] {
        assert_eq!(app.record_station_event(edit(&app, action)), Ok(()));
        assert_eq!(app.records.current_page_keys(), before);
        assert_eq!(app.records.prepare_export(), selected);
    }
    assert_eq!(app.record_station().value().map(|id| id.key), Some(8));
    let stale = app.station_apply().ok_or("缺少草稿")?;
    assert_eq!(
        app.record_station_event(edit(&app, Action::Input("xxx".into()))),
        Ok(())
    );
    assert!(app.station_apply().is_none());
    assert_eq!(app.record_station_event(edit(&app, Action::Cancel)), Ok(()));
    assert_eq!(app.record_station_event(stale), Err(EditError::Stale));
    let apply = app.station_apply().ok_or("應可套用")?;
    let duplicate = app.station_apply().ok_or("未凍結")?;
    assert_eq!(app.record_station_event(apply), Ok(()));
    assert_eq!(app.record_station_event(duplicate), Err(EditError::Stale));
    assert!(app.station_apply().is_none());
    assert_eq!(app.text(), "241");
    assert_eq!(app.records.current_page_keys(), [2418, 2415, 2411, 0, 0, 0]);
    assert_eq!(
        app.records.prepare_export().ready_count,
        selected.ready_count
    );
    assert!(app.records.filters().contains(RecordFacet::Available));
    assert!(app.records.filters().contains(RecordFacet::Harbor));
    assert!(!app.records.filters().contains(RecordFacet::South));
    let clear = Event::Clear(app.record_station().field().stamp());
    assert_eq!(app.record_station_event(clear), Ok(()));
    assert_eq!(app.record_station().value(), None);
    assert!(app.records.filters().contains(RecordFacet::Harbor));
    assert_eq!(app.text(), "241");
    assert_eq!(dir.path().read_dir()?.count(), 0);
    Ok(())
}

/// <summary>CMB-24。收合、模態、跨視窗或按下之後改動紀錄條件，均不得交付舊操作。</summary>
#[test]
fn apply_checks_the_active_panel_and_grid() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    let mut peer = Workbench::at(Screen::Records, dir.path().into())?;
    let input = edit(&app, Action::Open);
    assert_eq!(app.record_station_event(input), Err(EditError::Disabled));
    for target in [&mut app, &mut peer] {
        target.dispatch(Command::Panel(true));
        assert_eq!(
            target.record_station_event(edit(target, Action::Open)),
            Ok(())
        );
        assert_eq!(
            target.record_station_event(edit(target, Action::Choose(4))),
            Err(EditError::Invalid)
        );
        assert_eq!(
            target.record_station_event(edit(target, Action::Choose(0))),
            Ok(())
        );
    }
    assert_eq!(
        peer.record_station_event(app.station_apply().ok_or("缺少第一個操作")?),
        Err(EditError::Stale)
    );
    let old = app.station_apply().ok_or("缺少第二個操作")?;
    app.dispatch(Command::Filter(RecordFacet::Available, true));
    assert_eq!(app.record_station_event(old), Err(EditError::Stale));
    let previous = app.station_apply().ok_or("缺少查詢前的操作")?;
    app.edit("241");
    assert_eq!(app.record_station_event(previous), Err(EditError::Stale));
    let hidden_input = edit(&app, Action::Open);
    app.dispatch(Command::Panel(false));
    app.dispatch(Command::Panel(true));
    assert_eq!(
        app.record_station_event(hidden_input),
        Err(EditError::Stale)
    );
    let hold = app.station_apply().ok_or("缺少第三個操作")?;
    app.dispatch(Command::SelectPage);
    let after = app.station_apply().ok_or("缺少提問前操作")?;
    app.dispatch(Command::Export);
    assert!(app.prompt.is_some());
    assert_eq!(app.record_station_event(hold), Err(EditError::Disabled));
    let id = app.prompt.as_ref().ok_or("沒有提問")?.id;
    app.dispatch(Command::Reply(id, false));
    assert_eq!(app.record_station_event(after), Err(EditError::Stale));
    assert!(!app.records.filters().contains(RecordFacet::South));
    Ok(())
}

/// <summary>CMB-16。必填設定頁刪光文字仍有草稿，明確取消才能再次儲存原站點。</summary>
#[test]
fn deleting_the_station_query_does_not_authorize_saving() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Settings, dir.path().into())?;
    app.edit("山林工作室");
    assert!(app.enabled(Command::Save));
    app.search_station("北");
    app.search_station("");
    assert!(!app.enabled(Command::Save));
    app.dispatch(Command::Save);
    assert_eq!(dir.path().read_dir()?.count(), 0);
    assert_eq!(app.settings.draft.station_id, 0);
    assert!(
        app.settings_page()
            .stations
            .controls
            .iter()
            .any(|c| c.action == Command::ResetStation && c.enabled)
    );
    app.dispatch(Command::ResetStation);
    assert!(app.enabled(Command::Save));
    app.dispatch(Command::Save);
    let restored = Workbench::at(Screen::Settings, dir.path().into())?;
    assert_eq!(restored.settings.draft.station_id, 0);
    assert_eq!(restored.text(), "山林工作室");
    Ok(())
}

/// <summary>查詢、條件與視窗改變都會使舊建議失效，範圍放寬仍保留跨頁的勾選。</summary>
#[test]
fn revision_guards_and_selection() -> Result<(), Box<dyn Error>> {
    use bricks_components::{PickupRange, PickupStatus, RecordFilters};
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    app.dispatch(Command::SelectPage);
    let count = app.records.prepare_export().ready_count;
    let mut filters = RecordFilters::default();
    filters.period = PickupRange::new(20, 21);
    filters.pickup = Some(PickupStatus::Collected);
    let old = app.refine_records(filters, true);
    app.edit("PK-2418");
    assert!(app.apply_refinement(old).is_err());
    let fresh = app.refine_records(filters, false);
    let duplicate = app.refine_records(filters, true);
    app.apply_refinement(fresh)?;
    assert!(app.apply_refinement(duplicate).is_err());
    assert_eq!(app.text(), "PK-2418");
    assert_eq!(app.records.scope_counts().hidden, count);
    let stale = app.refine_records(RecordFilters::default(), true);
    let mut second = Workbench::at(Screen::Records, dir.path().into())?;
    second.edit("PK-2418");
    second.apply_refinement(second.refine_records(filters, false))?;
    assert!(second.apply_refinement(stale).is_err());
    app.apply_refinement(app.refine_records(RecordFilters::default(), true))?;
    assert_eq!(app.text(), "");
    assert_eq!(app.records.scope_counts().matched, 14);
    assert!(count > 0);
    assert_eq!(app.records.prepare_export().ready_count, count);
    Ok(())
}
