//! 只經由套件的公開介面重播多份實例、鍵盤、拖放與時間事件。
use rust_ui_bricks::{
    behavior::{DropRejectionReason, FloatingSide},
    egui::{self, Event, ImeEvent, Key, Modifiers, PointerButton, pos2, vec2},
    prelude::*,
    skin, tooltip_plan,
};

/// <summary>每個案例獨立建立宿主與字型，上下文不跨測試分享。</summary>
fn context() -> egui::Context {
    let ctx = egui::Context::default();
    skin::fonts(&ctx);
    ctx
}
/// <summary>所有座標都是一倍邏輯點。</summary>
fn input(events: Vec<Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            vec2(510., 720.),
        )),
        events,
        ..Default::default()
    }
}
/// <summary>完整重播按下和放開，讓後續按鍵獨立。</summary>
fn press(key: Key) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            pressed,
            physical_key: None,
            repeat: false,
            modifiers: if key == Key::K {
                Modifiers::COMMAND
            } else {
                Modifiers::NONE
            },
        })
        .to_vec()
}
/// <summary>同頁兩份同識別清單，取放、切換焦點、失焦和提交不能相互污染。</summary>
#[test]
fn separate_orders() -> Result<(), &'static str> {
    let ctx = context();
    let mut orders = [
        SortableEngine::<4>::default(),
        SortableEngine::<4>::default(),
    ];
    for o in &mut orders {
        o.set_items(&[10, 20, 30]).map_err(|_| "順序無效")?;
    }
    let mut frame = |raw| {
        let mut changed = [false; 2];
        let _ = ctx.run(raw, |ctx| {
            show(ctx, &mut Theme::Frost, |ui| {
                for (i, o) in orders.iter_mut().enumerate() {
                    let evt = ui.sortable(o, |id| match id {
                        10 => ("a", ""),
                        20 => ("b", ""),
                        _ => ("c", ""),
                    });
                    changed[i] |= evt.changed;
                }
            })
        });
        (orders.clone(), changed)
    };
    frame(input(vec![]));
    let click = |y| {
        let pos = pos2(461., y);
        let mut events = vec![Event::PointerMoved(pos)];
        events.extend([true, false].map(|pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        }));
        input(events)
    };
    frame(click(52.));
    let (o, _) = frame(input(press(Key::ArrowDown)));
    assert_eq!(o[0].preview_slice(), [20, 10, 30]);
    assert_eq!(o[0].committed_slice(), [10, 20, 30]);
    frame(click(279.));
    let (o, _) = frame(input(press(Key::ArrowDown)));
    assert_eq!(o[0].preview_slice(), [10, 20, 30]);
    assert_eq!(o[1].preview_slice(), [20, 10, 30]);
    let mut raw = input(vec![]);
    raw.focused = false;
    let (o, _) = frame(raw);
    assert_eq!(o[1].preview_slice(), [10, 20, 30]);
    frame(input(vec![]));
    frame(click(52.));
    frame(input(press(Key::ArrowDown)));
    let (o, changed) = frame(input(press(Key::Space)));
    assert_eq!(changed, [true, false]);
    assert_eq!(o[0].committed_slice(), [20, 10, 30]);
    Ok(())
}
/// <summary>主題下的快捷鍵開啟、略過停用、別名搜尋、鍵盤選擇與取消均不依賴展廳。</summary>
#[test]
fn commands_keyword_and_disabled() {
    let ctx = context();
    let mut palette = CommandPalette::default();
    let items = [
        Command {
            label: "停用",
            keywords: "",
            disabled: true,
        },
        Command {
            label: "海岸",
            keywords: "sea",
            disabled: false,
        },
        Command::from("山"),
    ];
    let mut frame = |events| {
        let mut action = None;
        let _ = ctx.run(input(events), |ctx| {
            show(ctx, &mut Theme::Midnight, |ui| {
                if let Some(idx) = ui.commands("選取", &mut palette, &items) {
                    action = Some(idx);
                }
            })
        });
        (action, palette.is_open())
    };
    frame(vec![]);
    assert_eq!(frame(press(Key::K)), (None, true));
    frame(vec![]);
    frame(press(Key::ArrowDown));
    assert_eq!(frame(press(Key::Enter)), (Some(2), false));
    frame(vec![]);
    frame(press(Key::K));
    frame(vec![]);
    frame(vec![Event::Text("SEA".into())]);
    assert_eq!(frame(press(Key::Enter)), (Some(1), false));
    frame(vec![]);
    frame(press(Key::K));
    frame(vec![]);
    frame(vec![Event::Text("xyz".into())]);
    assert_eq!(frame(press(Key::Enter)), (None, true));
    assert_eq!(frame(press(Key::Escape)), (None, false));
}
/// <summary>OVL-13、OVL-14、OVL-G。外部工程自行組合命令面板，取消時僅可交還原視口的有效來源一次。</summary>
#[test]
fn command_focus_returns_once_to_an_eligible_source() {
    for case in ["正常", "停用", "移焦", "失焦", "卸載", "逾期"] {
        let ctx = context();
        let mut palette = CommandPalette::default();
        let mut target = egui::Id::NULL;
        let mut alternate = egui::Id::NULL;
        for step in 0..8 {
            let mut raw = input(match step {
                2 => press(Key::K),
                4 => press(Key::Escape),
                _ => vec![],
            });
            raw.focused = step != 5 || case != "失焦";
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if case != "卸載" || step < 4 {
                        let source =
                            ui.add_enabled(case != "停用" || step < 5, egui::Button::new("來源"));
                        target = source.id;
                        if step == 1 {
                            source.request_focus();
                        }
                    }
                    let other = ui.push_id("備用", |ui| ui.button("其他輸入")).inner;
                    alternate = other.id;
                    if step == 5 && case == "移焦" {
                        other.request_focus();
                    }
                });
                if step == 2 {
                    assert!(palette.open_shortcut(ctx));
                }
                if palette.is_open() {
                    let modal = egui::Modal::new(egui::Id::new("測試命令")).show(ctx, |ui| {
                        palette.content(ui, "搜尋", &["前往旅程"]);
                    });
                    if modal.should_close() {
                        palette.dismiss(ctx, modal.response.layer_id);
                    }
                } else if step != 5 || case != "逾期" {
                    palette.restore_focus(ctx);
                }
            });
            if step == 6 {
                let expected = match case {
                    "正常" => Some(target),
                    "移焦" => Some(alternate),
                    _ => None,
                };
                assert_eq!(ctx.memory(|m| m.focused()), expected, "{case}");
                ctx.memory_mut(|m| m.stop_text_input());
            }
        }
        assert!(!palette.is_open());
        assert!(ctx.memory(|m| m.focused().is_none()));
    }
    // 同層另一個欄位已接手輸入時，關閉舊命令面板不能撤銷新欄位的候選窗。
    let ctx = context();
    let mut palette = CommandPalette::default();
    let mut text = String::new();
    palette.open();
    for step in 0..3 {
        let output = ctx.run(input(vec![]), |ctx| {
            let modal = egui::Modal::new(egui::Id::new("交接測試")).show(ctx, |ui| {
                palette.content(ui, "搜尋", &["前往旅程"]);
                let id = ui.make_persistent_id("補充說明");
                if step == 2 {
                    ctx.memory_mut(|m| m.request_focus(id));
                }
                ui.add(egui::TextEdit::singleline(&mut text).id(id));
            });
            if step == 2 {
                palette.dismiss(ctx, modal.response.layer_id);
            }
        });
        if step > 0 {
            assert!(output.platform_output.ime.is_some());
        }
    }
}
/// <summary>OVL-08。搜尋時用實際節點識別指向唯一目前命令，停用與查無結果時撤銷指向。</summary>
#[test]
fn command_accessible_selection_tracks_results() -> Result<(), &'static str> {
    let ctx = context();
    ctx.enable_accesskit();
    let mut palette = CommandPalette::default();
    palette.open();
    let mut frame = |events, disabled| {
        let mut action = None;
        let output = ctx.run(input(events), |ctx| {
            show(ctx, &mut Theme::Midnight, |ui| {
                let commands = ["海岸", "停用", "山景"].map(|label| Command {
                    label,
                    keywords: "",
                    disabled: disabled || label == "停用",
                });
                if let Some(index) = ui.commands("目的地", &mut palette, &commands) {
                    action = Some(index);
                }
            })
        });
        assert_eq!(action, None);
        output.platform_output.accesskit_update.ok_or("沒有輔助樹")
    };
    frame(vec![], false)?;
    for (events, disabled, description, selected) in [
        (vec![], false, "第 1 項，共 3 項，海岸", Some("海岸")),
        (
            press(Key::ArrowDown),
            false,
            "第 3 項，共 3 項，山景",
            Some("山景"),
        ),
        (vec![], true, "沒有可執行的命令", None),
        (
            vec![Event::Text("雪".into())],
            false,
            "沒有符合的項目",
            None,
        ),
    ] {
        let tree = frame(events, disabled)?;
        let field = tree
            .nodes
            .iter()
            .find(|(_, n)| {
                n.label() == Some("目的地") && n.role() == egui::accesskit::Role::TextInput
            })
            .ok_or("沒有具名搜尋欄")?;
        assert_eq!(tree.focus, field.0);
        assert_eq!(field.1.description(), Some(description));
        let mut active = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.is_selected() == Some(true));
        let node = active.next();
        assert!(active.next().is_none());
        assert_eq!(field.1.active_descendant(), node.map(|(id, _)| *id));
        assert_eq!(node.and_then(|(_, n)| n.label()), selected);
        if let Some((_, item)) = node {
            assert!(!item.is_disabled());
            assert_eq!(item.description(), Some("目前命令"));
        }
    }
    Ok(())
}

/// <summary>OVL-13。聚焦於清單時，替換、停用、重排或刪除目標都不能把舊確認轉移給另一個結果。</summary>
#[test]
fn command_focused_row_cannot_activate_a_replacement() -> Result<(), &'static str> {
    for replacement in ["新名稱", "停用", "重排", "刪除", "不變"] {
        let ctx = context();
        ctx.enable_accesskit();
        let mut palette = CommandPalette::default();
        palette.open();
        let mut actions = Vec::new();
        let mut frame = |events, change| {
            let output = ctx.run(input(events), |ctx| {
                show(ctx, &mut Theme::Frost, |ui| {
                    let mut commands = [Command::from("北站"), Command::from("南站")];
                    let mut count = 2;
                    if change {
                        match replacement {
                            "停用" => commands[1].disabled = true,
                            "重排" => commands.swap(0, 1),
                            "刪除" => count = 1,
                            "新名稱" => commands[1].label = "西站",
                            _ => {}
                        }
                    }
                    if let Some(index) = ui.commands("目的地", &mut palette, &commands[..count])
                    {
                        actions.push(index);
                    }
                })
            });
            let tree = output
                .platform_output
                .accesskit_update
                .ok_or("沒有輔助樹")?;
            Ok::<_, &'static str>(
                tree.nodes
                    .iter()
                    .find(|(id, _)| *id == tree.focus)
                    .and_then(|(_, n)| n.label())
                    .map(str::to_owned),
            )
        };
        frame(vec![], false)?;
        frame(vec![], false)?;
        frame(press(Key::ArrowDown), false)?;
        frame(press(Key::Tab), false)?;
        assert_eq!(frame(vec![], false)?.as_deref(), Some("南站"));
        frame(press(Key::Enter), true)?;
        let focused = frame(vec![], true)?;
        if replacement == "不變" {
            assert_eq!(actions, [1]);
            assert!(!palette.is_open());
        } else {
            assert!(actions.is_empty(), "{replacement} 誤觸 {actions:?}");
            assert_eq!(focused.as_deref(), Some("目的地"), "{replacement}");
            assert!(palette.is_open());
        }
    }
    Ok(())
}

/// <summary>短清單與超出內嵌容量的清單皆可循環到最後一列，鍵盤移入及按下確認時保持原索引。</summary>
#[test]
fn command_long_list_focus_scroll_and_commit() -> Result<(), &'static str> {
    for count in [32, 33, 128] {
        let ctx = context();
        ctx.enable_accesskit();
        let names: Vec<_> = (1..=count).map(|i| format!("車站 {i}")).collect();
        let commands: Vec<_> = names.iter().map(String::as_str).collect();
        let mut palette = CommandPalette::default();
        palette.open();
        let mut action = Vec::new();
        let mut tick = 0;
        let mut frame = |events| {
            let mut raw = input(events);
            tick += 1;
            raw.time = Some(tick as f64 / 30.);
            let output = ctx.run(raw, |ctx| {
                show(ctx, &mut Theme::Frost, |ui| {
                    if let Some(index) = ui.commands("定位車站", &mut palette, &commands) {
                        action.push(index);
                    }
                })
            });
            output.platform_output.accesskit_update.ok_or("無清單節點")
        };
        frame(vec![])?;
        frame(vec![])?;
        frame(press(Key::ArrowUp))?;
        frame(press(Key::Tab))?;
        for _ in 0..12 {
            frame(vec![])?;
        }
        let tree = frame(vec![])?;
        let row = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == tree.focus)
            .ok_or("失去清單焦點")?;
        assert_eq!(row.1.label(), Some(commands[count - 1]));
        let bounds = row.1.bounds().ok_or("目前結果缺少位置")?;
        let top = tree
            .nodes
            .iter()
            .find(|(_, n)| {
                n.label() == Some("定位車站") && n.role() == egui::accesskit::Role::TextInput
            })
            .and_then(|(_, n)| n.bounds())
            .ok_or("缺少搜尋欄")?;
        let bottom = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("關閉"))
            .and_then(|(_, n)| n.bounds())
            .ok_or("缺少關閉鈕")?;
        assert!(
            bounds.y0 >= top.y1 && bounds.y1 <= bottom.y0,
            "結果未捲入面板 {bounds:?}"
        );
        frame(press(Key::Enter))?;
        frame(vec![])?;
        assert_eq!(action, [count - 1]);
    }
    Ok(())
}

/// <summary>候選字不交給正式搜尋，輸入法確認與執行指令分兩次處理。</summary>
#[test]
fn commands_ime_and_stale_item() {
    let ctx = context();
    let mut palette = CommandPalette::default();
    palette.open();
    let mut frame = |events, last: &str| {
        let mut action = None;
        let output = ctx.run(input(events), |ctx| {
            show(ctx, &mut Theme::Plum, |ui| {
                if let Some(i) = ui.commands("搜尋", &mut palette, &["雪山廳", last]) {
                    action = Some(i);
                }
            })
        });
        if action.is_some() || !palette.is_open() {
            assert!(
                output.platform_output.ime.is_none(),
                "已關閉的面板仍在要求文字輸入"
            );
        }
        (
            action,
            palette.query().to_owned(),
            output.platform_output.ime.is_some(),
        )
    };
    frame(vec![], "海岸廳");
    frame(vec![], "海岸廳");
    let preedit = vec![
        Event::Ime(ImeEvent::Enabled),
        Event::Ime(ImeEvent::Preedit("hai".into())),
    ];
    assert_eq!(frame(preedit, "海岸廳"), (None, String::new(), true));
    // 候選清單也會使用定位鍵，不能丟失正在確認的字或將焦點移交命令。
    assert_eq!(
        frame(press(Key::Tab), "海岸廳"),
        (None, String::new(), true)
    );
    let mut commit = vec![Event::Ime(ImeEvent::Commit("海".into()))];
    commit.extend(press(Key::Enter));
    assert_eq!(frame(commit, "海岸廳"), (None, "海".into(), true));
    assert_eq!(frame(press(Key::Tab), "海岸廳"), (None, "海".into(), false));
    // 結果按鈕上的延遲提交和反向定位一起到達，不能將舊的候選文字送回搜尋欄。
    let mut back = press(Key::Tab);
    for event in &mut back {
        if let Event::Key { modifiers, .. } = event {
            *modifiers = Modifiers::SHIFT;
        }
    }
    back.insert(0, Event::Ime(ImeEvent::Commit("舊".into())));
    assert_eq!(frame(back, "海岸廳"), (None, "海".into(), false));
    assert_eq!(frame(vec![], "海岸廳"), (None, "海".into(), true));
    assert_eq!(frame(press(Key::Enter), "海洋廳").0, None);
    assert_eq!(frame(press(Key::Enter), "海洋廳").0, Some(1));
}
/// <summary>以完整視窗拖放事件檢查位置、件數與混合成功及失敗結果。</summary>
#[test]
fn drop_targets_and_modal() {
    let ctx = context();
    let mut areas = [Documents::<2>::default(), Documents::default()];
    let mut commands = CommandPalette::default();
    let mut frame = |events, dropped_files| {
        let mut raw = input(events);
        raw.dropped_files = dropped_files;
        let mut rejected = [0, 0];
        let _ = ctx.run(raw, |ctx| {
            show(ctx, &mut Theme::Frost, |ui| {
                ui.commands("搜尋", &mut commands, &["開啟"]);
                for (idx, files) in areas.iter_mut().enumerate() {
                    rejected[idx] += ui.documents("拖入", files).rejected;
                }
            })
        });
        ([areas[0].len(), areas[1].len()], rejected)
    };
    let files = || {
        ["ok.PDF", "bad.png"]
            .map(|name| egui::DroppedFile {
                name: name.to_owned(),
                bytes: Some(b"%PDF-1.7".as_slice().into()),
                ..Default::default()
            })
            .to_vec()
    };
    frame(vec![], vec![]);
    frame(press(Key::K), vec![]);
    frame(vec![], vec![]);
    assert_eq!(
        frame(vec![Event::PointerMoved(pos2(45., 108.))], files()).0,
        [0, 0]
    );
    frame(press(Key::Escape), vec![]);
    frame(vec![], vec![]);
    assert_eq!(
        frame(vec![Event::PointerMoved(pos2(70., 258.))], files()),
        ([0, 1], [0, 1])
    );
    assert_eq!(
        frame(vec![Event::PointerMoved(pos2(115., 112.))], files()),
        ([1, 1], [1, 0])
    );
    assert_eq!(
        frame(vec![Event::PointerMoved(pos2(2., 1.))], files()),
        ([1, 1], [0, 0])
    );
}
/// <summary>大小、偽造副檔名、滿額和重複移除都不會耗用下一個有效名額。</summary>
#[test]
fn document_policy_and_identity() -> Result<(), DocumentError> {
    let mut docs = Documents::<1>::default();
    assert_eq!(
        docs.sample_pdf("large.pdf", 10 * 1024 * 1024 + 1),
        Err(DocumentError::Rejected(DropRejectionReason::FileTooLarge))
    );
    for name in ["a.svg", "a.png", "a.pdf"] {
        assert!(
            docs.add_bytes(name, b"not a document".as_slice().into())
                .is_err()
        );
    }
    assert!(docs.is_empty());
    let first = docs.add_bytes("測試.PNG", b"\x89PNG\r\n\x1a\n".as_slice().into())?;
    assert!(matches!(docs.entries()[0].source, DocumentSource::Bytes(_)));
    assert_eq!(
        docs.sample_pdf("a.pdf", 1234),
        Err(DocumentError::Rejected(DropRejectionReason::TooManyFiles))
    );
    assert!(docs.remove(first).is_some());
    let next = docs.sample_pdf("a.pdf", 1234)?;
    assert!(docs.remove(first).is_none());
    assert_ne!(first, next);
    assert_eq!(docs.entries()[0].id, next);
    assert!(matches!(docs.entries()[0].source, DocumentSource::Sample));
    Ok(())
}
/// <summary>固定時間重畫、改變方向、中途關閉動效與負數單位。</summary>
#[test]
fn animated_number_retarget() {
    let ctx = context();
    let mut state = AnimatedNumber::new(0, 2);
    let mut frame = |time, value, reduced| {
        let mut raw = input(vec![]);
        raw.time = Some(time);
        state.reduced_motion = reduced;
        let mut text = String::new();
        let _ = ctx.run(raw, |ctx| {
            text = state.text(ctx, value, "¥", " 元");
        });
        (state.displayed(), text)
    };
    assert_eq!(frame(0., 200000, false).0, 0);
    let half = frame(0.16, 200000, false).0;
    assert!(half > 0 && half < 200000);
    assert_eq!(frame(0.16, -100000, false).0, half);
    assert!(frame(0.22, -100000, false).0 < half);
    assert_eq!(frame(0.23, -100000, true).1, "-¥1,000.00 元");
    assert_eq!(frame(0.24, 150, false).0, -100000);
    assert_eq!(frame(0.67, 150, false).1, "¥1.50 元");
}
/// <summary>貼近視窗邊緣的提示須翻轉，箭頭隨面板偏移，視窗外的錨點不繪製。</summary>
#[test]
fn shifted_tooltip() -> Result<(), &'static str> {
    let viewport = (0, 0, 310, 240);
    let p = tooltip_plan((0, 3, 14, 24), viewport, (164, 32), Placement::TopCenter)
        .ok_or("定位失敗")?;
    assert!(p.flipped && p.shifted);
    assert_eq!(p.arrow.attached_side, FloatingSide::Top);
    assert!(p.arrow.center_offset_px < 0);
    assert!(p.rect.x >= 1 && p.rect.y >= 27);
    assert!(
        tooltip_plan(
            (400, 12, 30, 30),
            viewport,
            (200, 32),
            Placement::LeftCenter
        )
        .is_none()
    );
    Ok(())
}

/// <summary>實體檔案和記憶體附件適用相同的格式檢查，保留正確來源。只移除測試專用的新檔。</summary>
#[test]
fn document_path() -> Result<(), Box<dyn std::error::Error>> {
    use std::{fs::File, io::Write};
    let path = std::env::temp_dir().join(format!(
        "bricks-{}-{}.pdf",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    let mut docs = Documents::<2>::default();
    let mut file = File::create_new(&path)?;
    file.write_all(b"%PDF-1.7\nexample\n")?;
    drop(file);
    let result = docs.add_path(&path);
    std::fs::remove_file(&path)?;
    let id = result?;
    assert_eq!(docs.entries()[0].size, 17);
    assert!(matches!(&docs.entries()[0].source,DocumentSource::Path(p) if *p==path));
    assert!(matches!(docs.add_path(&path), Err(DocumentError::Read(_))));
    assert_eq!(docs.remove(id).map(|d| d.size), Some(17));
    Ok(())
}
