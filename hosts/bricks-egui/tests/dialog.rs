use bricks_egui::BricksUi;
use bricks_resolve::{ThemePublisher, ThemeSpec};
use egui::{Context, Event, Id, ImeEvent, Key, Modifiers, RawInput, accesskit::Role};
use std::error::Error;

/// <summary>送入完整的按下及放開事件，避免重複按鍵在另一個世代誤啟動。</summary>
fn key(key: Key, shift: bool) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers: Modifiers {
                shift,
                ..Default::default()
            },
        })
        .to_vec()
}

/// <summary>以真實即時模式輸入和無障礙樹驗證取消預設、雙向鍵盤導覽、組字及重開。</summary>
#[test]
fn modal_focus_and_accessibility() -> Result<(), Box<dyn Error>> {
    let ctx = Context::default();
    ctx.enable_accesskit();
    let theme = ThemePublisher::new(&ThemeSpec::default())?;
    let draw = |generation: u64, events: Vec<Event>| -> Result<_, Box<dyn Error>> {
        let mut answer = None;
        let modifiers = events
            .iter()
            .find_map(|e| {
                if let Event::Key { modifiers, .. } = e {
                    Some(*modifiers)
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let output = ctx.run(
            RawInput {
                modifiers,
                events,
                ..Default::default()
            },
            |ctx| {
                let view = BricksUi::new(theme.current(), Id::new("workbench"), None);
                let value =
                    view.confirm(ctx, Id::new(generation), "放棄變更？", "尚有草稿", "確認");
                answer = answer.or(value);
            },
        );
        let tree = output
            .platform_output
            .accesskit_update
            .ok_or("未產生無障礙樹")?;
        let focused = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == tree.focus)
            .and_then(|(_, node)| node.label())
            .map(str::to_owned);
        let labelled = tree.nodes.iter().any(|(_, node)| {
            node.role() == Role::Dialog
                && node.label() == Some("放棄變更？")
                && node.description() == Some("尚有草稿")
                && node.is_modal()
        });
        Ok((answer, focused, labelled))
    };
    draw(1, vec![])?;
    let (_, focused, labelled) = draw(1, vec![])?;
    assert_eq!(focused.as_deref(), Some("取消"));
    assert!(labelled);
    for (shift, expected) in [(true, "確認"), (false, "取消"), (false, "確認")] {
        draw(1, key(Key::Tab, shift))?;
        assert_eq!(draw(1, vec![])?.1.as_deref(), Some(expected));
    }
    // 框架以跨幀按鍵狀態推算重複。第一輪只按下，等第二輪出現後再重複按下並放開。
    let held = key(Key::Enter, false);
    assert_eq!(draw(1, vec![held[0].clone()])?.0, Some(true));
    draw(2, vec![])?;
    assert_eq!(draw(2, vec![])?.1.as_deref(), Some("取消"));
    assert_eq!(draw(2, held)?.0, None);
    let mut editing = vec![Event::Ime(ImeEvent::Preedit("ni".into()))];
    editing.extend(key(Key::Escape, false));
    assert_eq!(draw(2, editing)?.0, None);
    assert_eq!(draw(2, key(Key::Escape, false))?.0, None);
    draw(2, vec![Event::Ime(ImeEvent::Disabled)])?;
    assert_eq!(draw(2, key(Key::Escape, false))?.0, Some(false));
    Ok(())
}
