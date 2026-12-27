//! 以框架的事件、無障礙投影和輸出命令驗證真實列控制項，不把文字交給作業系統。
#[path = "../../rust-ui-bricks/src/desktop/detail.rs"]
mod detail;
use bricks_egui::{BricksUi, color};
use bricks_tokens::MountId;
use bricks_workbench::{CopyResult, RecordWalk, RowEvent, Screen, Workbench};
use egui::{Context, Event, Frame, Id, Key, Modifiers, RawInput, accesskit::Role};
use rust_ui_bricks::{ListRow, skin::Palette as RowPalette};
use std::error::Error;

/// <summary>同一幀內的按下和放開，應只有一次選取或開啟。</summary>
fn press(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        })
        .to_vec()
}

/// <summary>窄視窗查閱取消列並以鍵盤操作。檢查複製輸出與回到原列後的冪等全選。</summary>
#[test]
fn navigate_detail_and_clipboard_output() -> Result<(), Box<dyn Error>> {
    let ctx = Context::default();
    ctx.enable_accesskit();
    let mut app = Workbench::at(Screen::Records, std::path::PathBuf::new())?;
    let mut rows = detail::Rows {
        restore: MountId::from_raw(3415),
        ..Default::default()
    };
    assert!(rows.walk.step(&app, None, "test").is_none());
    let mut draw = |events: Vec<Event>| -> Result<_, Box<dyn Error>> {
        let mut event = None;
        let out = ctx.run(
            RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(340., 400.),
                )),
                ..Default::default()
            },
            |ctx| {
                rows.focused = None;
                let view = BricksUi::new(app.theme(), Id::new("record"), None);
                if let Some(d) = app.detail() {
                    if let Some(e) = detail::modal(&mut rows, ctx, &view, d) {
                        event.get_or_insert(e);
                    }
                } else {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        for c in app.groups().into_iter().flat_map(|g| g.controls) {
                            if let Some(r) = c.row(&app)
                                && let Some(spec) = c.choice(&app)
                            {
                                rows.entry(
                                    ui,
                                    &view,
                                    ListRow::new(spec.label, spec.checked())
                                        .selectable(!spec.disabled),
                                    r,
                                    RowPalette::new(0),
                                    &mut event,
                                );
                            }
                        }
                    });
                }
                if let Some(e) = event.take() {
                    let target = app.row_event(e, |code| {
                        ctx.copy_text(code.to_owned());
                        CopyResult::Submitted
                    });
                    if app.detail().is_none() {
                        rows.restore = target;
                    }
                }
            },
        );
        let tree = out.platform_output.accesskit_update.ok_or("缺少無障礙樹")?;
        let dialog = tree.nodes.iter().any(|(_, n)| {
            n.role() == Role::Dialog && n.is_modal() && n.label() == Some("印件明細")
        });
        let copied = out
            .platform_output
            .commands
            .iter()
            .filter(|e| matches!(e,egui::OutputCommand::CopyText(code)if code=="PK-2414"))
            .count();
        Ok((
            rows.focused,
            app.detail(),
            app.records.store.selected_count(),
            dialog,
            copied,
            rows.plan,
            tree.nodes.iter().any(|(_, n)| {
                n.role() == Role::Button && n.description() == Some("只複製編號，可貼回搜尋欄。")
            }),
            rows.hint.confirmed(),
        ))
    };
    draw(vec![])?;
    assert_eq!(draw(vec![])?.0, MountId::from_raw(3415));
    draw(press(Key::ArrowDown, Modifiers::SHIFT))?;
    assert_eq!(draw(vec![])?.0, MountId::from_raw(3414));
    assert_eq!(draw(press(Key::Space, Modifiers::NONE))?.2, 0);
    draw(vec![])?;
    assert_eq!(
        draw(press(Key::Enter, Modifiers::NONE))?
            .1
            .ok_or("未開啟")?
            .info
            .row
            .id,
        2414
    );
    assert!(draw(vec![])?.3);
    draw(press(Key::Tab, Modifiers::NONE))?;
    let copy = draw(press(Key::Enter, Modifiers::NONE))?;
    assert_eq!(copy.4, 1);
    assert!(copy.6);
    assert_eq!(
        copy.5,
        bricks_components::TooltipPlan::Floating(copy.7.ok_or("繪製清單缺少提示")?)
    );
    assert!(matches!(
        copy.5,
        bricks_components::TooltipPlan::Floating(_)
    ));
    assert_eq!(
        copy.1.ok_or("意外關閉")?.result,
        Some(CopyResult::Submitted)
    );
    let after = draw(press(Key::Escape, Modifiers::NONE))?;
    assert!(after.1.is_some_and(|d| d.copy_focus));
    assert_eq!(after.5, bricks_components::TooltipPlan::Hidden);
    assert_eq!(draw(vec![])?.5, bricks_components::TooltipPlan::Hidden);
    draw(press(Key::Escape, Modifiers::NONE))?;
    assert_eq!(draw(vec![])?.0, MountId::from_raw(3414));
    assert_eq!(draw(press(Key::A, Modifiers::CTRL))?.2, 5);
    assert_eq!(draw(press(Key::A, Modifiers::COMMAND))?.2, 5);
    Ok(())
}

/// <summary>作業系統尚未聚焦時，框架仍能排版。首輪不可消耗欄位復焦或在背景接收導覽。</summary>
#[test]
fn delayed_window_focus_keeps_row_restore() -> Result<(), Box<dyn Error>> {
    let ctx = Context::default();
    let app = Workbench::at(Screen::Records, std::path::PathBuf::new())?;
    let target = MountId::from_raw(3414);
    let mut rows = detail::Rows {
        restore: target,
        ..Default::default()
    };
    for focused in [false, false, true] {
        let _ = ctx.run(
            RawInput {
                focused,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(760., 720.),
                )),
                ..Default::default()
            },
            |ctx| {
                rows.focused = None;
                let view = BricksUi::new(app.theme(), Id::new("delayed-focus"), None);
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut event = None;
                    for c in app.groups().into_iter().flat_map(|g| g.controls) {
                        if let Some(row) = c.row(&app)
                            && let Some(spec) = c.choice(&app)
                        {
                            rows.entry(
                                ui,
                                &view,
                                ListRow::new(spec.label, spec.checked()).selectable(!spec.disabled),
                                row,
                                RowPalette::new(0),
                                &mut event,
                            );
                        }
                    }
                    assert!(event.is_none());
                });
            },
        );
        if focused {
            assert_eq!(rows.focused, target);
            assert!(rows.restore.is_none());
        } else {
            assert_eq!(rows.focused, None);
            assert_eq!(rows.restore, target);
        }
    }
    Ok(())
}
