use super::*;

type Test = Result<(), Box<dyn std::error::Error>>;

/// <summary>相同輸入可在協議快取上重播，勿再次分配票證或業務序號。</summary>
fn message(initial: &Value, sequence: &str, command: Command) -> Envelope {
    Envelope {
        page: initial["page"].as_str().unwrap_or_default().to_owned(),
        token: initial["token"].as_str().unwrap_or_default().to_owned(),
        sequence: sequence.to_owned(),
        command,
    }
}

/// <summary>測試送出的確認與網頁使用同一份序列及完整收據。</summary>
fn ack(initial: &Value, index: usize) -> Result<Envelope, serde_json::Error> {
    let ticket = &initial["data"]["tickets"][index];
    Ok(message(
        initial,
        ticket["serial"].as_str().unwrap_or_default(),
        Command::Applied {
            ticket: serde_json::from_value(ticket.clone())?,
        },
    ))
}

/// <summary>用手動喚醒代替睡眠，確定過期與新任務恰好交錯時的行為。</summary>
fn queue(owner: &mut ManagedWindow, stage: Stage) -> Arc<Stage> {
    let tag = Arc::new(stage);
    owner.install.stage = Some(tag.clone());
    tag
}

/// <summary>同一個握手階段跨兩次導覽時，舊計時器不得取消新頁。逾期命令先到仍須被拒。</summary>
#[test]
fn handshake_deadline_is_scoped_to_navigation() -> Test {
    let (host, model) = DesktopWindow::at(Screen::Settings, std::path::PathBuf::new())?;
    let mut owner = ManagedWindow::new(host, model, false);
    let budget = &owner.install.budget;
    assert_eq!(
        [budget.handshake, budget.ack, budget.observation].map(|v| v.as_secs()),
        [5, 2, 2]
    );
    let old = queue(&mut owner, Stage::Handshake);
    owner.loading();
    let new = queue(&mut owner, Stage::Handshake);
    assert!(owner.elapsed(&old).is_none());
    assert!(!owner.install.expired);
    owner.install.deadline = Some(tokio::time::Instant::now());
    assert_eq!(
        owner.begin_page([1; 32], 1),
        Err("bridge.handshake_timeout")
    );
    assert!(owner.install.expired && owner.page.is_none());
    owner.loading();
    owner.begin_page([2; 32], 1)?;
    assert!(owner.elapsed(&new).is_none() && !owner.install.expired);
    owner.destroyed()?;
    Ok(())
}

/// <summary>T-01。首次確認、唯一查詢、同票讀回及兩條業務命令各自從原序列開始。</summary>
#[test]
fn observation_replays_only_the_original_receipt() -> Test {
    let (host, model) = DesktopWindow::at(Screen::Records, std::path::PathBuf::new())?;
    let mut owner = ManagedWindow::new(host, model, false);
    let page = owner.begin_page([1; 32], 1)?;
    let key = owner.active()?.installing().ok_or("pending")?;
    let install = queue(&mut owner, Stage::Install(key.clone()));
    let early = owner.active()?.receive(ack(&page, 0)?)?;
    assert!(owner.install.tracks(&key));
    let query = owner.elapsed(&install).ok_or("query")?;
    assert_eq!(query.pending, key);
    assert!(!query.expired);
    let timeout = queue(&mut owner, Stage::Observe(key.clone()));
    assert!(owner.elapsed(&install).is_none());
    assert_eq!(owner.active()?.receive(ack(&page, 0)?)?, early);
    assert_eq!(owner.active()?.installing(), Some(key));
    let result = owner.active()?.receive(ack(&page, 1)?)?;
    assert_eq!(result["stable"], true);
    assert_eq!(owner.active()?.receive(ack(&page, 1)?)?, result);
    assert!(owner.elapsed(&timeout).is_none());
    assert_eq!(owner.active()?.bridge.phase(), TauriBridgePhase::Stable);
    owner.active()?.receive(message(
        &page,
        "1",
        Command::Edit {
            value: "海".into()
        },
    ))?;
    owner
        .active()?
        .receive(message(&page, "1", Command::QuickOpen))?;
    owner.destroyed()?;
    Ok(())
}

/// <summary>LC-22、T-11、T-12。基準安裝逾期時凍結舊狀態，重載以同一發布、新請求協調，不自動接受遲到的確認。</summary>
#[test]
fn silence_requires_an_explicit_fresh_baseline() -> Test {
    let (host, model) = DesktopWindow::at(Screen::Settings, std::path::PathBuf::new())?;
    let mut owner = ManagedWindow::new(host, model, false);
    let page = owner.begin_page([1; 32], 1)?;
    let key = owner.active()?.installing().ok_or("pending")?;
    owner.active()?.receive(ack(&page, 0)?)?;
    let install = queue(&mut owner, Stage::Install(key.clone()));
    assert!(!owner.elapsed(&install).ok_or("query")?.expired);
    let timeout = queue(&mut owner, Stage::Observe(key.clone()));
    owner.install.deadline = Some(tokio::time::Instant::now());
    owner.expire_before_input();
    assert!(owner.elapsed(&timeout).is_none());
    assert_eq!(owner.active()?.bridge.phase(), TauriBridgePhase::Degraded);
    for work in [
        ack(&page, 0)?,
        ack(&page, 1)?,
        message(&page, "1", Command::QuickOpen),
    ] {
        assert_eq!(
            owner.active()?.receive(work).map_err(|e| e.code),
            Err("tauri.bridge_degraded")
        );
    }
    owner.loading();
    let next = owner.begin_page([2; 32], 1)?;
    assert_eq!(page["data"]["publication"], next["data"]["publication"]);
    assert_ne!(next["page"], page["page"]);
    assert_ne!(next["data"]["tickets"][0]["request"], key.request);
    assert!(owner.active()?.receive(ack(&page, 1)?).is_err());
    assert_eq!(owner.active()?.receive(ack(&next, 0)?)?["stable"], false);
    assert_eq!(owner.active()?.receive(ack(&next, 1)?)?["stable"], true);
    owner.destroyed()?;
    Ok(())
}

/// <summary>T-08。查詢已入列時先關閉視窗，舊工作不再持有公開效果或改變結案數。</summary>
#[test]
fn close_cancels_a_queued_observation() -> Test {
    let (host, model) = DesktopWindow::at(Screen::Records, std::path::PathBuf::new())?;
    let mut owner = ManagedWindow::new(host, model, false);
    owner.begin_page([1; 32], 1)?;
    let key = owner.active()?.installing().ok_or("pending")?;
    let timeout = queue(&mut owner, Stage::Observe(key));
    owner.request_close();
    assert!(owner.elapsed(&timeout).is_none());
    assert!(owner.active().is_err() && owner.install.stage.is_none());
    assert_eq!(owner.host.progress()?.resources, 2);
    owner.destroyed()?;
    assert!(owner.elapsed(&timeout).is_none());
    assert_eq!(owner.host.progress()?.resources, 0);
    Ok(())
}
