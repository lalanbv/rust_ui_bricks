use bricks_components::{ButtonSize, ButtonSpec};
use bricks_egui::BricksUi;
use bricks_resolve::{ComponentVariant, ThemePublisher, ThemeSpec};
use bricks_tokens::{BricksError, IdAllocator, ThemeMode};
use egui::{Context, Event, Id, Key, Modifiers, PointerButton, RawInput};

/// <summary>透過實際框架輸入回合驗證指標、鍵盤、禁用、換色與掛載身分。</summary>
#[test]
fn input_and_local_styles() -> Result<(), BricksError> {
    let ctx = Context::default();
    let mut theme = ThemePublisher::new(&ThemeSpec::default())?;
    let mut ids = IdAllocator::new();
    let spec = ButtonSpec {
        mount: ids.next_id()?,
        action: ids.next_id()?,
        scope: None,
        label: "Save",
        shortcut_hint: None,
        variant: ComponentVariant::Primary,
        size: ButtonSize::Md,
        disabled: false,
        busy: false,
    };
    let draw = |events, p: &ThemePublisher, busy, insert| {
        let mut response = None;
        let output = ctx.run(
            RawInput {
                events,
                ..RawInput::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let before = ui.visuals().clone();
                    let view = BricksUi::new(p.current(), Id::new("window"), None);
                    view.show(ui, |ui| {
                        if insert {
                            ui.label("other");
                        }
                        response = Some(view.button(ui, ButtonSpec { busy, ..spec }));
                    });
                    assert_eq!(*ui.visuals(), before);
                });
            },
        );
        assert!(!output.shapes.is_empty());
        response.ok_or_else(|| BricksError::invalid("empty.frame"))
    };
    let first = draw(vec![], &theme, false, false)?;
    let pos = first.rect.center();
    let pointer = |pressed| {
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
    assert!(!draw(pointer(true), &theme, false, false)?.clicked());
    assert!(draw(pointer(false), &theme, false, false)?.clicked());
    assert!(!draw(vec![], &theme, false, false)?.clicked());
    first.request_focus();
    let mut appearance = theme.current().appearance;
    appearance.mode = ThemeMode::Dark;
    theme.publish_appearance(appearance)?;
    let next = draw(vec![], &theme, false, true)?;
    assert_eq!(first.id, next.id);
    assert!(next.has_focus());
    let key = Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    assert!(draw(vec![key], &theme, false, true)?.clicked());
    assert!(!draw(pointer(true), &theme, true, false)?.clicked());
    assert!(!draw(pointer(false), &theme, true, false)?.clicked());
    Ok(())
}

/// <summary>向真正的文字編輯元件注入組字事件。此測試不包含平台輸入法及候選窗。</summary>
#[test]
fn composition_survives_local_theme_change() -> Result<(), BricksError> {
    use egui::ImeEvent;
    let ctx = Context::default();
    let mut theme = ThemePublisher::new(&ThemeSpec::default())?;
    let mount = IdAllocator::new().next_id()?;
    let draw = |text: &mut String, events, theme: &ThemePublisher| {
        let mut input = None;
        let _ = ctx.run(
            RawInput {
                events,
                ..RawInput::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let view = BricksUi::new(theme.current(), Id::new("ime"), None);
                    view.show(ui, |ui| {
                        input = Some(view.field(ui, mount, "Name", text, false));
                    });
                });
            },
        );
        input.ok_or(BricksError::invalid("empty.field"))
    };
    let mut text = String::new();
    let first = draw(&mut text, vec![], &theme)?;
    first.request_focus();
    draw(
        &mut text,
        vec![
            Event::Ime(ImeEvent::Enabled),
            Event::Ime(ImeEvent::Preedit("bei".into())),
        ],
        &theme,
    )?;
    let mut dark = theme.current().appearance;
    dark.mode = ThemeMode::Dark;
    theme.publish_appearance(dark)?;
    let next = draw(&mut text, vec![], &theme)?;
    assert_eq!(first.id, next.id);
    assert!(next.has_focus());
    draw(
        &mut text,
        vec![
            Event::Ime(ImeEvent::Commit("北".into())),
            Event::Ime(ImeEvent::Disabled),
        ],
        &theme,
    )?;
    draw(&mut text, vec![], &theme)?;
    assert_eq!(text, "北");
    Ok(())
}

/// <summary>送入真實框架的鍵盤與指標事件，確認受控元件在換序和停用時的啟動資格。</summary>
#[test]
fn choices_handle_keyboard_pointer_and_remount() -> Result<(), BricksError> {
    use bricks_components::{Checked, ChoiceKind, ChoiceSpec};
    let ctx = Context::default();
    let theme = ThemePublisher::new(&ThemeSpec::default())?;
    let mut ids = IdAllocator::new();
    let group = ids.next_id()?;
    let draw = |input, spec, insert| {
        let mut response = None;
        let _ = ctx.run(
            RawInput {
                events: input,
                ..RawInput::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let view = BricksUi::new(theme.current(), Id::new("choices"), None);
                    view.show(ui, |ui| {
                        if insert {
                            ui.label("改變順序");
                        }
                        response = Some(view.choice(ui, spec));
                    });
                });
            },
        );
        response.ok_or_else(|| BricksError::invalid("test.no_choice"))
    };
    for kind in [
        ChoiceKind::Switch,
        ChoiceKind::Checkbox,
        ChoiceKind::Radio { group, index: 0 },
    ] {
        let spec = ChoiceSpec {
            mount: ids.next_id()?,
            label: "操作",
            kind,
            state: if kind == ChoiceKind::Checkbox {
                Checked::Mixed
            } else {
                Checked::Off
            },
            disabled: false,
        };
        let first = draw(vec![], spec, false)?;
        first.request_focus();
        let key = |pressed| Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let pressed = draw(vec![key(true)], spec, true)?;
        assert_eq!(first.id, pressed.id);
        assert!(pressed.clicked(), "{kind:?}");
        draw(vec![key(false)], spec, true)?;
        let pos = pressed.rect.center();
        let pointer = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        draw(vec![Event::PointerMoved(pos), pointer(true)], spec, true)?;
        let click = draw(vec![pointer(false)], spec, true)?;
        assert!(click.clicked(), "{kind:?}");
        let disabled = ChoiceSpec {
            disabled: true,
            ..spec
        };
        draw(vec![pointer(true)], disabled, true)?;
        assert!(!draw(vec![pointer(false)], disabled, true)?.clicked());
        assert_ne!(
            draw(
                vec![],
                ChoiceSpec {
                    mount: ids.next_id()?,
                    ..spec
                },
                true
            )?
            .id,
            first.id
        );
    }
    Ok(())
}

/// <summary>前後兩個按鈕間的三項單選只有一個循序焦點。方向鍵保留給群組，不進入框架的空間導覽。</summary>
#[test]
fn radio_group_has_a_single_tab_stop() -> Result<(), BricksError> {
    use bricks_components::RadioGroupSpec;
    let ctx = Context::default();
    let theme = ThemePublisher::new(&ThemeSpec::default())?;
    let mut ids = IdAllocator::new();
    let group = RadioGroupSpec {
        mount: ids.next_id()?,
        legend: "間距",
        options: &["a", "b", "c"],
        selected_index: 1,
    };
    let choices = [
        group.option(0, ids.next_id()?, false)?,
        group.option(1, ids.next_id()?, false)?,
        group.option(2, ids.next_id()?, false)?,
    ];
    let frame = |key: Option<Key>, modifiers: Modifiers| {
        let mut refs = Vec::new();
        let mut events = Vec::new();
        if let Some(key) = key {
            for pressed in [true, false] {
                events.push(Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                });
            }
        }
        let _ = ctx.run(
            RawInput {
                events,
                modifiers,
                ..RawInput::default()
            },
            |ctx| {
                refs.clear();
                egui::CentralPanel::default().show(ctx, |ui| {
                    let view = BricksUi::new(theme.current(), Id::new("radio-tab"), None);
                    ui.horizontal(|ui| {
                        refs.push(ui.button("before"));
                        for spec in choices {
                            refs.push(view.choice(ui, spec));
                        }
                        refs.push(ui.button("after"));
                    });
                });
            },
        );
        refs
    };
    let refs = frame(None, Modifiers::NONE);
    assert_eq!(refs.len(), 5);
    refs[0].request_focus();
    let check = |key, modifiers, want: usize| {
        frame(Some(key), modifiers);
        let current = frame(None, Modifiers::NONE);
        assert_eq!(
            current.iter().position(|r| r.has_focus()),
            Some(want),
            "{key:?} {modifiers:?}"
        );
    };
    check(Key::Tab, Modifiers::NONE, 2);
    check(Key::ArrowRight, Modifiers::NONE, 2);
    check(Key::Tab, Modifiers::NONE, 4);
    check(Key::Tab, Modifiers::SHIFT, 2);
    check(Key::Tab, Modifiers::SHIFT, 0);
    Ok(())
}

/// <summary>讀取 egui 實際送出的無障礙節點，逐項核對角色和選取狀態。</summary>
#[test]
fn accessibility_choices_and_summary() -> Result<(), BricksError> {
    use bricks_components::{Checked, ChoiceKind, ChoiceSpec, apps::RecordsModel};
    let ctx = Context::default();
    ctx.enable_accesskit();
    let theme = ThemePublisher::new(&ThemeSpec::default())?;
    let mut ids = IdAllocator::new();
    let mut records = RecordsModel::new(ids.next_id()?)?;
    records.store.toggle_row(2418, false);
    let choices = [
        ChoiceSpec {
            mount: ids.next_id()?,
            label: "深色模式",
            kind: ChoiceKind::Switch,
            state: Checked::On,
            disabled: false,
        },
        ChoiceSpec {
            mount: ids.next_id()?,
            label: "全選本頁",
            kind: ChoiceKind::Checkbox,
            state: Checked::Mixed,
            disabled: false,
        },
        ChoiceSpec {
            mount: ids.next_id()?,
            label: "停用列",
            kind: ChoiceKind::Checkbox,
            state: Checked::Off,
            disabled: true,
        },
        ChoiceSpec {
            mount: ids.next_id()?,
            label: "直角",
            kind: ChoiceKind::Radio {
                group: ids.next_id()?,
                index: 0,
            },
            state: Checked::On,
            disabled: false,
        },
    ];
    let field = ids.next_id()?;
    let mut text = String::from("範例");
    let out = ctx.run(RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let view = BricksUi::new(theme.current(), Id::new("a11y"), None);
            view.field(ui, field, "工作區名稱", &mut text, true);
            for spec in choices {
                view.choice(ui, spec);
            }
            view.record_summary(ui, records.summary());
        });
    });
    let tree = out
        .platform_output
        .accesskit_update
        .ok_or_else(|| BricksError::invalid("test.missing_tree"))?;
    use egui::accesskit::{Invalid, Role, Toggled};
    for (name, role, checked, disabled) in [
        ("深色模式", Role::Switch, Toggled::True, false),
        ("全選本頁", Role::CheckBox, Toggled::Mixed, false),
        ("停用列", Role::CheckBox, Toggled::False, true),
        ("直角", Role::RadioButton, Toggled::True, false),
    ] {
        let mut items = tree.nodes.iter().filter(|(_, n)| n.label() == Some(name));
        let (_, node) = items
            .next()
            .ok_or_else(|| BricksError::invalid("test.missing_choice"))?;
        assert_eq!(node.role(), role);
        assert_eq!(node.toggled(), Some(checked));
        assert_eq!(node.is_disabled(), disabled);
        assert!(items.next().is_none());
    }
    let field = tree
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::TextInput)
        .ok_or_else(|| BricksError::invalid("test.missing_input"))?;
    assert_eq!(field.1.invalid(), Some(Invalid::True));
    assert!(
        tree.nodes
            .iter()
            .any(|(id, n)| field.1.labelled_by().contains(id) && n.value() == Some("工作區名稱"))
    );
    let bar = tree
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::ProgressIndicator)
        .ok_or_else(|| BricksError::invalid("test.missing_progress"))?;
    assert_eq!(bar.1.label(), Some("本頁已選"));
    assert_eq!(bar.1.numeric_value(), Some(20.));
    assert_eq!(bar.1.value(), Some(records.summary().page_text().as_str()));
    assert!(
        tree.nodes
            .iter()
            .any(|(_, n)| n.role() == Role::Label && n.value() == Some("可匯出 1 筆"))
    );
    Ok(())
}

/// <summary>在窄視窗讀回真實的資料表、索引、首要排序及內層核取節點。重排後再以空白鍵啟動原列。</summary>
#[test]
fn table_roles_geometry_and_stable_focus() -> Result<(), BricksError> {
    use bricks_components::{CheckboxSpec, DataTableSpec};
    use bricks_egui::TableColumn;
    use egui::accesskit::{Role, SortDirection};
    let ctx = Context::default();
    ctx.enable_accesskit();
    let theme = ThemePublisher::new(&ThemeSpec::default())?;
    let mut ids = IdAllocator::new();
    let spec = DataTableSpec {
        mount: ids.next_id()?,
        title: "印件紀錄",
        visible_columns: 3,
        total_columns: 4,
        active_sorts: 1,
        page_index: 0,
        page_count: 1,
        total_rows: 2,
    };
    let cols = [
        TableColumn {
            mount: ids.next_id()?,
            width: 116,
            sort: None,
        },
        TableColumn {
            mount: ids.next_id()?,
            width: 116,
            sort: Some(SortDirection::Ascending),
        },
        TableColumn {
            mount: ids.next_id()?,
            width: 116,
            sort: None,
        },
    ];
    let rows = [ids.next_id()?, ids.next_id()?];
    let draw = |events: Vec<Event>, reverse: bool| -> Result<_, BricksError> {
        let mut row_focus = None;
        let mut rects = [[egui::Rect::NOTHING; 3]; 3];
        let mut result = Ok(());
        let keys = if reverse { [rows[1], rows[0]] } else { rows };
        let frame = ctx.run(
            RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(310., 420.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let view = BricksUi::new(theme.current(), Id::new("narrow"), None);
                    let width = ui.available_width();
                    result = view.data_table(ui, spec, &cols, &keys, |ui, row, col| {
                        let response = if let Some(i) = row
                            && col == 0
                        {
                            let active = keys[i] == rows[0];
                            let item = view.choice(
                                ui,
                                CheckboxSpec {
                                    mount: keys[i],
                                    label: if active { "#2418" } else { "#2414" },
                                    checked: active,
                                    indeterminate: false,
                                    disabled: !active,
                                }
                                .into(),
                            );
                            if active {
                                row_focus = Some(item.clone());
                            }
                            item
                        } else {
                            ui.label(if row.is_none() {
                                ["編號", "取件區", "印件"][col]
                            } else {
                                "內容"
                            })
                        };
                        rects[row.map_or(0, |i| i + 1)][col] = response.rect;
                    });
                    assert!(ui.min_rect().width() <= width + 1.);
                });
            },
        );
        result?;
        for index in 0..3 {
            let cells = &rects[index];
            assert!(cells[0].right() <= cells[1].left() && cells[1].right() <= cells[2].left());
            for col in 0..3 {
                assert!((cells[col].left() - rects[0][col].left()).abs() < 1.);
                if index > 0 {
                    assert!(rects[index - 1][col].bottom() <= cells[col].top());
                }
            }
        }
        Ok((
            row_focus.ok_or_else(|| BricksError::invalid("test.focus"))?,
            frame
                .platform_output
                .accesskit_update
                .ok_or_else(|| BricksError::invalid("test.tree"))?,
        ))
    };
    let (active, tree) = draw(vec![], false)?;
    let role = |r| {
        tree.nodes
            .iter()
            .filter(move |(_, n)| n.role() == r)
            .map(|(_, n)| n)
    };
    let table = role(Role::Table)
        .next()
        .ok_or_else(|| BricksError::invalid("test.table"))?;
    assert_eq!(table.label(), Some("印件紀錄"));
    assert_eq!(
        (table.column_count(), table.row_count()),
        (Some(3), Some(3))
    );
    assert_eq!(role(Role::Row).count(), 3);
    assert_eq!(role(Role::ColumnHeader).count(), 3);
    assert_eq!(role(Role::RowHeader).count(), 2);
    assert_eq!(role(Role::Cell).count(), 4);
    assert_eq!(role(Role::CheckBox).count(), 2);
    // 確認表格節點可循子節點走到所有列與核取控制項，孤立的角色名稱不算可達。
    let mut pending = table.children().to_vec();
    let mut visited = std::collections::HashSet::new();
    let mut reached = (0, 0, 0);
    while let Some(id) = pending.pop() {
        assert!(visited.insert(id));
        let node = &tree
            .nodes
            .iter()
            .find(|(key, _)| *key == id)
            .ok_or_else(|| BricksError::invalid("test.broken_node"))?
            .1;
        match node.role() {
            Role::Row => reached.0 += 1,
            Role::CheckBox => reached.1 += 1,
            Role::Cell | Role::RowHeader | Role::ColumnHeader => reached.2 += 1,
            _ => {}
        }
        pending.extend_from_slice(node.children());
    }
    assert_eq!(reached, (3, 2, 9));
    assert!(role(Role::ColumnHeader).any(|c| c.row_index() == Some(0)
        && c.column_index() == Some(1)
        && c.sort_direction() == Some(SortDirection::Ascending)));
    active.request_focus();
    let (after, _) = draw(vec![], true)?;
    assert_eq!(after.id, active.id);
    assert!(after.has_focus());
    let (pressed, _) = draw(
        vec![Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        true,
    )?;
    assert!(pressed.clicked());
    Ok(())
}

/// <summary>重複掛載鍵或多個主要排序方向必須在第一次儲存格回呼前拒絕。</summary>
#[test]
fn invalid_table_rejects_partial_render() -> Result<(), BricksError> {
    use bricks_components::apps::RecordsModel;
    use bricks_egui::TableColumn;
    let mut ids = IdAllocator::new();
    let model = RecordsModel::new(ids.next_id()?)?;
    let spec = model.table_spec(ids.next_id()?);
    let mut cols = [TableColumn {
        mount: ids.next_id()?,
        width: 100,
        sort: None,
    }; 4];
    let row = ids.next_id()?;
    let theme = ThemePublisher::new(&ThemeSpec::default())?;
    let ctx = Context::default();
    let repeated = cols;
    for col in &mut cols {
        col.mount = ids.next_id()?;
    }
    let mut calls = 0;
    let _ = ctx.run(RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let view = BricksUi::new(theme.current(), Id::new("invalid"), None);
            let mut check = |cols: &[TableColumn], rows: &[_]| {
                assert!(
                    view.data_table(ui, spec, cols, rows, |_, _, _| {
                        calls += 1;
                    })
                    .is_err()
                );
            };
            check(&repeated, &[row]);
            check(&cols, &[row, row]);
            check(&cols[..3], &[row]);
            cols[0].sort = Some(egui::accesskit::SortDirection::Ascending);
            cols[1].sort = cols[0].sort;
            check(&cols, &[row]);
        });
    });
    assert_eq!(calls, 0);
    Ok(())
}

/// <summary>同一條件換值後鍵盤焦點仍可用，面板的展開值與篩選按下值各自投影。</summary>
#[test]
fn filters_expose_accessible_states_and_space() -> Result<(), BricksError> {
    use bricks_components::{AccordionSpec, RecordFacet, RecordFilters};
    use egui::accesskit::{Role, Toggled};
    let ctx = Context::default();
    ctx.enable_accesskit();
    let theme = ThemePublisher::new(&ThemeSpec::default())?;
    let mut ids = IdAllocator::new();
    let key = ids.next_id()?;
    let action = ButtonSpec {
        mount: ids.next_id()?,
        action: ids.next_id()?,
        scope: None,
        label: "收合篩選",
        shortcut_hint: None,
        variant: ComponentVariant::Secondary,
        size: ButtonSize::Md,
        disabled: false,
        busy: false,
    };
    let draw = |events, pressed| -> Result<_, BricksError> {
        let mut response = None;
        let out = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let view = BricksUi::new(theme.current(), Id::new("filter"), None);
                    view.accordion_button(
                        ui,
                        action,
                        AccordionSpec {
                            title: "篩選",
                            expanded: true,
                        },
                    );
                    let chip = RecordFilters::default()
                        .with(RecordFacet::South, pressed)
                        .chip(RecordFacet::South, key);
                    response = Some(view.filter_chip(ui, chip, true));
                });
            },
        );
        let tree = out
            .platform_output
            .accesskit_update
            .ok_or_else(|| BricksError::invalid("test.tree"))?;
        assert!(
            tree.nodes
                .iter()
                .any(|(_, n)| n.label() == Some("收合篩選") && n.is_expanded() == Some(true))
        );
        assert!(tree.nodes.iter().any(|(_, n)| n.label() == Some("南區")
            && n.role() == Role::Button
            && n.toggled()
                == Some(if pressed {
                    Toggled::True
                } else {
                    Toggled::False
                })));
        response.ok_or_else(|| BricksError::invalid("test.chip"))
    };
    let first = draw(vec![], false)?;
    first.request_focus();
    let next = draw(vec![], true)?;
    assert_eq!(first.id, next.id);
    assert!(next.has_focus());
    assert!(
        draw(
            vec![Event::Key {
                key: Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE
            }],
            true
        )?
        .clicked()
    );
    Ok(())
}

/// <summary>窄窗垂直排入三張卡，寬窗並排。收合後只保留匯出提醒，所有文字維持在內容邊界內。</summary>
#[test]
fn stat_cards_reflow_and_warning_survives_collapse() -> Result<(), BricksError> {
    use bricks_components::{RecordFacet, RecordFilters, apps::RecordsModel};
    let ctx = Context::default();
    ctx.enable_accesskit();
    let theme = ThemePublisher::new(&ThemeSpec::default())?;
    let mut model = RecordsModel::new(IdAllocator::new().next_id()?)?;
    model.select_current_page(true);
    model.apply_filters("", RecordFilters::default().with(RecordFacet::Harbor, true))?;
    for (width, expanded) in [(262., true), (370., true), (780., true), (262., false)] {
        let out = ctx.run(
            RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 650.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let view = BricksUi::new(theme.current(), Id::new("scope"), None);
                    view.show(ui, |ui| {
                        view.filter_details(ui, model.scope_counts(), expanded);
                    });
                });
            },
        );
        let tree = out
            .platform_output
            .accesskit_update
            .ok_or_else(|| BricksError::invalid("test.scope_tree"))?;
        let label = |text: &str| {
            tree.nodes
                .iter()
                .find(|(_, n)| n.value() == Some(text))
                .and_then(|(_, node)| node.bounds())
        };
        let alert = label("匯出包含未顯示的選取（3 筆）")
            .ok_or_else(|| BricksError::invalid("test.warning"))?;
        assert!(alert.x1 <= f64::from(width));
        if !expanded {
            assert!(label("符合條件").is_none());
            continue;
        }
        let mut prior = None;
        for text in ["符合條件", "可選印件", "結果內已選"] {
            let rect = label(text).ok_or_else(|| BricksError::invalid("test.card"))?;
            assert!(
                rect.x0 >= 0. && rect.x1 <= f64::from(width),
                "{width} {text} {rect:?}"
            );
            if let Some((x, y)) = prior {
                if width < 300. {
                    assert!(
                        rect.y0 > y && rect.x0 == x,
                        "{width} {text} {rect:?} prior {prior:?}"
                    );
                } else if width < 400. && text == "結果內已選" {
                    assert!(rect.x0 < x && rect.y0 > y);
                } else {
                    assert!(
                        rect.x0 > x && rect.y0 == y,
                        "{width} {text} {rect:?} prior {prior:?}"
                    );
                }
            }
            prior = Some((rect.x0, rect.y0));
            assert!(rect.y1 < alert.y0);
        }
    }
    Ok(())
}

/// <summary>CMB-19。由真實候選節點送入分幀手勢，重排、幾何改變、觸控取消、捲動或整窗失焦皆撤回按壓。</summary>
#[test]
fn candidate_press_belongs_to_one_row_and_geometry() -> Result<(), Box<dyn std::error::Error>> {
    use bricks_components::{ComboboxAction, ComboboxState, apps::STATIONS};
    let theme = ThemePublisher::new(&ThemeSpec::default())?;
    let styles = theme
        .current()
        .snapshot
        .root
        .styles(theme.current().appearance);
    let mut ids = IdAllocator::new();
    for case in 0..8 {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut state = ComboboxState::<String>::new(ids.next_id()?, 0)?;
        let mut rows = STATIONS;
        assert!(
            state
                .update(
                    state.stamp().propose(ComboboxAction::Input("北".into())),
                    &rows
                )
                .is_ok()
        );
        let draw =
            |state: &mut ComboboxState<String>, rows: &[_], events, focused: bool, shift: f32| {
                let mut proposal = None;
                let out = ctx.run(
                    RawInput {
                        events,
                        focused,
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(480., 560.),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            ui.add_space(shift);
                            let (field, p) =
                                bricks_egui::combobox(ui, styles, "取件站", "南站", state, rows);
                            if !ctx.input(|i| i.pointer.any_down()) && focused {
                                field.request_focus();
                            }
                            proposal = p;
                        });
                    },
                );
                if let Some(change) = proposal {
                    assert!(state.update(change, rows).is_ok());
                }
                out
            };
        for _ in 0..3 {
            draw(&mut state, &rows, vec![], true, 0.);
        }
        let tree = draw(&mut state, &rows, vec![], true, 0.)
            .platform_output
            .accesskit_update
            .ok_or("缺少節點")?;
        let rect = tree
            .nodes
            .iter()
            .find(|(_, n)| {
                n.role() == egui::accesskit::Role::ListBoxOption
                    && n.label() == Some("北站  河東區")
            })
            .and_then(|(_, n)| n.bounds())
            .ok_or("缺少候選座標")?;
        let pos = egui::pos2(
            (rect.x0 + rect.x1) as f32 / 2.,
            (rect.y0 + rect.y1) as f32 / 2.,
        );
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let touch = |phase, pos| Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(42),
            phase,
            pos,
            force: None,
        };
        draw(&mut state, &rows, vec![Event::PointerMoved(pos)], true, 0.);
        let mut down = vec![button(true)];
        if matches!(case, 3 | 4) {
            down.push(touch(egui::TouchPhase::Start, pos));
        }
        draw(&mut state, &rows, down, true, 0.);
        assert_eq!(state.confirmed_key(), Some(0));
        let mut shift = 0.;
        match case {
            1 => {
                rows.swap(1, 3);
            }
            2 => {
                shift = 5.;
            }
            3 => {
                draw(
                    &mut state,
                    &rows,
                    vec![touch(egui::TouchPhase::Cancel, pos)],
                    true,
                    0.,
                );
            }
            4 => {
                let moved = pos + egui::vec2(0., 32.);
                draw(
                    &mut state,
                    &rows,
                    vec![
                        touch(egui::TouchPhase::Move, moved),
                        Event::PointerMoved(moved),
                    ],
                    true,
                    0.,
                );
            }
            5 => {
                draw(
                    &mut state,
                    &rows,
                    vec![Event::WindowFocused(false)],
                    false,
                    0.,
                );
            }
            6 => {
                assert!(
                    state
                        .update(
                            state.stamp().propose(ComboboxAction::Input("北".into())),
                            &rows
                        )
                        .is_ok()
                );
            }
            7 => {
                draw(
                    &mut state,
                    &rows,
                    vec![Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0., -8.),
                        modifiers: Modifiers::NONE,
                    }],
                    true,
                    0.,
                );
            }
            _ => {}
        }
        draw(&mut state, &rows, vec![button(false)], true, shift);
        assert_eq!(
            state.confirmed_key(),
            Some(if case == 0 { 7 } else { 0 }),
            "手勢 {case}"
        );
    }
    Ok(())
}

/// <summary>CMB-21。反轉宿主背景，逐幀核對候選實際字色、底色、活動引用、縮放及雙向副標原文。</summary>
#[test]
fn popup_palette_and_accessible_target() -> Result<(), Box<dyn std::error::Error>> {
    use bricks_components::{ComboboxAction as Action, ComboboxState, apps::STATIONS};
    use egui::accesskit::Role;
    let mut theme = ThemePublisher::new(&ThemeSpec::default())?;
    let mut ids = IdAllocator::new();
    let mut rows = STATIONS;
    rows[3].secondary = "港區 · ميناء";
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        for forced in [false, true] {
            let ctx = Context::default();
            ctx.enable_accesskit();
            ctx.set_visuals(if mode == ThemeMode::Dark {
                egui::Visuals::light()
            } else {
                egui::Visuals::dark()
            });
            ctx.style_mut(|s| s.animation_time = 0.);
            let mut appearance = theme.current().appearance;
            appearance.mode = mode;
            appearance.forced_colors = forced;
            theme.publish_appearance(appearance)?;
            let styles = theme.current().snapshot.root.styles(appearance);
            let mut state = ComboboxState::<String>::new(ids.next_id()?, 0)?;
            for action in [Action::Input("北".into()), Action::Next, Action::Next] {
                assert!(state.update(state.stamp().propose(action), &rows).is_ok());
            }
            let draw = |model: &ComboboxState<String>| {
                let mut input = RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(380., 520.),
                    )),
                    ..Default::default()
                };
                if let Some(view) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
                    view.native_pixels_per_point = Some(if forced { 2. } else { 1.25 });
                }
                ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let before = ui.visuals().clone();
                        let (field, _) =
                            bricks_egui::combobox(ui, styles, "取件站", "南站", model, &rows);
                        field.request_focus();
                        assert_eq!(*ui.visuals(), before);
                    });
                })
            };
            for _ in 0..3 {
                draw(&state);
            }
            let frame = draw(&state);
            let tree = frame
                .platform_output
                .accesskit_update
                .as_ref()
                .ok_or("缺少節點")?;
            let mut checked = 0;
            for (index, shape) in frame.shapes.iter().enumerate() {
                let egui::Shape::Text(t) = &shape.shape else {
                    continue;
                };
                if !t.galley.text().starts_with("北站  ") {
                    continue;
                }
                let center = t.pos + t.galley.size() * 0.5;
                let bg = frame.shapes[..index]
                    .iter()
                    .rev()
                    .find_map(|prior| {
                        if let egui::Shape::Rect(r) = &prior.shape
                            && r.rect.contains(center)
                            && r.fill.is_opaque()
                        {
                            Some(r.fill)
                        } else {
                            None
                        }
                    })
                    .ok_or("候選底色缺失")?;
                let slot = t
                    .galley
                    .job
                    .sections
                    .first()
                    .ok_or("候選字形缺失")?
                    .format
                    .color;
                let fg = t
                    .override_text_color
                    .unwrap_or(if slot == egui::Color32::PLACEHOLDER {
                        t.fallback_color
                    } else {
                        slot
                    });
                let rgb = |v: egui::Color32| bricks_tokens::Color::rgb(v.r(), v.g(), v.b());
                let ratio = rgb(fg).contrast_ratio(rgb(bg)).ok_or("無法解析對比")?;
                assert!(
                    ratio >= 4.5,
                    "{mode:?} {} {fg:?} / {bg:?} = {ratio}",
                    t.galley.text()
                );
                let palette = styles.scope.palette(mode);
                let (foreground, background) = match t.galley.text() {
                    "北站  河東區" => (palette.text, palette.surface),
                    "北站  港區 · ميناء" => (palette.marked, palette.chosen),
                    _ => (palette.sub, palette.surface),
                };
                assert_eq!((rgb(fg), rgb(bg)), (foreground, background));
                assert_eq!(t.opacity_factor, 1.);
                checked += 1;
            }
            assert_eq!(checked, 3);
            let (_, field) = tree
                .nodes
                .iter()
                .find(|(_, n)| n.role() == Role::EditableComboBox)
                .ok_or("缺少欄位")?;
            let active = field.active_descendant().ok_or("缺少活動引用")?;
            let (_, row) = tree
                .nodes
                .iter()
                .find(|(id, _)| *id == active)
                .ok_or("懸空引用")?;
            assert_eq!(row.role(), Role::ListBoxOption);
            assert_eq!(row.label(), Some("北站  港區 · ميناء"));
            assert_eq!(row.is_selected(), Some(true));
            assert_eq!(field.controls().len(), 1);
            assert!(
                tree.nodes
                    .iter()
                    .any(|(id, n)| *id == field.controls()[0] && n.role() == Role::ListBox)
            );
            assert!(
                state
                    .update(state.stamp().propose(Action::Cancel), &rows)
                    .is_ok()
            );
            let closed = draw(&state)
                .platform_output
                .accesskit_update
                .ok_or("缺少收合節點")?;
            let (_, field) = closed
                .nodes
                .iter()
                .find(|(_, n)| n.role() == Role::EditableComboBox)
                .ok_or("收合後缺少欄位")?;
            assert!(field.active_descendant().is_none() && field.controls().is_empty());
            assert!(!closed.nodes.iter().any(|(id, _)| *id == active));
        }
    }
    Ok(())
}

/// <summary>模擬一次獨立按鍵，不把按鍵重複標記當作新的表單意圖。</summary>
fn popup_key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// <summary>CMB-20。父對話框內的跨區候選保留焦點，預編輯和首次退出不穿透父層。</summary>
#[test]
fn popup_in_modal_consumes_ime_and_escape() -> Result<(), Box<dyn std::error::Error>> {
    use bricks_components::{ComboboxState, apps::STATIONS};
    use egui::ImeEvent;
    let ctx = Context::default();
    ctx.enable_accesskit();
    let theme = ThemePublisher::new(&ThemeSpec::default())?;
    let styles = theme
        .current()
        .snapshot
        .root
        .styles(theme.current().appearance);
    let mut state = ComboboxState::<String>::new(IdAllocator::new().next_id()?, 0)?;
    let draw = |field: &mut ComboboxState<String>, events| {
        let mut outcome = None;
        let _ = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                let modal = egui::Modal::new(Id::new("search.parent")).show(ctx, |ui| {
                    ui.set_width(300.);
                    egui::ScrollArea::vertical()
                        .max_height(100.)
                        .show(ui, |ui| {
                            bricks_egui::combobox_editor(
                                ui,
                                styles,
                                "取件站",
                                "南站",
                                field,
                                &STATIONS,
                            )
                        })
                        .inner
                });
                let close = modal.should_close();
                let (response, edit, composing) = modal.inner;
                if let Some(change) = edit {
                    assert!(field.update(change, &STATIONS).is_ok());
                }
                let submit = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                assert!(!submit);
                outcome = Some((response, composing, close));
            },
        );
        outcome.ok_or("缺少對話框")
    };
    let (input, _, _) = draw(&mut state, vec![])?;
    input.request_focus();
    draw(&mut state, vec![])?;
    let (r, composing, close) = draw(
        &mut state,
        vec![
            Event::Ime(ImeEvent::Enabled),
            Event::Ime(ImeEvent::Preedit("bei".into())),
            popup_key(Key::Enter),
        ],
    )?;
    assert!(r.has_focus() && composing && !close);
    assert_eq!(state.query(), "");
    let (r, composing, close) = draw(
        &mut state,
        vec![
            Event::Ime(ImeEvent::Commit("北".into())),
            Event::Ime(ImeEvent::Disabled),
            popup_key(Key::Enter),
        ],
    )?;
    assert!(r.has_focus() && !composing && !close && state.expanded());
    assert_eq!(state.query(), "北");
    draw(&mut state, vec![])?;
    let (r, _, close) = draw(&mut state, vec![popup_key(Key::ArrowDown)])?;
    assert_eq!(state.active_key(), Some(7));
    assert_eq!(r.id, input.id);
    assert!(r.has_focus() && !close);
    let (r, _, close) = draw(&mut state, vec![popup_key(Key::Escape)])?;
    assert!(!close && r.has_focus() && !state.expanded());
    assert_eq!(state.confirmed_key(), Some(0));
    assert_eq!(state.query(), "");
    draw(&mut state, vec![])?;
    let (_, _, close) = draw(&mut state, vec![popup_key(Key::Escape)])?;
    assert!(close);
    Ok(())
}

/// <summary>CMB-22。重建原生頁取得新掛載，重複確認不穿透預設提交，舊提議和舊確認不跨頁。</summary>
#[test]
fn popup_page_remount_rejects_old_ack_and_default_submit() -> Result<(), Box<dyn std::error::Error>>
{
    use bricks_components::{
        ComboboxAction as Action, ComboboxCatalog, ControlledCombobox, EditError, apps::STATIONS,
    };
    use bricks_tokens::{CollectionId, RowIncarnation};
    let theme = ThemePublisher::new(&ThemeSpec::default())?;
    let styles = theme
        .current()
        .snapshot
        .root
        .styles(theme.current().appearance);
    let mut ids = IdAllocator::new();
    let epochs = [RowIncarnation::from_raw(1).ok_or("缺少列世代")?; 4];
    let catalog = ComboboxCatalog::new(
        CollectionId::from_raw(5).ok_or("缺少集合")?,
        &STATIONS,
        &epochs,
        &[0, 2, 1, 3],
    )
    .map_err(|_| "無效目錄")?;
    let ctx = Context::default();
    let mut old = ControlledCombobox::<String>::new(ids.next_id()?, catalog, catalog.identity(0))
        .map_err(|_| "缺少舊掛載")?;
    for action in [Action::Input("北".into()), Action::Next] {
        assert!(old.update(old.field().stamp().propose(action)).is_ok());
    }
    let draw = |model: &ControlledCombobox<'_, String>, events| {
        let mut result = None;
        let _ = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let (field, change) = bricks_egui::combobox(
                        ui,
                        styles,
                        "站點",
                        "南站",
                        model.field(),
                        model.rows(),
                    );
                    assert!(!ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)));
                    result = Some((field, change));
                });
            },
        );
        result.ok_or("未繪製欄位")
    };
    let (first, _) = draw(&old, vec![])?;
    first.request_focus();
    for _ in 0..3 {
        draw(&old, vec![])?;
    }
    let stamp = old.field().stamp();
    let (_, confirm) = draw(&old, vec![popup_key(Key::Enter)])?;
    let ticket = old
        .update(confirm.ok_or("無確認")?)
        .map_err(|_| "未收到選取")?
        .ok_or("無選取提議")?;
    assert!(old.freeze(true).is_err());
    let (_, repeat) = draw(&old, vec![popup_key(Key::Enter)])?;
    if let Some(input) = repeat {
        assert_eq!(old.update(input), Err(EditError::Invalid));
    }
    assert!(old.freeze(true).is_err());
    let mut fresh = ControlledCombobox::<String>::new(ids.next_id()?, catalog, old.value())
        .map_err(|_| "新掛載失敗")?;
    drop(old);
    let (next, replay) = draw(&fresh, vec![])?;
    assert!(replay.is_none() && !next.has_focus() && next.id != first.id);
    assert_eq!(
        fresh.update(stamp.propose(Action::Confirm)),
        Err(EditError::ForeignMount)
    );
    assert_eq!(fresh.accept(ticket), Err(EditError::Stale));
    assert_eq!(fresh.revision(), 0);
    assert_eq!(fresh.value(), catalog.identity(0));
    assert_eq!(fresh.field().query(), "");
    assert!(fresh.freeze(true).is_ok());
    Ok(())
}
