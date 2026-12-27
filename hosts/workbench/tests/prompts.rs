//! 確認視窗的業務操作、背景封鎖和交接目標。
use bricks_workbench::{Action, Screen, Workbench};
use std::error::Error;

/// <summary>兩個工作台共享資料夾且以相同順序操作，甲的確認不能捨棄乙的草稿或產生匯出。</summary>
#[test]
fn identical_actions_do_not_cross_workbenches() -> Result<(), Box<dyn Error>> {
    for screen in [Screen::Records, Screen::Settings] {
        let dir = tempfile::tempdir()?;
        let open = || -> Result<_, Box<dyn Error>> {
            let mut model = Workbench::at(screen, dir.path().into())?;
            if screen == Screen::Records {
                model.dispatch(Action::SelectPage);
                model.dispatch(Action::Export);
            } else {
                model.edit("新草稿");
                model.dispatch(Action::Discard);
            }
            let reply = Action::Reply(model.prompt.as_ref().ok_or("未收到提問")?.id, true);
            Ok((model, reply))
        };
        let (mut a, first) = open()?;
        let (mut b, second) = open()?;
        b.dispatch(first);
        assert!(b.enabled(second));
        assert_eq!(dir.path().read_dir()?.count(), 0);
        if screen == Screen::Settings {
            assert_eq!(b.text(), "新草稿");
        }
        a.dispatch(first);
        assert!(!a.enabled(first));
        b.dispatch(second);
        assert!(!b.enabled(second));
        assert_eq!(
            dir.path().read_dir()?.count(),
            if screen == Screen::Settings { 0 } else { 2 }
        );
    }
    Ok(())
}

/// <summary>重開以取消為起點，舊票不得改焦點或交付。確認後原按鈕已停用，應交接給編輯器。</summary>
#[test]
fn focus_handoff_is_bound_to_one_prompt() -> Result<(), Box<dyn Error>> {
    use bricks_workbench::PromptTarget;
    let dir = tempfile::tempdir()?;
    let mut model = Workbench::at(Screen::Settings, dir.path().into())?;
    let original = model.text().to_owned();
    model.edit("暫存");
    model.dispatch(Action::Discard);
    let first = model.prompt.as_ref().ok_or("缺少提問")?.id;
    assert_eq!(model.pending_prompts(), 1);
    assert_eq!(model.prompt_positive(first), Some(false));
    assert!(model.prompt_tab(first));
    assert_eq!(model.prompt_positive(first), Some(true));
    model.edit("不應寫入");
    model.dispatch(Action::Save);
    assert!(dir.path().read_dir()?.next().is_none());
    model.dispatch(Action::Reply(first, false));
    assert_eq!(model.text(), "暫存");
    assert!(
        matches!(model.take_prompt_target(first,true),Some(PromptTarget::Control(m)) if m.raw()==40)
    );
    assert!(model.take_prompt_target(first, true).is_none());
    model.dispatch(Action::Discard);
    let second = model.prompt.as_ref().ok_or("缺少新提問")?.id;
    assert_ne!(first, second);
    assert!(!model.prompt_tab(first));
    assert_eq!(model.prompt_positive(second), Some(false));
    model.dispatch(Action::Reply(first, true));
    assert_eq!(model.pending_prompts(), 1);
    assert!(model.prompt_tab(second));
    model.dispatch(Action::Reply(first, false));
    assert_eq!(model.prompt_positive(second), Some(true));
    model.dispatch(Action::Reply(second, true));
    assert_eq!(model.pending_prompts(), 0);
    assert_eq!(model.text(), original);
    assert_eq!(
        model.take_prompt_target(second, true),
        Some(PromptTarget::Field)
    );
    Ok(())
}

/// <summary>重載、放棄復焦、取消與關閉都不能留下可寫檔的匯出票或另一輪的復焦請求。</summary>
#[test]
fn unmount_disarms_export_and_handoff() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut model = Workbench::at(Screen::Records, dir.path().into())?;
    model.dispatch(Action::SelectPage);
    for step in 0..4 {
        model.dispatch(Action::Export);
        let id = model.prompt.as_ref().ok_or("未顯示匯出確認")?.id;
        if step == 0 {
            model.retire_prompt();
        } else if step == 3 {
            model.stop_input();
        } else {
            model.dispatch(Action::Reply(id, false));
            if step == 1 {
                assert_eq!(model.take_prompt_target(id, false), None);
            } else {
                model.edit("潮汐");
            }
        }
        assert!(model.take_prompt_target(id, true).is_none());
        model.dispatch(Action::Reply(id, true));
        assert_eq!(model.pending_prompts(), 0);
        assert!(dir.path().read_dir()?.next().is_none());
    }
    Ok(())
}

/// <summary>取消前後畫面可以完全相同。確認視窗開啟前排隊的選項、外觀及按鍵仍應過期。</summary>
#[test]
fn input_before_cancel_cannot_be_replayed() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut model = Workbench::at(Screen::Settings, dir.path().into())?;
    model.edit("測試");
    let old = model.input_stamp();
    let switch = model
        .groups()
        .into_iter()
        .flat_map(|g| g.controls)
        .find(|c| c.action == Action::Mode)
        .ok_or("缺少開關")?;
    let intent = switch.intent(&model).ok_or("開關停用")?;
    let visual = model.prepare_visual(Action::Mode)?.ok_or("缺少候選")?;
    let before = model.theme().publication_id;
    model.dispatch(Action::Discard);
    let id = model.prompt.as_ref().ok_or("未開啟")?.id;
    let modal = model.input_stamp();
    assert_ne!(old, modal);
    assert_eq!(model.resolve_choice(intent), None);
    model.dispatch(Action::Reply(id, false));
    assert_ne!(old, model.input_stamp());
    assert_ne!(modal, model.input_stamp());
    assert_eq!(model.resolve_choice(intent), None);
    assert!(model.commit_visual(visual).is_err());
    assert_eq!(model.theme().publication_id, before);
    let next = model.prepare_visual(Action::Mode)?.ok_or("候選未釋放")?;
    model.commit_visual(next)?;
    assert_ne!(model.theme().publication_id, before);
    assert!(model.take_prompt_target(id, true).is_none());
    Ok(())
}

/// <summary>跨窗錯投候選不得釋放正確視窗的提問和候選，錯投後兩邊均可繼續。</summary>
#[test]
fn discard_candidate_is_owned_by_the_original_window() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let open = || -> Result<_, Box<dyn Error>> {
        let mut model = Workbench::at(Screen::Settings, dir.path().into())?;
        model.edit("修改中");
        model.dispatch(Action::Discard);
        let id = model.prompt.as_ref().ok_or("未開啟")?.id;
        let visual = model
            .prepare_visual(Action::Reply(id, true))?
            .ok_or("沒有候選")?;
        Ok((model, id, visual))
    };
    let (mut a, first, left) = open()?;
    let (mut b, second, right) = open()?;
    assert_eq!(first.raw(), second.raw());
    assert_ne!(first, second);
    assert!(b.commit_visual(left).is_err());
    assert_eq!(b.pending_prompts(), 1);
    assert_eq!(b.text(), "修改中");
    b.commit_visual(right)?;
    assert_eq!(b.pending_prompts(), 0);
    assert_ne!(b.text(), "修改中");
    a.dispatch(Action::Reply(first, false));
    assert_eq!(a.text(), "修改中");
    assert_eq!(a.pending_prompts(), 0);
    assert!(a.prepare_visual(Action::Mode)?.is_some());
    Ok(())
}

/// <summary>保留候選時只能有一張。宿主放棄未安裝的候選後下一輪可準備新票，關窗則立即作廢。</summary>
#[test]
fn dropped_candidate_releases_only_its_own_slot() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut model = Workbench::at(Screen::Settings, dir.path().into())?;
    let a = model.prepare_visual(Action::Mode)?.ok_or("未建立")?;
    assert!(model.prepare_visual(Action::Mode).is_err());
    let rev = a.preview().publication_id;
    drop(a);
    let b = model.prepare_visual(Action::Mode)?.ok_or("未回收")?;
    assert_ne!(b.preview().publication_id, rev);
    model.stop_input();
    assert!(!model.settings.publisher.has_pending_preparation());
    assert!(model.commit_visual(b).is_err());
    Ok(())
}

/// <summary>LIST-13、LIST-33。同鍵重掛後的舊提問不能寫檔。原視窗重新選取再確認只能建立一份檔案。</summary>
#[test]
fn export_cannot_cross_identical_record_mounts() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut a = Workbench::at(Screen::Records, dir.path().into())?;
    let mut b = Workbench::at(Screen::Records, dir.path().into())?;
    for model in [&mut a, &mut b] {
        model.dispatch(Action::SelectPage);
    }
    a.dispatch(Action::Export);
    let reply = Action::Reply(a.prompt.as_ref().ok_or("缺少原提問")?.id, true);
    assert_eq!(a.records.prepare_export(), b.records.prepare_export());
    std::mem::swap(&mut a.records, &mut b.records);
    a.dispatch(reply);
    assert!(a.error && a.prompt.is_none());
    assert_eq!(dir.path().read_dir()?.count(), 0);
    a.dispatch(Action::Export);
    let confirmed = Action::Reply(a.prompt.as_ref().ok_or("缺少新提問")?.id, true);
    a.dispatch(confirmed);
    a.dispatch(confirmed);
    let mut files = dir.path().read_dir()?;
    let csv = std::fs::read_to_string(files.next().ok_or("沒有匯出")??.path())?;
    assert_eq!(csv.lines().count(), 6);
    assert!(files.next().is_none());
    Ok(())
}

/// <summary>背景重新整理及同鍵取代後舊資料不可匯出，使用者仍能清除選取。</summary>
#[test]
fn unavailable_records_disable_export_but_keep_clear() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut model = Workbench::at(Screen::Records, dir.path().into())?;
    model.dispatch(Action::SelectPage);
    assert!(model.enabled(Action::Export));
    let request = model
        .records
        .store
        .begin_query(bricks_tokens::RequestId::try_from(1)?);
    assert!(!model.enabled(Action::Export));
    assert!(model.records.store.fail_query(request));
    assert!(!model.enabled(Action::Export));
    model.records.store.publish_collection(&[])?;
    assert!(!model.enabled(Action::Export));
    assert!(model.enabled(Action::Clear));
    model.dispatch(Action::Clear);
    assert_eq!(model.records.store.selected_count(), 0);
    assert_eq!(dir.path().read_dir()?.count(), 0);
    Ok(())
}
