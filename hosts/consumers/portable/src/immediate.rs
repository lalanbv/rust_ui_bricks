//! 使用真正的 egui 輸入回合和無障礙樹，不必初始化作業系統視窗。
use super::{Panel, Styles, bricks::tokens::ThemeMode};
use bricks_egui::{badge, button, egui, switch};
use egui::{Context, Event, Key, Modifiers, PointerButton, RawInput, accesskit::Role};

/// <summary>同一掛載在換色後保留焦點。按下再釋放只發出一張變更票。</summary>
pub(super) fn check(
    styles: Styles<'_>,
    panel: Panel<'_>,
) -> Result<(), Box<dyn std::error::Error>> {
    let ctx = Context::default();
    ctx.enable_accesskit();
    let draw = |styles, panel: Panel<'_>, events| {
        let mut result = None;
        let output = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let old = ui.visuals().clone();
                    let save = button(ui, styles, panel.save);
                    let (notify, change) = switch(ui, styles, panel.notify);
                    badge(ui, styles, panel.status);
                    assert_eq!(ui.visuals(), &old);
                    result = Some((save, notify, change));
                });
            },
        );
        assert!(!output.shapes.is_empty());
        let tree = output
            .platform_output
            .accesskit_update
            .ok_or("沒有無障礙節點")?;
        for role in [Role::Button, Role::Switch, Role::Label] {
            assert!(tree.nodes.iter().any(|(_, node)| node.role() == role));
        }
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.value() == Some("Saved 0"))
        );
        result.ok_or("未繪製控制項")
    };
    let (save, notify, change) = draw(styles, panel, vec![])?;
    assert!(change.is_none());
    save.request_focus();
    let mut dark = styles;
    dark.appearance.mode = ThemeMode::Dark;
    let (again, _, _) = draw(dark, panel, vec![])?;
    assert_eq!(again.id, save.id);
    assert!(again.has_focus());
    // 使用鍵盤啟動也必須只交付一次，並且不依賴滑鼠懸停。
    let key = |pressed| Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    assert!(draw(dark, panel, vec![key(true)])?.0.clicked());
    assert!(!draw(dark, panel, vec![key(false)])?.0.clicked());
    notify.request_focus();
    let mut current = panel.notify;
    assert!(
        draw(styles, panel, vec![key(true)])?
            .2
            .is_some_and(|change| current.apply(change))
    );
    assert!(!current.checked);
    assert!(draw(styles, panel, vec![key(false)])?.2.is_none());
    let pointer = |pressed| {
        let pos = notify.rect.center();
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]
    };
    assert!(draw(styles, panel, pointer(true))?.2.is_none());
    assert!(
        draw(styles, panel, pointer(false))?
            .2
            .is_some_and(|c| !c.desired)
    );
    assert!(draw(styles, panel, vec![])?.2.is_none());
    let mut blocked = panel;
    blocked.save.busy = true;
    blocked.notify.disabled = true;
    let (save, notify, change) = draw(styles, blocked, pointer(true))?;
    assert!(!save.enabled() && !notify.enabled() && change.is_none());
    assert!(draw(styles, blocked, pointer(false))?.2.is_none());
    println!("egui 輸入、焦點與無障礙樹驗證通過");
    Ok(())
}

/// <summary>用原生控制項回報的矩形輸入指標。確認可更改混合核取、單選、滑桿、下拉與文字草稿。</summary>
#[cfg(feature = "forms")]
pub(super) fn check_form(
    styles: Styles<'_>,
    form: super::forms::Form,
) -> Result<(), Box<dyn std::error::Error>> {
    use bricks_egui::{checkbox, radio_group, select, slider, text_field};
    use egui::{Pos2, Rect, pos2};
    let context = Context::default();
    context.enable_accesskit();
    let mut draft = String::new();
    let menu_target = std::cell::Cell::new(None);
    let mut draw = |events: Vec<Event>| {
        let mut result = None;
        let output = context.run(
            RawInput {
                events,
                screen_rect: Some(Rect::from_min_max(Pos2::ZERO, pos2(460., 580.))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let old = ui.visuals().clone();
                    let c = checkbox(ui, styles, form.check);
                    let r = radio_group(ui, styles, form.radio);
                    let s = slider(ui, styles, form.slider_mount, form.slider);
                    let f = text_field(ui, styles, form.field, &mut draft);
                    let m = select(ui, styles, form.select);
                    assert_eq!(ui.visuals(), &old);
                    result = Some((c, r, s, f, m));
                });
            },
        );
        // 彈層第一次量測後可能翻轉方向。使用原生無障礙樹上的最新矩形選中第二個同名項目。
        let tree = output
            .platform_output
            .accesskit_update
            .ok_or("沒有表單節點")?;
        let target = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == Role::Button && n.label() == Some("West"))
            .filter_map(|(_, n)| n.bounds())
            .max_by(|a, b| a.y0.total_cmp(&b.y0));
        menu_target
            .set(target.map(|r| pos2(((r.x0 + r.x1) * 0.5) as f32, ((r.y0 + r.y1) * 0.5) as f32)));
        result.ok_or("缺少表單回應")
    };
    let point = |pos: Pos2, pressed| {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]
    };
    let (c, r, s, field, menu) = draw(vec![])?;
    assert!(c.1.is_none() && r.1.is_none() && s.1.is_none() && menu.1.is_none());
    let p = c.0.rect.center();
    draw(point(p, true))?;
    assert!(
        draw(point(p, false))?
            .0
            .1
            .is_some_and(|change| change.desired)
    );
    let p = r.0.rect.left_bottom() + egui::vec2(10., -12.);
    draw(point(p, true))?;
    assert_eq!(draw(point(p, false))?.1.1, Some(1));
    let p = pos2(s.0.rect.left() + 94., s.0.rect.center().y);
    let start = draw(point(p, true))?.2.1;
    let end = draw(point(p, false))?.2.1;
    assert_eq!(start.or(end), Some(10));
    field.request_focus();
    assert!(draw(vec![Event::Text("繁體".into())])?.3.changed());
    let p = menu.0.rect.center();
    draw(point(p, true))?;
    draw(point(p, false))?;
    draw(vec![])?;
    let p = menu_target.get().ok_or("下拉選項未開啟")?;
    draw(point(p, true))?;
    assert_eq!(draw(point(p, false))?.4.1, Some(1));
    assert_eq!(draft, "繁體");
    Ok(())
}

/// <summary>回放文字選取後縮窄與復原，驗證正式值未變、原生選取及密碼遮蔽仍生效。</summary>
#[cfg(feature = "forms")]
pub(super) fn check_editors(
    styles: Styles<'_>,
    mut form: super::forms::Form,
) -> Result<(), Box<dyn std::error::Error>> {
    use super::bricks::PasswordText;
    use bricks_egui::{password, textarea};
    let context = Context::default();
    context.enable_accesskit();
    let mut notes = String::new();
    let mut secret = PasswordText::new(form.password.value.to_owned());
    let mut draw = |width, events, reveal, enabled: bool| {
        let mut result = None;
        let output = context.run(
            RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 320.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let before = ui.visuals().clone();
                    if reveal {
                        form.password.revealed = true;
                    }
                    if !enabled {
                        ui.disable();
                    }
                    let area = textarea(ui, styles, form.notes, &mut notes);
                    let pass = password(ui, styles, &mut form.password, &mut secret);
                    assert_eq!(*ui.visuals(), before);
                    result = Some((area, pass, notes.clone(), form.password.revealed));
                });
            },
        );
        let (area, pass, value, revealed) = result.ok_or("沒有編輯器回應")?;
        let tree = output
            .platform_output
            .accesskit_update
            .ok_or("缺少文字節點")?;
        if !revealed {
            assert!(
                tree.nodes
                    .iter()
                    .any(|(_, n)| n.role() == Role::PasswordInput)
            );
            assert!(!format!("{tree:?}").contains(form.password.value));
        }
        Ok::<_, &'static str>((area, pass, value, revealed))
    };
    let (area, _, _, _) = draw(460., vec![], false, true)?;
    area.request_focus();
    let text = "第 1 行\n第 2 行\n第 3 行\n第 4 行\n第 5 行";
    let (area, _, value, _) = draw(460., vec![Event::Paste(text.into())], false, true)?;
    assert!(area.changed() && value == text && !form.notes.accepts_text(&value));
    let select_all = Event::Key {
        key: Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    draw(460., vec![select_all], false, true)?;
    let (narrow, _, pending, _) = draw(164., vec![], false, true)?;
    assert!(narrow.id == area.id && narrow.has_focus() && pending == value);
    let (_, pass, edited, _) = draw(460., vec![Event::Text("好\n改".into())], false, true)?;
    assert!(edited == "好\n改" && form.notes.accepts_text(&edited));
    pass.request_focus();
    let (_, pass, _, _) = draw(460., vec![Event::Text("7".into())], false, true)?;
    assert!(pass.changed());
    assert!(draw(460., vec![], true, true)?.3);
    let lost = vec![Event::WindowFocused(false), Event::WindowFocused(true)];
    assert!(!draw(460., lost, false, true)?.3);
    assert!(!draw(460., vec![], false, true)?.3);
    let (area, pass, _, revealed) = draw(460., vec![], true, false)?;
    assert!(!area.enabled() && !pass.enabled() && !revealed);
    Ok(())
}
