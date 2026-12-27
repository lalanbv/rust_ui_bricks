//! 直接重用桌面範例的搜尋框及事件轉換，以框架事件驗證模態。
#[path = "../../rust-ui-bricks/src/desktop/palette.rs"]
mod palette;
use bricks_egui::BricksUi;
use bricks_workbench::{Action, PaletteInput, Screen, Workbench};
use egui::{Context, Event, Id, ImeEvent, Key, Modifiers, RawInput, accesskit::Role};
use std::error::Error;

/// <summary>同一輪送出完整按下與放開，測試真實按鍵攔截次序。</summary>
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

/// <summary>確認平台和控制快捷鍵、跨幀組字、無障礙名稱、空查詢返回及查詢後的實際指令。</summary>
#[test]
fn key_search_navigation_and_composition() -> Result<(), Box<dyn Error>> {
    let ctx = Context::default();
    ctx.enable_accesskit();
    let mut search = palette::Search::default();
    let mut app = Workbench::at(Screen::Settings, std::path::PathBuf::new())?;
    let mut draw = |events: Vec<Event>| -> Result<_, Box<dyn Error>> {
        let mut event = None;
        let mut opened = false;
        let output = ctx.run(
            RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(340., 400.),
                )),
                ..Default::default()
            },
            |ctx| {
                if let Some(panel) = app.palette() {
                    let view = BricksUi::new(app.theme(), Id::new("test"), None);
                    let result = search.draw(ctx, &view, panel);
                    if event.is_none() {
                        event = result;
                    }
                } else if palette::Search::shortcut(ctx) {
                    search.origin = ctx.memory(|m| m.focused());
                    opened = true;
                    event = Some(PaletteInput::Open);
                }
            },
        );
        let tree = output
            .platform_output
            .accesskit_update
            .ok_or("沒有無障礙樹")?;
        let labelled = tree.nodes.iter().any(|(_, n)| {
            n.role() == Role::Dialog && n.is_modal() && n.label() == Some("快速命令")
        });
        let focus = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == tree.focus)
            .and_then(|(_, n)| n.label())
            .map(str::to_owned);
        let action = event.and_then(|input| app.palette_input(input));
        let path = app.palette().map(|p| p.path().items);
        let selected = app
            .palette()
            .and_then(|p| p.rows().find(|r| r.active))
            .map(|r| r.id);
        Ok((opened, labelled, focus, path, action, selected))
    };
    assert!(!draw(press(Key::K, Modifiers::NONE))?.0);
    assert!(draw(press(Key::K, Modifiers::CTRL))?.0);
    draw(vec![])?;
    let (_, labelled, focus, _, _, _) = draw(vec![])?;
    assert!(labelled);
    assert_eq!(focus.as_deref(), Some("搜尋命令"));
    assert_eq!(draw(press(Key::ArrowDown, Modifiers::NONE))?.5, Some(10002));
    assert_eq!(
        draw(press(Key::Enter, Modifiers::NONE))?.3,
        Some(["快速命令", "取件站"].as_slice())
    );
    assert_eq!(
        draw(press(Key::Backspace, Modifiers::NONE))?.3,
        Some(["快速命令"].as_slice())
    );
    draw(vec![
        Event::Ime(ImeEvent::Enabled),
        Event::Ime(ImeEvent::Preedit("zi".into())),
    ])?;
    assert!(draw(press(Key::Escape, Modifiers::NONE))?.3.is_some());
    draw(vec![Event::Ime(ImeEvent::Disabled)])?;
    assert!(draw(press(Key::Escape, Modifiers::NONE))?.3.is_none());
    assert!(draw(press(Key::K, Modifiers::COMMAND))?.0);
    draw(vec![])?;
    draw(vec![])?;
    assert_eq!(draw(vec![Event::Text("紫韻".into())])?.5, Some(23));
    assert_eq!(
        draw(press(Key::Enter, Modifiers::NONE))?.4,
        Some(Action::Brand(bricks_tokens::BrandPreset::Plum))
    );
    Ok(())
}
