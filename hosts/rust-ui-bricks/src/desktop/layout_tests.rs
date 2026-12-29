//! 在正式應用回合取得文字繪製矩形與輔助節點，檢查窄窗、縮放和長中文內容。
use super::*;
use egui::{RawInput, Rect, accesskit::Role};
use std::error::Error;

/// <summary>建立指定寬高與縮放的實際應用回合。框架從事件更新滑鼠位置及捲動量。</summary>
fn draw_frame(
    ctx: &Context,
    app: &mut App,
    width: f32,
    height: f32,
    scale: f32,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width, height),
        )),
        events,
        ..Default::default()
    };
    input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(scale);
    ctx.run(input, |ctx| app.draw(ctx))
}

/// <summary>依實際縮放建立相同的邏輯可用寬度，將第一輪字型和捲動區的尺寸估算排除。</summary>
fn rendered(ctx: &Context, app: &mut App, width: f32, height: f32, scale: f32) -> egui::FullOutput {
    let mut draw = || draw_frame(ctx, app, width, height, scale, vec![]);
    let _ = draw();
    let _ = draw();
    draw()
}

/// <summary>逐頁檢查窄窗與常用寬度。加長垂直範圍以觀察所有內容，不把允許的垂直捲動誤認為溢出。</summary>
#[test]
fn horizontal_fit_for_both_apps() -> Result<(), Box<dyn Error>> {
    let mut failures = vec![];
    for (screen, case) in [
        (Screen::Settings, 0),
        (Screen::Records, 0),
        (Screen::Records, 1),
        (Screen::Settings, 1),
        (Screen::Records, 2),
    ] {
        let ctx = Context::default();
        if screen == Screen::Settings {
            crate::skin::fonts(&ctx);
        } else {
            fonts(&ctx);
        }
        ctx.enable_accesskit();
        let mut app = App::new(Workbench::at(screen, std::path::PathBuf::new())?, false)?;
        match (screen, case) {
            (Screen::Records, 1) => {
                app.data.dispatch(Action::Layout(RecordViewMode::CardGrid));
                app.data.dispatch(Action::Panel(true));
                app.data.dispatch(Action::SelectPage);
                app.data.dispatch(Action::Mode);
                assert!(app.data.filter_panel().expanded);
                assert_eq!(app.data.records.view_mode, RecordViewMode::CardGrid);
            }
            (Screen::Settings, 1) => {
                app.data.dispatch(Action::Mode);
                app.data
                    .dispatch(Action::Surface(bricks_tokens::SurfaceStyle::Glass));
                app.data
                    .dispatch(Action::Density(bricks_tokens::Density::Comfortable));
                app.data.edit("杭州設計與印刷工作室");
                app.buffer = app.data.text().to_owned();
            }
            (Screen::Records, 2) => {
                app.data.dispatch(Action::SelectPage);
                app.data.edit("找不到此筆");
                app.buffer = app.data.text().to_owned();
                assert!(app.data.records.summary().empty.is_some());
            }
            _ => {}
        }
        for width in [340., 375., 460., 520., 640., 760., 980.] {
            for scale in [1., 1.25, 2.] {
                let out = rendered(&ctx, &mut app, width, 5000., scale);
                assert!((ctx.pixels_per_point() - scale).abs() < 0.01);
                let tree = out.platform_output.accesskit_update.ok_or("缺少節點")?;
                let mut seen: Vec<(egui::Rect, String)> = Vec::new();
                for (_, node) in tree.nodes {
                    if !matches!(
                        node.role(),
                        Role::Button
                            | Role::CheckBox
                            | Role::RadioButton
                            | Role::Switch
                            | Role::Slider
                            | Role::SpinButton
                            | Role::EditableComboBox
                            | Role::TextInput
                    ) {
                        continue;
                    }
                    let r = node.bounds().ok_or("無按鍵外框")?;
                    let rect = egui::Rect::from_min_max(
                        egui::pos2(r.x0 as f32, r.y0 as f32),
                        egui::pos2(r.x1 as f32, r.y1 as f32),
                    );
                    for (other, label) in &seen {
                        let overlap = rect.intersect(*other);
                        if overlap.width() > 1. && overlap.height() > 1. {
                            failures.push(format!(
                                "{screen:?} {case} {width} {scale} 重疊 {label} {:?} {overlap:?}",
                                node.label()
                            ));
                        }
                    }
                    seen.push((rect, node.label().unwrap_or_default().into()));
                    if !rect.is_positive()
                        || r.y0 < -1.
                        || r.y1 > 5001.
                        || r.x0 < -1.
                        || r.x1 > f64::from(width) + 1.
                    {
                        failures.push(format!(
                            "{screen:?} {case} {width} {scale} {:?} {:?} {r:?}",
                            node.role(),
                            node.label()
                        ));
                    }
                }
                assert!(seen.len() >= 10);
                if screen == Screen::Settings {
                    // 逐一核對實際繪製的命名按鈕，防止重排時整組遺漏或重複掛載。
                    let page = app.data.settings_page();
                    for group in [&page.stations, &page.brands, &page.materials] {
                        for control in &group.controls {
                            let name = if matches!(control.action, Action::Station(_)) {
                                control.label.clone()
                            } else {
                                format!("{} · {}", group.title, control.label)
                            };
                            assert_eq!(
                                seen.iter().filter(|(_, label)| label == &name).count(),
                                1,
                                "{width} 點、{scale} 倍縮放下的 {name}，實際按鈕 {seen:?}"
                            );
                        }
                    }
                }
                if screen == Screen::Records && case != 2 {
                    assert_eq!(
                        seen.iter()
                            .filter(|(_, label)| label.starts_with("查閱 PK-"))
                            .count(),
                        6
                    );
                }
                for entry in out.shapes {
                    if let egui::Shape::Text(text) = &entry.shape {
                        // 置中與靠右時錨點不在文字左上角，保留排版器算出的局部偏移。
                        let r = text.galley.rect.translate(text.pos.to_vec2());
                        let clip = entry.clip_rect;
                        if r.left() < clip.left() - 1. || r.right() > clip.right() + 1. {
                            failures.push(format!(
                                "{screen:?} {case} {width} {scale} {:?} {r:?} clip {clip:?}",
                                text.galley.text()
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "共 {} 個溢出\n{}",
        failures.len(),
        failures.into_iter().take(25).collect::<Vec<_>>().join("\n")
    );
    Ok(())
}

/// <summary>只使用實際按鈕的輔助節點取得點擊座標，不假設縮放後仍有固定座標。</summary>
fn find_button(out: &egui::FullOutput, label: &str) -> Option<Rect> {
    let (_, node) = out
        .platform_output
        .accesskit_update
        .as_ref()?
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::Button && n.label() == Some(label))?;
    let r = node.bounds()?;
    Some(Rect::from_min_max(
        egui::pos2(r.x0 as f32, r.y0 as f32),
        egui::pos2(r.x1 as f32, r.y1 as f32),
    ))
}

/// <summary>從實際版面送入一次完整點擊，按下和抬起在不同回合。</summary>
fn click(ctx: &Context, app: &mut App, pos: egui::Pos2, scale: f32) {
    for pressed in [true, false] {
        draw_frame(
            ctx,
            app,
            340.,
            400.,
            scale,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}

/// <summary>以原生最小尺寸繪製，滾輪到底再從節點找按鈕。打開匯出後取消，拒絕任何檔案副作用。</summary>
#[test]
fn scroll_narrow_window_and_cancel_export() -> Result<(), Box<dyn Error>> {
    for mode in [
        RecordViewMode::List,
        RecordViewMode::CardGrid,
        RecordViewMode::Table,
    ] {
        let ctx = Context::default();
        ctx.enable_accesskit();
        fonts(&ctx);
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Workbench::at(Screen::Records, dir.path().into())?, false)?;
        app.data.dispatch(Action::Layout(mode));
        app.data.dispatch(Action::SelectPage);
        assert_eq!(app.data.records.view_mode, mode);
        for scale in [1., 1.25, 2.] {
            let _ = rendered(&ctx, &mut app, 340., 400., scale);
            for _ in 0..10 {
                draw_frame(
                    &ctx,
                    &mut app,
                    340.,
                    400.,
                    scale,
                    vec![
                        egui::Event::PointerMoved(egui::pos2(20., 240.)),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0., -1200.),
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
            let out = rendered(&ctx, &mut app, 340., 400., scale);
            let btn = find_button(&out, "匯出 CSV").ok_or("匯出不可見")?;
            let viewport = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(340., 400.)).shrink(5.);
            assert!(viewport.contains_rect(btn), "{mode:?} {scale} 匯出 {btn:?}");
            click(&ctx, &mut app, btn.center(), scale);
            assert!(app.data.prompt.is_some(), "{mode:?} {scale} 提問未開啟");
            let confirm = rendered(&ctx, &mut app, 340., 400., scale);
            let cancel = find_button(&confirm, "取消").ok_or("沒有取消")?;
            assert!(viewport.contains_rect(cancel));
            click(&ctx, &mut app, cancel.center(), scale);
            let _ = rendered(&ctx, &mut app, 340., 400., scale);
            assert!(app.data.prompt.is_none());
            assert_eq!(app.data.records.store.selected_count(), 5);
            assert_eq!(std::fs::read_dir(dir.path())?.count(), 0);
        }
    }
    Ok(())
}

/// <summary>預設視窗的首屏至少能操作前三筆，避免整頁只看得見工具列。</summary>
#[test]
fn records_are_visible_before_scrolling() -> Result<(), Box<dyn Error>> {
    let ctx = Context::default();
    ctx.enable_accesskit();
    fonts(&ctx);
    let mut data = Workbench::at(Screen::Records, std::path::PathBuf::new())?;
    data.sync_record_style(None)?;
    let mut app = App::new(data, false)?;
    for mode in [RecordViewMode::List, RecordViewMode::CardGrid] {
        app.data.dispatch(Action::Layout(mode));
        for scale in [1., 1.25, 2.] {
            let out = rendered(&ctx, &mut app, 760., 720., scale);
            for key in [2418, 2417, 2416, 2415, 2414, 2413] {
                let r =
                    find_button(&out, &format!("查閱 PK-{key} 明細")).ok_or("未取得明細按鈕")?;
                assert!(
                    r.min.y >= 0. && r.max.y <= 700.,
                    "{mode:?} {scale} {key} {r:?}"
                );
            }
        }
    }
    Ok(())
}

/// <summary>收集兩個應用的實際文字，含第二頁與最後一頁。確認本機預設字型組合涵蓋每個可見符號。</summary>
#[cfg(target_os = "macos")]
#[test]
fn mac_application_glyph_coverage() -> Result<(), Box<dyn Error>> {
    let ctx = Context::default();
    fonts(&ctx);
    let mut chars = std::collections::BTreeSet::new();
    for screen in [Screen::Settings, Screen::Records] {
        let mut app = App::new(Workbench::at(screen, std::path::PathBuf::new())?, false)?;
        for action in [
            None,
            Some(Action::Next),
            Some(Action::Next),
            Some(Action::Panel(true)),
        ] {
            if let Some(a) = action {
                if !app.data.enabled(a) {
                    continue;
                }
                app.data.dispatch(a);
            }
            let out = rendered(&ctx, &mut app, 760., 5000., 2.);
            for entry in out.shapes {
                if let egui::Shape::Text(text) = entry.shape {
                    chars.extend(text.galley.text().chars().filter(|c| !c.is_whitespace()));
                }
            }
        }
    }
    assert!(chars.contains(&'・') && chars.contains(&'磚') && chars.contains(&'覽'));
    let total = chars.len();
    let missing: String = ctx.fonts_mut(|fonts| {
        chars
            .into_iter()
            .filter(|c| !fonts.has_glyph(&egui::FontId::proportional(14.), *c))
            .collect()
    });
    assert!(
        missing.is_empty(),
        "共 {total} 個不同字元，缺少 {missing:?}"
    );
    println!("設定與紀錄共 {total} 個非空白字元均有字形");
    Ok(())
}

/// <summary>最小視窗開啟命令面板，兩個翻頁鍵及關閉鍵必須在內。翻頁後也可回到前一頁。</summary>
#[test]
fn narrow_palette_keeps_footer_accessible() -> Result<(), Box<dyn Error>> {
    for screen in [Screen::Settings, Screen::Records] {
        let ctx = Context::default();
        fonts(&ctx);
        ctx.enable_accesskit();
        let mut app = App::new(Workbench::at(screen, std::path::PathBuf::new())?, false)?;
        app.data.palette_input(PaletteInput::Open);
        for scale in [1., 1.25, 2.] {
            for (label, advance) in [("下一頁", true), ("上一頁", false)] {
                let out = rendered(&ctx, &mut app, 340., 400., scale);
                let viewport =
                    Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(340., 400.)).shrink(4.);
                let button = find_button(&out, label).ok_or("命令缺翻頁鍵")?;
                let close = find_button(&out, "關閉  Esc").ok_or("命令缺關閉鍵")?;
                assert!(
                    viewport.contains_rect(button) && viewport.contains_rect(close),
                    "{screen:?} {scale} {button:?} {close:?}"
                );
                click(&ctx, &mut app, button.center(), scale);
                let panel = app.data.palette().ok_or("面板被關閉")?;
                assert_eq!(
                    panel.range().start > 0,
                    advance,
                    "{screen:?} {scale} {label}"
                );
            }
        }
    }
    Ok(())
}

/// <summary>取件站搜尋縮減時，按鍵仍指向同一欄位。工具列必須固定，窄窗捲到底也能保存。</summary>
#[test]
fn settings_search_and_sticky_actions() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    crate::skin::fonts(&ctx);
    ctx.enable_accesskit();
    let mut app = App::new(Workbench::at(Screen::Settings, dir.path().into())?, false)?;
    let first = rendered(&ctx, &mut app, 340., 400., 2.);
    let initial = find_button(&first, "儲存設定").ok_or("缺少儲存設定")?;
    let field = Id::new("workbench").with(("field", app.station_field));
    ctx.memory_mut(|m| m.request_focus(field));
    draw_frame(
        &ctx,
        &mut app,
        340.,
        400.,
        2.,
        vec![egui::Event::Text("港區".into())],
    );
    assert_eq!(app.data.station_query(), "港區");
    assert!(!app.data.enabled(Action::Save));
    let keys = |key| {
        [true, false]
            .map(|pressed| egui::Event::Key {
                key,
                pressed,
                physical_key: None,
                repeat: false,
                modifiers: Modifiers::NONE,
            })
            .to_vec()
    };
    draw_frame(&ctx, &mut app, 340., 400., 2., keys(Key::ArrowDown));
    draw_frame(&ctx, &mut app, 340., 400., 2., keys(Key::Enter));
    assert_eq!(app.data.station_query(), "");
    assert!(app.data.enabled(Action::Save));
    rendered(&ctx, &mut app, 340., 400., 2.);
    draw_frame(
        &ctx,
        &mut app,
        340.,
        400.,
        2.,
        vec![
            egui::Event::PointerMoved(egui::pos2(170., 320.)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0., -5000.),
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let last = rendered(&ctx, &mut app, 340., 400., 2.);
    let save = find_button(&last, "儲存設定").ok_or("捲動後無儲存設定")?;
    assert_eq!(initial, save);
    assert!(last.shapes.iter().any(|entry|matches!(&entry.shape,egui::Shape::Text(text) if text.galley.text()=="預覽" && entry.clip_rect.contains(text.pos))));
    click(&ctx, &mut app, save.center(), 2.);
    let stored = Workbench::at(Screen::Settings, dir.path().into())?;
    assert_eq!(
        stored.settings.baseline.station_id,
        app.data.settings.draft.station_id
    );
    assert!(!app.data.settings.is_dirty());
    Ok(())
}

/// <summary>CMB-24。以實際組合框節點送入點擊、組字、兩次向下和確認，再由套用按鈕觸發條件查詢。</summary>
#[test]
fn station_editor_in_the_records_panel() -> Result<(), Box<dyn Error>> {
    use egui::{Event, ImeEvent};
    for (width, scale) in [(360., 1.25), (840., 2.)] {
        let ctx = Context::default();
        ctx.enable_accesskit();
        fonts(&ctx);
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Workbench::at(Screen::Records, dir.path().into())?, false)?;
        app.data.dispatch(Action::Panel(true));
        app.data.edit("241");
        app.buffer = "241".into();
        let before = app.data.records.current_page_keys();
        let frame = |app: &mut App, events| draw_frame(&ctx, app, width, 1200., scale, events);
        let press = |app: &mut App, pos| {
            for pressed in [true, false] {
                frame(
                    app,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        };
        let key = |app: &mut App, key| {
            for pressed in [true, false] {
                frame(
                    app,
                    vec![Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        };
        let output = rendered(&ctx, &mut app, width, 1200., scale);
        let rect = output
            .platform_output
            .accesskit_update
            .as_ref()
            .ok_or("缺少節點")?
            .nodes
            .iter()
            .find(|(_, n)| n.role() == Role::EditableComboBox && n.label() == Some("站點快選"))
            .and_then(|(_, n)| n.bounds())
            .ok_or("缺少站點欄位")?;
        // 驗證兩個實際編輯區的文字起點、可用寬度和高度，避免預設外觀再度擠成窄條。
        let main = output
            .platform_output
            .accesskit_update
            .as_ref()
            .ok_or("缺少搜尋節點")?
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("輸入關鍵字搜尋印件"))
            .and_then(|(_, n)| n.bounds())
            .ok_or("缺少主搜尋欄位")?;
        assert!(
            (rect.x0 - main.x0).abs() <= 1.
                && (rect.x1 - main.x1).abs() <= 1.
                && (rect.height() - main.height()).abs() <= 1.,
            "站點 {rect:?}，主搜尋 {main:?}"
        );
        press(
            &mut app,
            egui::pos2(
                (rect.x0 + rect.x1) as f32 / 2.,
                (rect.y0 + rect.y1) as f32 / 2.,
            ),
        );
        frame(
            &mut app,
            vec![
                Event::Ime(ImeEvent::Enabled),
                Event::Ime(ImeEvent::Preedit("bei".into())),
            ],
        );
        assert!(app.data.settings.form.is_composing());
        assert_eq!(app.data.record_station().field().query(), "");
        assert_eq!(app.data.records.current_page_keys(), before);
        frame(
            &mut app,
            vec![
                Event::Ime(ImeEvent::Commit("北".into())),
                Event::Ime(ImeEvent::Disabled),
            ],
        );
        assert!(!app.data.settings.form.is_composing());
        assert_eq!(app.data.record_station().field().query(), "北");
        key(&mut app, Key::ArrowDown);
        assert_eq!(app.data.record_station().field().active_key(), Some(7));
        key(&mut app, Key::ArrowDown);
        assert_eq!(app.data.record_station().field().active_key(), Some(8));
        let drawn = rendered(&ctx, &mut app, width, 1200., scale);
        let selected: Vec<_> = drawn
            .platform_output
            .accesskit_update
            .as_ref()
            .ok_or("缺少候選")?
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == Role::ListBoxOption && n.is_selected() == Some(true))
            .map(|(_, n)| n.label())
            .collect();
        assert_eq!(selected, [Some("北站  港區")]);
        key(&mut app, Key::Enter);
        assert_eq!(app.data.record_station().value().map(|id| id.key), Some(8));
        assert_eq!(app.data.records.current_page_keys(), before);
        let drawn = rendered(&ctx, &mut app, width, 1200., scale);
        press(
            &mut app,
            find_button(&drawn, "套用站點")
                .ok_or("缺少套用按鈕")?
                .center(),
        );
        assert_eq!(
            app.data.records.current_page_keys(),
            [2418, 2415, 2411, 0, 0, 0]
        );
        assert_eq!(app.data.text(), "241");
        assert_eq!(dir.path().read_dir()?.count(), 0);
    }
    Ok(())
}

/// <summary>FORM-18。以實際設定頁驗證必填、警告、錯誤摘要及清除。儲存衝突只影響全域通知，不把名稱標成錯誤。</summary>
#[test]
fn name_feedback_follows_the_live_field() -> Result<(), Box<dyn Error>> {
    use bricks_behavior::FieldValidationState as State;
    use bricks_components::apps::FIELD_WORKSPACE_NAME as NAME;
    use egui::accesskit::{Invalid, Live};
    let mut ids = bricks_tokens::IdAllocator::new();
    for (width, scale) in [(360., 2.), (840., 1.25)] {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut app = App::new(
            Workbench::at(Screen::Settings, std::path::PathBuf::new())?,
            false,
        )?;
        for step in 0..5 {
            let model = &mut app.data;
            match step {
                0 => {
                    model.error = true;
                    model.notice = "其他視窗已更新設定，請重新開啟再套用變更".into();
                }
                1 => {
                    model.notice.clear();
                    model.error = false;
                    let t = model
                        .settings
                        .form
                        .begin_field_validation(NAME, ids.next_id()?)?;
                    assert!(
                        model
                            .settings
                            .form
                            .apply_validation(t, State::Warning { code: "name.check" })
                    );
                }
                2 => {
                    model.settings.form.set_external_error(NAME, "name.taken")?;
                    model.error = true;
                }
                3 => {
                    model.settings.form.clear_feedback(NAME)?;
                    model.error = false;
                }
                _ => {
                    model.settings.form.revise_field_rules(NAME, false, None)?;
                }
            }
            let out = rendered(&ctx, &mut app, width, 1690., scale);
            let tree = out.platform_output.accesskit_update.ok_or("未產生輔助樹")?;
            let name = tree
                .nodes
                .iter()
                .find(|(_, n)| n.role() == Role::TextInput && n.label() == Some("工作區名稱"))
                .ok_or("未找到工作區名稱")?;
            let n = &name.1;
            assert_eq!(n.is_required(), step != 4);
            assert_eq!(n.invalid() == Some(Invalid::True), step == 2);
            assert_eq!(n.described_by().len(), usize::from(matches!(step, 1 | 2)));
            for id in n.described_by() {
                let msg = &tree
                    .nodes
                    .iter()
                    .find(|(i, _)| i == id)
                    .ok_or("訊息關聯懸空")?
                    .1;
                if step == 2 {
                    assert_eq!(msg.role(), Role::Alert);
                    assert_eq!(msg.live(), Some(Live::Assertive));
                    assert!(
                        msg.label()
                            .is_some_and(|s| s.contains("錯誤") && s.contains("名稱未獲接受"))
                    );
                } else {
                    assert!(
                        msg.value()
                            .or(msg.label())
                            .is_some_and(|s| s.contains("警告"))
                    );
                }
            }
            if step > 2 {
                assert!(!tree.nodes.iter().any(|(_, n)| n.role() == Role::Alert));
            }
        }
    }
    Ok(())
}

/// <summary>FORM-25。原生編輯器注入組字、鍵盤儲存和中阿混排，從新視窗重讀。輔助樹可觀察，系統輸入法和讀屏播報另驗。</summary>
#[test]
fn composed_name_survives_shortcut_and_reopen() -> Result<(), Box<dyn Error>> {
    use egui::{Event, ImeEvent};
    let command = || {
        [true, false].map(|pressed| Event::Key {
            key: Key::S,
            physical_key: Some(Key::S),
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        })
    };
    for (width, scale) in [(360., 2.), (840., 1.25)] {
        let tmp = tempfile::tempdir()?;
        let ctx = Context::default();
        ctx.enable_accesskit();
        let open = || Workbench::at(Screen::Settings, tmp.path().into());
        let mut app = App::new(open()?, false)?;
        let _ = rendered(&ctx, &mut app, width, 1080., scale);
        let field_id = Id::new("workbench").with(("field", app.field));
        ctx.memory_mut(|m| m.request_focus(field_id));
        let _ = draw_frame(&ctx, &mut app, width, 1080., scale, vec![]);
        let mut editor = egui::TextEdit::load_state(&ctx, field_id).ok_or("找不到名稱編輯器")?;
        editor
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(app.buffer.chars().count()),
            )));
        editor.store(&ctx, field_id);
        let initial = app.data.text().to_owned();
        let mut preedit = vec![
            Event::Ime(ImeEvent::Enabled),
            Event::Ime(ImeEvent::Preedit("bei".into())),
        ];
        preedit.extend(command());
        let _ = draw_frame(&ctx, &mut app, width, 1080., scale, preedit);
        assert!(app.data.settings.form.is_composing());
        assert_eq!(app.data.text(), initial);
        let name = "北站 · المحطة";
        let mut confirmed = vec![Event::Ime(ImeEvent::Commit(name.into()))];
        confirmed.extend(command());
        let _ = draw_frame(&ctx, &mut app, width, 1080., scale, confirmed);
        assert_eq!(app.data.text(), name);
        assert!(!app.data.has_saved_settings(), "同輪確認不能穿透成儲存");
        let _ = draw_frame(
            &ctx,
            &mut app,
            width,
            1080.,
            scale,
            vec![Event::Ime(ImeEvent::Disabled)],
        );
        let _ = draw_frame(&ctx, &mut app, width, 1080., scale, command().to_vec());
        assert!(app.data.has_saved_settings(), "鍵盤儲存未交付");
        let out = rendered(&ctx, &mut app, width, 1080., scale);
        let tree = out.platform_output.accesskit_update.ok_or("沒有名稱節點")?;
        let (id, node) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.role() == Role::TextInput && n.label() == Some("工作區名稱"))
            .ok_or("名稱未標示")?;
        assert_eq!(tree.focus, *id);
        assert!(node.is_required());
        assert_eq!(node.invalid(), None);
        assert_eq!(open()?.text(), name);
    }
    Ok(())
}
