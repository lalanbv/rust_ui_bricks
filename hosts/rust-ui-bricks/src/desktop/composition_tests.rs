//! 直接送入桌面範例的 egui 事件回合，區分候選文字、已確認值和取消。
use super::*;
use egui::{Event, ImeEvent, RawInput};
use std::error::Error;

/// <summary>每次以隔離的工作台與新編輯器啟動，不使用系統的輸入法和使用者設定。</summary>
fn editor(screen: Screen, station: bool) -> Result<(Context, App), Box<dyn Error>> {
    let ctx = Context::default();
    let mut app = App::new(Workbench::at(screen, std::path::PathBuf::new())?, false)?;
    frame(&ctx, &mut app, vec![]);
    let mount = if station {
        app.station_field
    } else {
        app.field
    };
    focus(&ctx, mount);
    frame(&ctx, &mut app, vec![]);
    Ok((ctx, app))
}

/// <summary>與原生應用共用欄位識別，變更焦點後由下一輪讀取結果。</summary>
fn focus(ctx: &Context, mount: MountId) {
    ctx.memory_mut(|m| m.request_focus(Id::new("workbench").with(("field", mount))));
}

/// <summary>透過實際編輯器和本輪的動作守衛，不直接寫入值。</summary>
fn frame(ctx: &Context, app: &mut App, events: Vec<Event>) -> bool {
    let output = ctx.run(
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(760., 720.),
            )),
            events,
            ..RawInput::default()
        },
        |ctx| app.draw(ctx),
    );
    // 正式緩衝區不再保存候選字，因此直接核對本輪繪製命令。
    output.shapes.iter().any(|entry| {
        matches!(&entry.shape,
        egui::Shape::Text(text) if text.galley.text().contains("bei"))
    })
}

/// <summary>模擬跨幀預編輯。候選文字可見，但不可以造成工作台查詢或儲存。</summary>
fn start(ctx: &Context, app: &mut App) {
    let painted = frame(
        ctx,
        app,
        vec![
            Event::Ime(ImeEvent::Enabled),
            Event::Ime(ImeEvent::Preedit("bei".into())),
        ],
    );
    assert!(painted, "未顯示候選文字");
    assert!(app.data.settings.form.is_composing());
    assert!(!app.data.enabled(Action::Save));
}

/// <summary>直接關閉組字，未送出空預編輯。三個欄位都需保留原本的正式值。</summary>
#[test]
fn cancel_without_empty_preedit() -> Result<(), Box<dyn Error>> {
    for (screen, station) in [
        (Screen::Settings, false),
        (Screen::Settings, true),
        (Screen::Records, false),
    ] {
        let (ctx, mut app) = editor(screen, station)?;
        let before = app.buffer.clone();
        start(&ctx, &mut app);
        assert_eq!(app.station_buffer, "");
        assert_eq!(app.buffer, before);
        assert_eq!(app.data.text(), before);
        assert!(!frame(&ctx, &mut app, vec![Event::Ime(ImeEvent::Disabled)]));
        frame(&ctx, &mut app, vec![]);
        assert!(!app.data.settings.form.is_composing());
        assert_eq!(app.data.text(), before);
        assert_eq!(app.buffer, before);
        assert_eq!(app.data.station_query(), "");
        assert_eq!(app.station_buffer, "");
    }
    Ok(())
}

/// <summary>組字中的欄位切換到另一個編輯器，候選文字與組字鎖都不可移轉。</summary>
#[test]
fn focus_change_cancels_preedit() -> Result<(), Box<dyn Error>> {
    let (ctx, mut app) = editor(Screen::Settings, true)?;
    start(&ctx, &mut app);
    let before = app.buffer.clone();
    focus(&ctx, app.field);
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    assert!(!app.data.settings.form.is_composing());
    assert_eq!(app.station_buffer, "");
    frame(
        &ctx,
        &mut app,
        vec![Event::Ime(ImeEvent::Commit("北".into()))],
    );
    assert_eq!(app.data.text(), before);
    frame(&ctx, &mut app, vec![Event::Text("南".into())]);
    assert!(app.data.text().ends_with('南'));
    assert_eq!(app.data.station_query(), "");
    Ok(())
}

/// <summary>確認一個中文字，再收到關閉組字的通知，不撤回也不重複附加。</summary>
#[test]
fn commit_only_once() -> Result<(), Box<dyn Error>> {
    let (ctx, mut app) = editor(Screen::Records, false)?;
    start(&ctx, &mut app);
    frame(
        &ctx,
        &mut app,
        vec![Event::Ime(ImeEvent::Commit("北".into()))],
    );
    assert_eq!(app.data.text(), "北");
    frame(&ctx, &mut app, vec![Event::Ime(ImeEvent::Disabled)]);
    assert_eq!(app.buffer, "北");
    assert_eq!(app.data.text(), "北");
    Ok(())
}

/// <summary>從中段取代漢字。取消需還原選取與原字，送出只替換所選的純量值。</summary>
#[test]
fn selected_chinese_range_survives_cancel() -> Result<(), Box<dyn Error>> {
    let (ctx, mut app) = editor(Screen::Records, false)?;
    frame(&ctx, &mut app, vec![Event::Text("甲台乙".into())]);
    let id = Id::new("workbench").with(("field", app.field));
    let mut state = egui::TextEdit::load_state(&ctx, id).ok_or("找不到游標")?;
    let range =
        egui::text::CCursorRange::two(egui::text::CCursor::new(1), egui::text::CCursor::new(2));
    state.cursor.set_char_range(Some(range));
    state.store(&ctx, id);
    start(&ctx, &mut app);
    frame(
        &ctx,
        &mut app,
        vec![Event::Ime(ImeEvent::Preedit(String::new()))],
    );
    assert_eq!(app.data.text(), "甲台乙");
    let restored = egui::TextEdit::load_state(&ctx, id).ok_or("找不到選取")?;
    assert_eq!(restored.cursor.char_range(), Some(range));
    start(&ctx, &mut app);
    frame(
        &ctx,
        &mut app,
        vec![Event::Ime(ImeEvent::Commit("臺北".into()))],
    );
    assert_eq!(app.data.text(), "甲臺北乙");
    Ok(())
}

/// <summary>確認與下一段預編輯可能同輪到達。確認鍵只交給輸入法，不能誤選取件站。</summary>
#[test]
fn station_commit_followed_by_new_preedit() -> Result<(), Box<dyn Error>> {
    let (ctx, mut app) = editor(Screen::Settings, true)?;
    start(&ctx, &mut app);
    frame(
        &ctx,
        &mut app,
        vec![
            Event::Ime(ImeEvent::Commit("北".into())),
            Event::Ime(ImeEvent::Preedit("bei".into())),
            Event::Key {
                key: Key::Enter,
                pressed: true,
                physical_key: Some(Key::Enter),
                repeat: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert_eq!(app.data.station_query(), "北");
    assert!(app.data.settings.form.is_composing());
    assert!(frame(&ctx, &mut app, vec![]));
    frame(&ctx, &mut app, vec![Event::Ime(ImeEvent::Disabled)]);
    assert!(!app.data.settings.form.is_composing());
    assert_eq!(app.data.station_query(), "北");
    Ok(())
}

/// <summary>候選文字顯示期間，外部正式值改變會使原本的組字失效，晚到確認不能改寫新值。</summary>
#[test]
fn changed_baseline_drops_late_commit() -> Result<(), Box<dyn Error>> {
    let (ctx, mut app) = editor(Screen::Records, false)?;
    start(&ctx, &mut app);
    app.data.edit("外部回填");
    app.buffer = app.data.text().to_owned();
    frame(
        &ctx,
        &mut app,
        vec![Event::Ime(ImeEvent::Commit("北".into()))],
    );
    assert_eq!(app.data.text(), "外部回填");
    assert_eq!(app.buffer, app.data.text());
    assert!(!app.data.settings.form.is_composing());
    Ok(())
}

/// <summary>透過真正的快速命令面板確認取消預編輯後不留下過濾條件。</summary>
#[test]
fn palette_preedit_is_not_a_query() -> Result<(), Box<dyn Error>> {
    let (ctx, mut app) = editor(Screen::Settings, false)?;
    app.data.palette_input(PaletteInput::Open);
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    assert!(frame(
        &ctx,
        &mut app,
        vec![
            Event::Ime(ImeEvent::Enabled),
            Event::Ime(ImeEvent::Preedit("bei".into()))
        ]
    ));
    frame(&ctx, &mut app, vec![Event::Ime(ImeEvent::Disabled)]);
    assert_eq!(app.data.palette().ok_or("意外關閉")?.spec().query, "");
    frame(
        &ctx,
        &mut app,
        vec![Event::Ime(ImeEvent::Commit("紫韻".into()))],
    );
    assert_eq!(app.data.palette().ok_or("面板關閉")?.spec().query, "紫韻");
    Ok(())
}

/// <summary>視窗失去焦點時立即撤銷預編輯，重新取得焦點後拒絕舊確認並能啟動新一段輸入。</summary>
#[test]
fn inactive_window_drops_preedit_and_recovers() -> Result<(), Box<dyn Error>> {
    let (ctx, mut app) = editor(Screen::Records, false)?;
    start(&ctx, &mut app);
    let _ = ctx.run(
        RawInput {
            focused: false,
            ..RawInput::default()
        },
        |ctx| app.draw(ctx),
    );
    assert_eq!(app.data.text(), "");
    assert!(!app.data.settings.form.is_composing());
    focus(&ctx, app.field);
    frame(
        &ctx,
        &mut app,
        vec![Event::Ime(ImeEvent::Commit("舊".into()))],
    );
    assert_eq!(app.data.text(), "");
    start(&ctx, &mut app);
    frame(
        &ctx,
        &mut app,
        vec![Event::Ime(ImeEvent::Commit("新".into()))],
    );
    assert_eq!(app.data.text(), "新");
    Ok(())
}

/// <summary>使用同一個應用更新函式重播兩個範例，先延後三輪提供框架焦點，完全不讀寫使用者資料。</summary>
#[test]
fn frame_replay_after_delayed_focus() -> Result<(), Box<dyn Error>> {
    for screen in [Screen::Records, Screen::Settings] {
        let dir = tempfile::Builder::new().prefix("bricks-egui-").tempdir()?;
        let path = dir.path();
        std::fs::write(path.join(".bricks-smoke"), "")?;
        let mut app = App::new(Workbench::at(screen, path.to_owned())?, true)?;
        let ctx = Context::default();
        let mut copied = false;
        let mut hint = false;
        for turn in 0..60 {
            let delayed = screen == Screen::Records && turn < 3;
            let output = ctx.run(
                RawInput {
                    focused: !delayed,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760., 720.),
                    )),
                    ..RawInput::default()
                },
                |ctx| app.draw(ctx),
            );
            if delayed {
                assert_eq!(app.frames, 0);
                assert!(app.data.detail().is_none());
            }
            if let Some(d) = app.data.detail() {
                copied |= d.info.code == "PK-2414" && d.result == Some(CopyResult::Confirmed);
                // 應用在複製的同一輪已退出提示並撤銷回執，直接讀取這一輪的最終繪製清單。
                hint |= matches!(app.rows.plan, bricks_components::TooltipPlan::Floating(_))
                    && output.shapes.iter().any(|entry| {
                        matches!(&entry.shape,
                    egui::Shape::Text(text) if text.galley.text()==d.copy_hint().text)
                    });
            }
            if app.frames >= 35 {
                break;
            }
        }
        assert_eq!(app.frames, 35);
        assert_eq!(
            app.data.theme().appearance.mode,
            bricks_tokens::ThemeMode::Dark
        );
        assert!(!app.data.accepts_input());
        if screen == Screen::Records {
            assert!(copied && hint);
            let files = std::fs::read_dir(path)?
                .map(|f| f.map(|f| f.path()))
                .collect::<Result<Vec<_>, _>>()?;
            let csv: Vec<_> = files
                .iter()
                .filter(|p| p.extension().is_some_and(|ext| ext == "csv"))
                .collect();
            assert_eq!(csv.len(), 1);
            let records = std::fs::read_to_string(csv[0])?;
            assert_eq!(records.lines().count(), 7);
            for id in ["2418", "2417", "2416", "2415", "2413", "2412"] {
                assert_eq!(records.matches(id).count(), 1);
            }
            assert!(!records.contains("2414"));
        } else {
            let saved = std::fs::read_to_string(path.join("settings.json"))?;
            assert!(saved.contains("compact") && saved.contains("sharp"));
        }
    }
    Ok(())
}

/// <summary>搜尋設定時不以候選字隱藏分區。即使工作區欄位已隱藏，也會解除組字鎖並保留草稿。</summary>
#[test]
fn settings_lookup_owns_its_ime() -> Result<(), Box<dyn Error>> {
    let (ctx, mut app) = editor(Screen::Settings, false)?;
    frame(&ctx, &mut app, vec![Event::Text("設計室".into())]);
    let name = app.data.text().to_owned();
    let saved = app.data.settings.baseline.clone();
    ctx.memory_mut(|m| m.request_focus(Id::new("settings-lookup")));
    frame(&ctx, &mut app, vec![]);
    start(&ctx, &mut app);
    assert!(app.lookup.query.is_empty());
    frame(
        &ctx,
        &mut app,
        vec![Event::Ime(ImeEvent::Commit("玻璃".into()))],
    );
    frame(&ctx, &mut app, vec![]);
    assert_eq!(app.lookup.query, "玻璃");
    start(&ctx, &mut app);
    frame(&ctx, &mut app, vec![Event::Ime(ImeEvent::Disabled)]);
    assert!(!app.data.settings.form.is_composing());
    assert_eq!(app.buffer, name);
    assert_eq!(app.data.text(), name);
    assert_eq!(app.data.settings.baseline, saved);
    Ok(())
}
