//! 快速命令投影、識別邊界和實際動作交付。
use bricks_tokens::BrandPreset;
use bricks_workbench::{Action, Palette, PaletteKey as Key, RecordViewMode, Screen, Workbench};
use std::error::Error;
type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// <summary>缺少面板時立即令劇本失敗。</summary>
fn panel(model: &Workbench) -> Result<&Palette> {
    model.palette().ok_or_else(|| "未開啟命令".into())
}
/// <summary>以目前畫面的版次按鍵。</summary>
fn press(model: &mut Workbench, key: Key) -> Result<Option<Action>> {
    Ok(model.palette_key(panel(model)?.stamp(), key))
}
/// <summary>同一格結果兩次搜尋和跨視窗都必須獨立，取消後不改動原始輸入。</summary>
#[test]
fn stale_keyboard_and_pointer_do_not_change_a_new_search() -> Result {
    let dir = tempfile::tempdir()?;
    let mut a = Workbench::at(Screen::Settings, dir.path().into())?;
    let mut b = Workbench::at(Screen::Settings, dir.path().into())?;
    a.edit("保留我的文字");
    a.search_station("港");
    let before = a.input_stamp();
    let first = a.open_palette()?;
    let other = b.open_palette()?;
    assert!(!first.same_open(other));
    assert!(!b.palette_query(first, "紫韻"));
    assert!(a.open_palette().is_err());
    assert!(a.begin_name_check()?.is_none());
    a.edit("背景");
    a.search_station("");
    a.dispatch(Action::Discard);
    assert!(a.prompt.is_none());
    assert!(!a.enabled(Action::Mode));
    assert!(a.palette_query(first, "紫韻"));
    let purple = panel(&a)?.stamp();
    assert!(a.palette_query(purple, "NORDIC"));
    assert_eq!(a.palette_key(purple, Key::Pick(23)), None);
    assert_eq!(a.palette_key(other, Key::Cancel), None);
    assert_eq!(press(&mut a, Key::Pick(23))?, None);
    assert_eq!(
        press(&mut a, Key::Confirm)?,
        Some(Action::Brand(BrandPreset::Nordic))
    );
    assert_ne!(a.input_stamp(), before);
    assert_eq!(a.text(), "保留我的文字");
    assert_eq!(a.station_query(), "港");
    let new = a.open_palette()?;
    assert!(!first.same_open(new));
    assert_eq!(a.palette_key(purple, Key::Confirm), None);
    assert!(!a.palette_query(first, "stale"));
    assert!(!a.palette_query(new, "\n"));
    assert!(!a.palette_query(new, &"x".repeat(4097)));
    assert!(a.palette_query(new, "找不到這個名稱"));
    assert_eq!(panel(&a)?.spec().matched_count, 0);
    assert_eq!(press(&mut a, Key::Confirm)?, None);
    press(&mut a, Key::Cancel)?;
    assert!(a.palette().is_none());
    Ok(())
}

/// <summary>完整十八個品牌能由路徑或按鍵取得。清除查詢及返回根頁不會套用外觀。</summary>
#[test]
fn category_pages_and_active_item_stay_together() -> Result {
    let dir = tempfile::tempdir()?;
    let mut model = Workbench::at(Screen::Settings, dir.path().into())?;
    model.open_palette()?;
    press(&mut model, Key::Pick(10003))?;
    assert_eq!(panel(&model)?.path().items, ["快速命令", "品牌"]);
    assert_eq!(panel(&model)?.spec().matched_count, 18);
    for (key, start) in [
        (Key::PageNext, 6),
        (Key::PageNext, 12),
        (Key::PagePrevious, 6),
        (Key::End, 12),
        (Key::Next, 0),
        (Key::Previous, 12),
        (Key::Home, 0),
    ] {
        press(&mut model, key)?;
        let p = panel(&model)?;
        assert_eq!(p.range().start, start);
        assert_eq!(p.rows().filter(|r| r.active && !r.disabled).count(), 1);
    }
    assert!(model.palette_query(panel(&model)?.stamp(), "紫"));
    press(&mut model, Key::Back)?;
    assert_eq!(panel(&model)?.spec().query, "紫");
    press(&mut model, Key::Root)?;
    assert!(panel(&model)?.spec().query.is_empty());
    press(&mut model, Key::Confirm)?;
    assert_eq!(panel(&model)?.path().items, ["快速命令", "工作區"]);
    assert!(panel(&model)?.rows().any(|r| r.id == 10));
    press(&mut model, Key::Back)?;
    assert_eq!(panel(&model)?.path().items, ["快速命令"]);
    assert!(model.palette_query(panel(&model)?.stamp(), "Plum"));
    let action = press(&mut model, Key::Confirm)?.ok_or("沒有紫韻")?;
    let update = model.prepare_visual(action)?.ok_or("缺少外觀候選")?;
    assert!(model.open_palette().is_err());
    model.commit_visual(update)?;
    assert_eq!(model.settings.draft.brand, BrandPreset::Plum);
    Ok(())
}

/// <summary>匯出仍要明確確認。沒有選取時不得用點擊、確認或過期鍵繞過。</summary>
#[test]
fn export_requires_enabled_result_then_fresh_confirmation() -> Result {
    let dir = tempfile::tempdir()?;
    let mut model = Workbench::at(Screen::Records, dir.path().into())?;
    let first = model.open_palette()?;
    assert!(model.palette_query(first, "export"));
    assert!(panel(&model)?.rows().all(|r| r.disabled && !r.active));
    assert_eq!(press(&mut model, Key::Confirm)?, None);
    assert_eq!(press(&mut model, Key::Pick(57))?, None);
    press(&mut model, Key::Cancel)?;
    model.dispatch(Action::SelectPage);
    let second = model.open_palette()?;
    assert!(model.palette_query(second, "匯出 CSV"));
    let vote = panel(&model)?.stamp();
    let action = model.palette_key(vote, Key::Confirm).ok_or("缺少匯出")?;
    assert_eq!(action, Action::Export);
    model.dispatch(action);
    assert!(model.open_palette().is_err());
    assert_eq!(model.palette_key(vote, Key::Confirm), None);
    assert!(dir.path().read_dir()?.next().is_none());
    let id = model.prompt.as_ref().ok_or("缺少提問")?.id;
    model.dispatch(Action::Reply(id, false));
    assert!(dir.path().read_dir()?.next().is_none());
    let third = model.open_palette()?;
    assert!(model.palette_query(third, "卡片"));
    assert_eq!(
        press(&mut model, Key::Confirm)?,
        Some(Action::Layout(RecordViewMode::CardGrid))
    );
    Ok(())
}

/// <summary>組字、未結候選、視窗卸載互斥。放棄候選可以自動回收。</summary>
#[test]
fn compose_retire_and_release() -> Result {
    let dir = tempfile::tempdir()?;
    let mut model = Workbench::at(Screen::Settings, dir.path().into())?;
    model
        .settings
        .form
        .set_composing(Some(bricks_components::apps::FIELD_WORKSPACE_NAME));
    assert!(model.open_palette().is_err());
    model.settings.form.set_composing(None);
    let update = model.prepare_visual(Action::Mode)?;
    assert!(model.open_palette().is_err());
    drop(update);
    let old = model.open_palette()?;
    model.retire_prompt();
    assert!(model.palette().is_none());
    let new = model.open_palette()?;
    assert!(!old.same_open(new));
    model.stop_input();
    assert!(model.palette().is_none());
    assert!(!model.palette_query(new, "PLUM"));
    assert!(model.open_palette().is_err());
    Ok(())
}
