use bricks_tokens::{BrandPreset, ThemeMode};
use bricks_workbench::{Action, Screen, Workbench};
use std::error::Error;

/// <summary>同程序多視窗儲存、重開、衝突與失敗後可重試。</summary>
#[test]
fn save_restore_conflict_and_validation() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let open = || Workbench::at(Screen::Settings, dir.path().into());
    let mut app = open()?;
    let mut peer = open()?;
    app.edit("  ");
    app.dispatch(Action::Save);
    assert!(app.error && !app.settings.save_slot.is_busy());
    app.edit("第二工作室");
    app.dispatch(Action::Mode);
    app.dispatch(Action::Brand(BrandPreset::Sage));
    app.dispatch(Action::Station(4));
    assert_eq!(app.settings.draft.station_id, 0);
    app.dispatch(Action::Station(8));
    app.dispatch(Action::Save);
    assert!(!app.error && !app.settings.is_dirty());
    peer.edit("其他工作室");
    peer.dispatch(Action::Save);
    assert!(peer.error && peer.settings.is_dirty());
    let mut loaded = open()?;
    assert_eq!(loaded.text(), "第二工作室");
    assert_eq!(loaded.theme().appearance.mode, ThemeMode::Dark);
    assert_eq!(loaded.theme().snapshot.root.brand, BrandPreset::Sage);
    assert_eq!(loaded.settings.draft.station_id, 8);
    loaded.edit("暫存");
    loaded.dispatch(Action::Discard);
    let id = loaded.prompt.as_ref().ok_or("缺少對話框")?.id;
    loaded.dispatch(Action::Reply(id, false));
    assert_eq!(loaded.text(), "暫存");
    loaded.dispatch(Action::Discard);
    loaded.dispatch(Action::Reply(id, true));
    assert_eq!(loaded.text(), "暫存");
    let next = loaded.prompt.as_ref().ok_or("舊回覆誤關新視窗")?.id;
    loaded.dispatch(Action::Reply(next, true));
    assert_eq!(loaded.text(), "第二工作室");
    Ok(())
}

/// <summary>頁外匯出、模態攔截與重複回覆只能建立一個新檔。</summary>
#[test]
fn frozen_export_is_single_use() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    app.dispatch(Action::SelectPage);
    app.dispatch(Action::Next);
    app.dispatch(Action::Toggle(2412, false));
    app.dispatch(Action::View);
    app.dispatch(Action::Sort);
    app.edit("2412");
    app.dispatch(Action::Export);
    let id = app.prompt.as_ref().ok_or("缺少對話框")?.id;
    app.dispatch(Action::Clear);
    app.edit("2409");
    assert_eq!(app.text(), "2412");
    assert_eq!(app.records.prepare_export().off_page_count, 5);
    app.dispatch(Action::Reply(id, true));
    app.dispatch(Action::Reply(id, true));
    let mut files = dir.path().read_dir()?;
    let csv = std::fs::read_to_string(files.next().ok_or("未匯出")??.path())?;
    assert_eq!(csv.lines().count(), 7);
    assert!(csv.contains("2418") && !csv.contains("2414"));
    assert!(files.next().is_none());
    Ok(())
}

/// <summary>損壞設定保留原始內容，紀錄視窗仍可獨立開啟。</summary>
#[test]
fn damaged_preferences_are_preserved() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("settings.json");
    std::fs::write(&path, "{")?;
    assert!(Workbench::at(Screen::Settings, dir.path().into()).is_err());
    Workbench::at(Screen::Records, dir.path().into())?;
    assert_eq!(std::fs::read_to_string(path)?, "{");
    Ok(())
}

/// <summary>所有外觀設定都有唯一操作識別，能逐一預覽並從本機檔案復原。</summary>
#[test]
fn all_appearance_controls_round_trip() -> Result<(), Box<dyn Error>> {
    use bricks_tokens::{Density, RadiusScale, SurfaceStyle};
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Settings, dir.path().into())?;
    let controls: Vec<_> = app.groups().into_iter().flat_map(|g| g.controls).collect();
    let mut keys = std::collections::BTreeSet::new();
    for control in &controls {
        assert!(keys.insert(control.key.raw()));
    }
    for action in BrandPreset::ALL
        .map(Action::Brand)
        .into_iter()
        .chain(SurfaceStyle::ALL.map(Action::Surface))
        .chain(RadiusScale::ALL.map(Action::Radius))
        .chain(Density::ALL.map(Action::Density))
    {
        assert!(
            controls
                .iter()
                .any(|control| control.enabled && control.action == action)
        );
        app.dispatch(action);
        assert!(!app.error);
        let draft = &app.settings.draft;
        match action {
            Action::Brand(value) => {
                assert_eq!(draft.brand, value);
            }
            Action::Surface(value) => {
                assert_eq!(draft.surface, value);
            }
            Action::Radius(value) => {
                assert_eq!(draft.radius, value);
            }
            Action::Density(value) => {
                assert_eq!(draft.density, value);
            }
            _ => {
                return Err("不屬於外觀選項".into());
            }
        }
    }
    app.dispatch(Action::Save);
    let restored = Workbench::at(Screen::Settings, dir.path().into())?;
    assert_eq!(restored.settings.baseline, app.settings.draft);
    Ok(())
}

/// <summary>同名站以鍵確認，搜尋草稿與停用站不會覆蓋上次確認值。</summary>
#[test]
fn station_search_confirms_only_enabled_matches() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Settings, dir.path().into())?;
    app.search_station("北站");
    assert!(!app.enabled(Action::Save) && !app.enabled(Action::Station(0)));
    app.confirm_station();
    assert_eq!(app.settings.draft.station_id, 0);
    app.dispatch(Action::Station(4));
    app.move_station(true);
    app.move_station(true);
    app.confirm_station();
    assert_eq!(app.settings.draft.station_id, 8);
    assert!(app.station_query().is_empty());
    app.search_station("山城區");
    app.move_station(true);
    app.confirm_station();
    app.dispatch(Action::Save);
    assert!(!dir.path().join("settings.json").exists());
    app.search_station("不存在");
    assert_eq!(app.groups()[0].controls.len(), 1);
    app.dispatch(Action::ResetStation);
    assert_eq!(app.settings.draft.station_id, 8);
    app.dispatch(Action::Save);
    let reopened = Workbench::at(Screen::Settings, dir.path().into())?;
    assert_eq!(reopened.settings.draft.station_id, 8);
    app.search_station("南區");
    app.dispatch(Action::Discard);
    let prompt = app.prompt.as_ref().ok_or("缺少確認")?.id;
    app.dispatch(Action::Reply(prompt, true));
    assert!(app.station_query().is_empty() && !app.settings.is_dirty());
    Ok(())
}

/// <summary>持有排他鎖時拒絕第二位寫入者，釋放後可用原草稿重試。</summary>
#[test]
fn locked_file_preserves_draft_until_retry() -> Result<(), Box<dyn Error>> {
    use std::fs::{self, File};
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Settings, dir.path().into())?;
    app.edit("基準");
    app.dispatch(Action::Save);
    let path = dir.path().join("settings.json");
    let before = fs::read(&path)?;
    let lock = File::options()
        .read(true)
        .write(true)
        .open(dir.path().join("settings.lock"))?;
    lock.try_lock()?;
    app.edit("待儲存版本");
    app.dispatch(Action::Save);
    assert!(app.error && app.notice.contains("正在儲存"));
    assert_eq!(app.text(), "待儲存版本");
    assert!(!app.settings.save_slot.is_busy());
    assert_eq!(fs::read(&path)?, before);
    drop(lock);
    app.dispatch(Action::Save);
    assert!(!app.error && !app.settings.is_dirty());
    assert_eq!(
        Workbench::at(Screen::Settings, dir.path().into())?.text(),
        "待儲存版本"
    );
    Ok(())
}

/// <summary>寫入與讀取都拒絕原生單行欄位不支援的文字，超過容量也保留原檔。</summary>
#[test]
fn single_line_and_size_limits_match_on_disk() -> Result<(), Box<dyn Error>> {
    use std::fs;
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Settings, dir.path().into())?;
    app.edit("基準");
    app.dispatch(Action::Save);
    let path = dir.path().join("settings.json");
    let original = fs::read(&path)?;
    let mut doc: serde_json::Value = serde_json::from_slice(&original)?;
    for value in [
        "北\0站",
        "海\n岸",
        "海\u{2028}岸",
        "1234567890123456789012345",
    ] {
        fs::write(&path, &original)?;
        app.edit(value);
        app.dispatch(Action::Save);
        assert!(app.error && app.settings.is_dirty());
        assert_eq!(fs::read(&path)?, original);
        doc["name"] = value.into();
        let malformed = serde_json::to_vec(&doc)?;
        fs::write(&path, &malformed)?;
        assert!(Workbench::at(Screen::Settings, dir.path().into()).is_err());
        assert_eq!(fs::read(&path)?, malformed);
    }
    let mut large = original.clone();
    large.resize(8192, b' ');
    fs::write(&path, &large)?;
    assert!(Workbench::at(Screen::Settings, dir.path().into()).is_ok());
    large.push(b' ');
    fs::write(&path, &large)?;
    assert!(Workbench::at(Screen::Settings, dir.path().into()).is_err());
    assert_eq!(fs::read(&path)?, large);
    Ok(())
}

/// <summary>過長的多位元組輸入可在換色、取消放棄後繼續編輯，縮短或確認放棄都能恢復。</summary>
#[test]
fn oversized_name_keeps_host_text_and_blocks_storage() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Settings, dir.path().into())?;
    let initial = app.text().to_owned();
    let paste = "海".repeat(85) + "港";
    app.edit(&paste);
    assert_eq!(app.settings.draft.name, initial);
    assert!(app.error && app.notice.contains("已保留"));
    assert!(!app.enabled(Action::Save) && app.enabled(Action::Discard));
    app.dispatch(Action::Mode);
    app.dispatch(Action::Save);
    assert!(!dir.path().join("settings.json").exists());
    app.dispatch(Action::Discard);
    let id = app.prompt.as_ref().ok_or("沒有放棄確認")?.id;
    app.dispatch(Action::Reply(id, false));
    assert_eq!(app.text(), paste);
    assert!(app.error && !app.enabled(Action::Save));
    app.edit(&initial);
    assert!(!app.error && app.enabled(Action::Save));
    app.edit("新港");
    app.dispatch(Action::Save);
    assert_eq!(
        Workbench::at(Screen::Settings, dir.path().into())?.text(),
        "新港"
    );
    app.edit(&paste);
    app.dispatch(Action::Discard);
    let id = app.prompt.as_ref().ok_or("沒有放棄確認")?.id;
    app.dispatch(Action::Reply(id, true));
    assert_eq!(app.text(), "新港");
    assert!(!app.error && !app.enabled(Action::Discard));
    app.edit("新港二");
    assert!(app.enabled(Action::Save));
    Ok(())
}

/// <summary>掛載間同號候選不能互換。外觀確認前不污染原草稿或已保存的檔案。</summary>
#[test]
fn visual_candidates_are_bound_to_their_publisher() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut a = Workbench::at(Screen::Settings, dir.path().into())?;
    let mut b = Workbench::at(Screen::Settings, dir.path().into())?;
    let original = a.theme().publication_id;
    let proposal = a.prepare_visual(Action::Mode)?.ok_or("缺少候選")?;
    let foreign = b.prepare_visual(Action::Mode)?.ok_or("缺少候選")?;
    assert_eq!(
        proposal.preview().publication_id,
        foreign.preview().publication_id
    );
    assert!(!a.abort_visual(foreign));
    assert_eq!(a.theme().publication_id, original);
    assert_eq!(a.settings.draft.mode, ThemeMode::Light);
    a.commit_visual(proposal)?;
    assert_eq!(a.settings.draft.mode, ThemeMode::Dark);
    a.edit("保留名稱");
    a.dispatch(Action::Discard);
    let reply = Action::Reply(a.prompt.as_ref().ok_or("缺少確認")?.id, true);
    let undo = a.prepare_visual(reply)?.ok_or("缺少還原")?;
    assert_eq!(undo.preview().appearance.mode, ThemeMode::Light);
    assert!(a.abort_visual(undo));
    assert_eq!(a.text(), "保留名稱");
    assert_eq!(a.theme().appearance.mode, ThemeMode::Dark);
    let again = a.prepare_visual(reply)?.ok_or("缺少還原")?;
    a.commit_visual(again)?;
    assert_eq!(a.text(), a.settings.baseline.name);
    assert_eq!(a.theme().appearance.mode, ThemeMode::Light);
    assert!(a.prompt.is_none());
    assert!(!dir.path().join("settings.json").exists());
    Ok(())
}

/// <summary>驗證重入、編輯失效與跨頁撤銷只影響各自的票。</summary>
#[test]
fn name_check_ownership_and_cancel() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Settings, dir.path().into())?;
    let old = app.begin_name_check()?.ok_or("缺少驗證")?;
    app.edit("");
    assert!(!app.finish_name_check(old));
    let previous = app.begin_name_check()?.ok_or("缺少驗證")?;
    let current = app.begin_name_check()?.ok_or("缺少驗證")?;
    assert!(!app.cancel_name_check(previous));
    assert!(app.finish_name_check(current));
    assert!(app.error);
    app.edit("新名稱");
    let new = app.begin_name_check()?.ok_or("缺少驗證")?;
    assert!(app.cancel_name_check(new));
    assert!(!app.settings.form.has_validating_fields());
    app.dispatch(Action::Save);
    assert!(!app.error && !app.settings.is_dirty());
    Ok(())
}

/// <summary>控制項以穩定鍵取出，失敗時回報缺失的項目。</summary>
fn control(app: &Workbench, key: u64) -> Result<bricks_workbench::Control, Box<dyn Error>> {
    app.groups()
        .into_iter()
        .flat_map(|g| g.controls)
        .find(|c| c.key.raw() == key)
        .ok_or_else(|| format!("缺少控制項 {key}").into())
}

/// <summary>頁首的同號核取方塊不可跨頁、跨查詢或重送，部分選取仍以全選為目標。</summary>
#[test]
fn page_check_is_bounded_to_the_original_rows() -> Result<(), Box<dyn Error>> {
    use bricks_workbench::Checked;
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    let header = control(&app, 53)?;
    let state = |app: &Workbench| header.choice(app).map(|c| c.state);
    assert_eq!(state(&app), Some(Checked::Off));
    let first = header.intent(&app).ok_or("缺少全選")?;
    app.dispatch(Action::Next);
    assert!(app.resolve_choice(first).is_none());
    app.dispatch(Action::Previous);
    assert!(control(&app, 3414)?.intent(&app).is_none());
    let row = control(&app, 3418)?.intent(&app).ok_or("缺少第一列")?;
    app.dispatch(app.resolve_choice(row).ok_or("第一列失效")?);
    assert_eq!(state(&app), Some(Checked::Mixed));
    assert!(app.resolve_choice(first).is_none());
    assert!(app.resolve_choice(row).is_none());
    let mixed = header.intent(&app).ok_or("缺少部分選取")?;
    app.dispatch(app.resolve_choice(mixed).ok_or("部分選取失效")?);
    assert_eq!(state(&app), Some(Checked::On));
    assert_eq!(app.records.store.selected_count(), 5);
    let cancel = header.intent(&app).ok_or("缺少取消全選")?;
    app.edit("海");
    assert!(app.resolve_choice(cancel).is_none());
    app.edit("找不到的搜尋條件");
    assert!(header.intent(&app).is_none());
    Ok(())
}

/// <summary>兩組單選各有一個循序焦點，首尾循環，外觀與回覆票會阻擋遲到的命令。</summary>
#[test]
fn radio_roving_focus_and_switch_replay() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Settings, dir.path().into())?;
    let mode = control(&app, 10)?.intent(&app).ok_or("缺少模式")?;
    let other = control(&app, 60)?.intent(&app).ok_or("缺少直角")?;
    app.dispatch(app.resolve_choice(mode).ok_or("模式失效")?);
    assert!(app.resolve_choice(mode).is_none());
    assert!(app.resolve_choice(other).is_none());
    for start in [60, 63] {
        let first = control(&app, start)?;
        let end = control(&app, start + 2)?;
        assert_eq!(
            app.radio_step(first.key, false),
            Some((end.key, end.action))
        );
        assert_eq!(
            app.radio_step(end.key, true),
            Some((first.key, first.action))
        );
        app.dispatch(first.action);
        assert!(control(&app, start)?.tab_stop(&app));
        assert!(!control(&app, start + 1)?.tab_stop(&app));
        assert!(!control(&app, start + 2)?.tab_stop(&app));
    }
    let tabs = app
        .groups()
        .into_iter()
        .flat_map(|g| g.controls)
        .filter(|c| (60..66).contains(&c.key.raw()) && c.tab_stop(&app))
        .count();
    assert_eq!(tabs, 2);
    let revert = control(&app, 10)?.intent(&app).ok_or("缺少模式")?;
    app.dispatch(Action::Discard);
    assert!(app.resolve_choice(revert).is_none());
    Ok(())
}

/// <summary>相同資料、相同頁或同樣的搜尋結果都不足以讓前一次掛載的意圖生效。</summary>
#[test]
fn header_cannot_cross_windows_or_republished_order() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    let other = Workbench::at(Screen::Records, dir.path().into())?;
    let header = control(&app, 53)?.intent(&app).ok_or("缺少全選")?;
    assert!(other.resolve_choice(header).is_none());
    // 所有樣本編號都包含 24，第一頁的鍵和選取版次不變。
    app.edit("24");
    assert_eq!(app.records.current_page_keys(), header.stamp.keys);
    assert!(app.resolve_choice(header).is_none());
    Ok(())
}

/// <summary>空態清除的是搜尋文字。合成中不可清除，清除後仍可匯出原先的選取。</summary>
#[test]
fn no_matches_resets_search_only() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    app.dispatch(Action::SelectPage);
    app.edit("沒有這筆印件");
    let reset = control(&app, 58)?;
    assert_eq!(reset.activation(&app), Some(Action::ResetSearch));
    assert!(!app.enabled(Action::SelectPage));
    assert!(app.enabled(Action::Export));
    app.settings
        .form
        .set_composing(Some(bricks_components::apps::FIELD_WORKSPACE_NAME));
    app.dispatch(Action::ResetSearch);
    assert!(!app.text().is_empty());
    app.settings.form.set_composing(None);
    app.dispatch(Action::ResetSearch);
    assert!(app.text().is_empty());
    assert_eq!(app.records.summary().selected, 5);
    assert!(control(&app, 58).is_err());
    app.dispatch(Action::Clear);
    assert_eq!(app.records.summary().selected, 0);
    assert!(!app.enabled(Action::Export));
    Ok(())
}

/// <summary>父程序持鎖時等候另一個前景測試程序嘗試保存，再放鎖重跑。兩輪都只使用本測試建立的目錄。</summary>
#[test]
fn foreground_process_lock_and_conflict() -> Result<(), Box<dyn Error>> {
    use std::{env, fs, process::Command};
    const STEP: &str = "BRICKS_TEST_LOCK_PHASE";
    if let Ok(phase) = env::var(STEP) {
        let dir = env::current_dir()?.canonicalize()?;
        if dir.parent() != Some(env::temp_dir().canonicalize()?.as_path())
            || !dir
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("bricks-lock-"))
            || !dir.join(".lock-test").is_file()
        {
            return Err("測試程序只允許在專用暫存目錄執行".into());
        }
        let mut peer = Workbench::at(Screen::Settings, dir)?;
        assert_eq!(peer.text(), "共同基準");
        peer.edit("第二程序");
        peer.dispatch(Action::Save);
        if phase == "locked" {
            assert!(peer.error && peer.notice.contains("正在儲存"));
            assert!(peer.settings.is_dirty() && !peer.settings.save_slot.is_busy());
        } else {
            assert_eq!(phase, "released");
            assert!(!peer.error && !peer.settings.is_dirty());
        }
        println!("已驗證第二程序 {phase}");
        return Ok(());
    }
    let folder = tempfile::Builder::new().prefix("bricks-lock-").tempdir()?;
    let dir = folder.path();
    fs::write(dir.join(".lock-test"), "")?;
    let mut parent = Workbench::at(Screen::Settings, dir.into())?;
    parent.edit("共同基準");
    parent.dispatch(Action::Save);
    assert!(!parent.error);
    let path = dir.join("settings.json");
    let bytes = fs::read(&path)?;
    let lock = fs::File::options()
        .read(true)
        .write(true)
        .open(dir.join("settings.lock"))?;
    lock.try_lock()?;
    let run = |phase: &str| -> Result<(), Box<dyn Error>> {
        // output 等候子程序退出才交還控制，不依賴計時或背景工作。
        let output = Command::new(env::current_exe()?)
            .args([
                "--exact",
                "foreground_process_lock_and_conflict",
                "--nocapture",
                "--test-threads=1",
            ])
            .current_dir(dir)
            .env(STEP, phase)
            .output()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            String::from_utf8_lossy(&output.stdout).contains(&format!("已驗證第二程序 {phase}"))
        );
        Ok(())
    };
    run("locked")?;
    assert_eq!(fs::read(&path)?, bytes);
    drop(lock);
    run("released")?;
    parent.edit("仍持有舊基準");
    parent.dispatch(Action::Save);
    assert!(parent.error && parent.notice.contains("其他視窗"));
    assert!(parent.settings.is_dirty() && !parent.settings.save_slot.is_busy());
    assert_eq!(
        Workbench::at(Screen::Settings, dir.into())?.text(),
        "第二程序"
    );
    Ok(())
}

/// <summary>三種檢視使用同一筆選取。跨檢視或換位的舊回覆不能切換新一輪的控制項。</summary>
#[test]
fn record_layout_invalidates_retained_choices() -> Result<(), Box<dyn Error>> {
    use bricks_workbench::{RecordColumn::*, RecordViewMode::*};
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    let intent = |app: &Workbench, key: u64| {
        app.groups()
            .into_iter()
            .flat_map(|g| g.controls)
            .find(|c| c.key.raw() == key)
            .and_then(|c| c.intent(app))
    };
    let original = intent(&app, 3418).ok_or("未找到首列")?;
    let tab = intent(&app, 72).ok_or("缺少表格入口")?;
    assert_eq!(
        app.radio_step(bricks_tokens::MountId::try_from(70)?, false)
            .map(|(_, a)| a),
        Some(Action::Layout(Table))
    );
    app.dispatch(Action::Layout(CardGrid));
    assert_eq!(app.resolve_choice(tab), None);
    app.dispatch(Action::Layout(Table));
    assert_eq!(app.resolve_choice(original), None);
    let before = intent(&app, 93).ok_or("缺少負責人")?;
    app.dispatch(Action::RotateColumns);
    assert_eq!(app.resolve_choice(before), None);
    assert!(app.column_visible(Owner));
    assert!(!app.enabled(Action::ShowColumn(Number)));
    app.dispatch(Action::SortColumn(Station, false));
    app.dispatch(Action::SortColumn(Number, true));
    app.dispatch(Action::ShowColumn(Owner));
    let grid = app
        .groups()
        .into_iter()
        .find(|g| g.header_count() > 0)
        .ok_or("未呈現表格")?;
    assert_eq!(grid.header_count(), 3);
    assert_eq!(grid.controls[3].cells, ["南區", "南境旅行手冊"]);
    assert_eq!(grid.controls[1].primary_sort(&app), Some("ascending"));
    assert_eq!(grid.controls[0].primary_sort(&app), None);
    app.dispatch(Action::Toggle(2405, false));
    app.dispatch(Action::Layout(List));
    assert!(!app.enabled(Action::SortColumn(Station, false)));
    assert_eq!(app.records.current_page_keys()[0], 2405);
    assert!(app.records.store.is_selected(2405));
    Ok(())
}

/// <summary>空表仍保留所有可見表頭，唯一剩餘的固定編號欄仍可勾選可用列。</summary>
#[test]
fn empty_table_and_single_column() -> Result<(), Box<dyn Error>> {
    use bricks_workbench::{RecordColumn::*, RecordViewMode::Table};
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    app.dispatch(Action::Layout(Table));
    for col in [Station, Title, Owner] {
        app.dispatch(Action::ShowColumn(col));
    }
    assert!(!app.enabled(Action::RotateColumns));
    app.edit("沒有結果");
    assert!(
        app.groups()
            .iter()
            .any(|g| g.header_count() == 1 && g.controls.len() == 1)
    );
    assert!(!app.enabled(Action::SelectPage));
    app.dispatch(Action::ResetSearch);
    app.dispatch(Action::Resize);
    app.dispatch(Action::SelectPage);
    assert_eq!(app.records.store.selected_count(), 3);
    assert!(app.groups().iter().any(|g| g.header_count() == 1
        && g.controls.len() == 4
        && g.controls.iter().all(|c| c.cells.is_empty())));
    Ok(())
}

/// <summary>收合時移除、清除與重新勾選，舊的條件指令不能改變新版或其他視窗。</summary>
#[test]
fn facet_receipts_and_collapsed_removal() -> Result<(), Box<dyn Error>> {
    use bricks_workbench::RecordFacet::South;
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    let mut peer = Workbench::at(Screen::Records, dir.path().into())?;
    assert!(!app.enabled(Action::Filter(South, true)));
    assert!(control(&app, 121).is_err());
    app.dispatch(Action::Panel(true));
    peer.dispatch(Action::Panel(true));
    let old = control(&app, 121)?.intent(&app).ok_or("缺少南區")?;
    assert!(peer.resolve_choice(old).is_none());
    app.dispatch(Action::Panel(false));
    app.dispatch(Action::Panel(true));
    assert!(app.resolve_choice(old).is_none());
    let current = control(&app, 121)?.intent(&app).ok_or("缺少南區")?;
    app.dispatch(app.resolve_choice(current).ok_or("選取失敗")?);
    assert!(app.resolve_choice(current).is_none());
    assert!(control(&app, 121)?.chip(&app).is_some_and(|v| v.pressed));
    app.dispatch(Action::Panel(false));
    assert!(control(&app, 121).is_err());
    let close = control(&app, 131)?;
    assert!(
        close
            .tag()
            .is_some_and(|tag| tag.closable && tag.label == "南區")
    );
    app.edit("241");
    app.dispatch(close.action);
    assert!(app.records.filters().is_empty());
    assert_eq!(app.text(), "241");
    app.dispatch(Action::Panel(true));
    app.dispatch(Action::Filter(South, true));
    app.dispatch(close.action);
    assert!(app.records.filters().contains(South));
    app.dispatch(Action::ResetSearch);
    assert_eq!(app.records.scope_counts().matched, 5);
    app.edit("2418");
    assert_eq!(app.records.scope_counts().matched, 0);
    app.dispatch(Action::ClearFilters);
    assert_eq!(app.text(), "2418");
    assert_eq!(app.records.current_page_keys()[0], 2418);
    Ok(())
}

/// <summary>同時有本頁、其他頁及條件外三種選取時驗證提醒、匯出內容、取消和重複回覆。</summary>
#[test]
fn filter_warning_and_export_contents() -> Result<(), Box<dyn Error>> {
    use bricks_workbench::RecordFacet::Harbor;
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Records, dir.path().into())?;
    app.dispatch(Action::SelectPage);
    app.dispatch(Action::Next);
    app.dispatch(Action::Toggle(2409, false));
    app.dispatch(Action::Panel(true));
    app.dispatch(Action::Resize);
    app.dispatch(Action::Filter(Harbor, true));
    let scope = app.records.scope_counts();
    assert_eq!((scope.on_page, scope.other_pages, scope.hidden), (2, 1, 3));
    assert_eq!(scope.cards()[2].spec().value, "3 筆");
    app.dispatch(Action::Export);
    let prompt = app.prompt.clone().ok_or("無確認")?;
    assert!(
        prompt
            .message
            .contains("本頁 2 筆、其他頁 1 筆、搜尋或篩選隱藏 3 筆")
    );
    for id in [2417, 2416, 2413] {
        assert!(prompt.message.contains(&format!("#{id}")));
    }
    for id in [2418, 2415, 2409, 2414] {
        assert!(!prompt.message.contains(&format!("#{id}")));
    }
    app.dispatch(Action::ClearFilters);
    assert_eq!(scope, app.records.scope_counts());
    app.dispatch(Action::Reply(prompt.id, false));
    app.dispatch(Action::Reply(prompt.id, true));
    assert_eq!(dir.path().read_dir()?.count(), 0);
    app.dispatch(Action::Export);
    app.dispatch(Action::Reply(app.prompt.as_ref().ok_or("無確認")?.id, true));
    let file = dir.path().read_dir()?.next().ok_or("沒有輸出")??;
    let csv = std::fs::read_to_string(file.path())?;
    assert_eq!(csv.lines().count(), 7);
    for key in [2418, 2417, 2416, 2415, 2413, 2409] {
        assert!(csv.contains(&key.to_string()));
    }
    Ok(())
}
