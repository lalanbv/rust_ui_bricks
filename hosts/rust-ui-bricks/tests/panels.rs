//! 共用彈層、樹狀資料和狀態提示的原生輸入回歸。
mod support;
use rust_ui_bricks::{
    egui::{Event, Key, pos2},
    prelude::*,
};
use support::{Result, Window};

/// <summary>MAN-25、MAN-P、MAN-Q、MAN-U。從公開表格的實際把手拖曳，核對是否交付、是否連動鄰欄。</summary>
#[test]
fn native_column_grip_obeys_scroll_and_cancellation() -> Result<()> {
    use rust_ui_bricks::egui::{PointerButton, vec2};
    let mut w = Window::new(Table::<2>::new(2), |table, ui| {
        ui.table_rows(
            &["目的地", "班次"],
            &[[Cell::text("海岸"), Cell::text("早班")]],
            table,
        );
    });
    let p = w.rect("調整欄寬 · 目的地")?.center();
    let [a, b] = w.state.column_widths();
    for event in [
        Event::WindowFocused(false),
        Event::PointerGone,
        Window::<Table<2>>::key(Key::Escape, true),
        Window::<Table<2>>::key(Key::Tab, true),
    ] {
        w.interrupted_drag(p, p + vec2(24., 0.), PointerButton::Primary, vec![event]);
        assert!(w.state.take_resize().is_none());
        assert_eq!(w.state.column_widths(), [a, b]);
    }
    w.interrupted_drag(p, p + vec2(24., 0.), PointerButton::Secondary, vec![]);
    assert_eq!(w.state.column_widths(), [a, b]);
    w.drag(p, p + vec2(24., 0.));
    assert_eq!(w.state.column_widths(), [a + 24, b - 24]);
    let event = w.state.take_resize().ok_or("缺少欄寬變更")?;
    assert_eq!(
        (event.key.0, event.old_px, event.new_px),
        (1, a as u32, a as u32 + 24)
    );
    assert!(w.state.take_resize().is_none());
    w.click("調整欄寬 · 目的地")?;
    w.press(Key::ArrowLeft);
    assert_eq!(w.state.column_widths(), [a + 16, b - 16]);
    w.width = 278.;
    let p = w.rect("調整欄寬 · 目的地")?.center();
    let [a, b] = w.state.column_widths();
    w.drag(p, p + vec2(20., 0.));
    assert_eq!(w.state.column_widths(), [a + 20, b]);
    Ok(())
}

/// <summary>MAN-28。取消和非主按鍵不能留下改動，窄窗直排返回後可以用鍵盤再次調整。</summary>
#[test]
fn interrupted_split_never_writes_back() -> Result<()> {
    use rust_ui_bricks::egui::{PointerButton, vec2};
    let mut w = Window::new(154, |width, ui| {
        ui.split_pane("可調整", width, 95, |index, col| {
            col.title(["路線", "摘要"][index])
        });
    });
    let p = w.rect("調整分欄")?.center();
    for event in [
        Event::WindowFocused(false),
        Event::PointerGone,
        Window::<i32>::key(Key::Escape, true),
        Window::<i32>::key(Key::Tab, true),
    ] {
        w.interrupted_drag(p, p + vec2(39., 0.), PointerButton::Primary, vec![event]);
        assert_eq!(w.state, 154);
    }
    w.interrupted_drag(p, p + vec2(39., 0.), PointerButton::Secondary, vec![]);
    assert_eq!(w.state, 154);
    w.width = 170.;
    w.frame(vec![]);
    w.width = 420.;
    w.click("調整分欄")?;
    w.press(Key::ArrowRight);
    assert_eq!(w.state, 162);
    Ok(())
}

/// <summary>MAN-31、MAN-32。真實桌面事件順序中的失焦、離開、取消和斜拖都不能翻頁。</summary>
#[test]
fn interrupted_carousel_stays_on_the_current_page() -> Result<()> {
    use rust_ui_bricks::{
        Cover, Slide,
        egui::{PointerButton, vec2},
    };
    let mut w = Window::new(0usize, |page, ui| {
        ui.carousel(
            &[
                Slide::new(Cover::Snow, "雪山", "清晨"),
                Slide::new(Cover::Sea, "海岸", "午後"),
                Slide::new(Cover::Valley, "山谷", "傍晚"),
            ],
            page,
        );
    });
    let p = w.rect("滑動輪播")?.center();
    for event in [
        Event::WindowFocused(false),
        Event::PointerGone,
        Window::<usize>::key(Key::Escape, true),
        Window::<usize>::key(Key::Tab, true),
    ] {
        w.interrupted_drag(p, p + vec2(-78., 0.), PointerButton::Primary, vec![event]);
        assert_eq!(w.state, 0);
    }
    w.interrupted_drag(p, p + vec2(-78., 0.), PointerButton::Secondary, vec![]);
    w.drag(p, p + vec2(-78., 99.));
    assert_eq!(w.state, 0);
    w.drag(p, p + vec2(-78., 0.));
    assert_eq!(w.state, 1);
    Ok(())
}

/// <summary>背景及退出不得誤刪，取消與確認都只觸發一次。</summary>
#[test]
fn explicit_decision() -> Result<()> {
    let mut w = Window::new(Vec::new(), |log, ui| {
        if let Some(mount) = MountId::from_raw(1)
            && let Some(value) = ui.alert_dialog(
                "移除",
                AlertDialogSpec {
                    mount,
                    scope: None,
                    title: "清除行程？",
                    description: "保留其他資料。",
                    confirm_label: "確認移除",
                    cancel_label: "保留",
                    destructive: true,
                },
            )
        {
            log.push(value);
        }
    });
    w.width = 320.;
    w.click("移除")?;
    w.rect("保留")?;
    w.drag(pos2(5., 5.), pos2(5., 5.));
    w.press(Key::Escape);
    assert!(w.state.is_empty());
    w.click("保留")?;
    assert_eq!(w.state, [false]);
    w.press(Key::Enter);
    w.click("確認移除")?;
    assert_eq!(w.state, [false, true]);
    Ok(())
}
/// <summary>一般對話框、抽屜及動作清單採相同鍵盤取消與觸發器焦點回復。</summary>
#[test]
fn modal_dismiss_and_return() -> Result<()> {
    let mut w = Window::new(Vec::new(), |log, ui| {
        if let Some(x) = ui.dialog(1, "開窗", "行程", |f| f.button("套用").then_some(8)) {
            log.push(x);
        }
        if let Some(x) = ui.drawer(2, "側欄", "明細", |f| f.button("儲存").then_some(9)) {
            log.push(x);
        }
        if let Some(x) = ui.action_sheet(3, "選擇", "分享", &["旅客", "工作區"]) {
            log.push(x);
        }
    });
    for (trigger, action) in [("開窗", "套用"), ("側欄", "儲存"), ("選擇", "工作區")] {
        w.click(trigger)?;
        w.rect(action)?;
        w.press(Key::Escape);
        assert!(w.rect(action).is_err());
        w.press(Key::Enter);
        w.click(action)?;
    }
    assert_eq!(w.state, [8, 9, 1]);
    Ok(())
}
/// <summary>OVL-08。雙層對話框逐層退出與復焦，內層選擇只改草稿，外層確認才提交。</summary>
#[test]
fn nested_dialog_restores_one_trigger_per_escape() -> Result<()> {
    let mut w = Window::new((false, Vec::new(), 0u8), |state, ui| {
        if ui.button("背景操作") {
            state.2 += 1;
        }
        if let Some(saved) = ui.dialog("edit", "編輯名稱", "重新命名", |outer| {
            if outer
                .dialog("pick", "挑選建議名稱", "建議名稱", |inner| {
                    inner.button("雪山日出").then_some(())
                })
                .is_some()
            {
                state.0 = true;
            }
            outer.button("套用名稱").then_some(state.0)
        }) {
            state.1.push(saved);
        }
    });
    w.click("編輯名稱")?;
    // 保留外層關閉的精確節點識別。內層也有同名按鈕，僅檢查標題或滑鼠座標無法分辨兩筆請求。
    let outer_close = w
        .frame(vec![])
        .platform_output
        .accesskit_update
        .ok_or("外層輔助樹")?
        .nodes
        .into_iter()
        .find(|(_, node)| node.label() == Some("關閉"))
        .ok_or("外層關閉")?
        .0;
    w.click("挑選建議名稱")?;
    w.rect("雪山日出")?;
    use rust_ui_bricks::egui::accesskit::{Action, ActionRequest, Role};
    let request = |target, action| {
        Event::AccessKitActionRequest(ActionRequest {
            action,
            target,
            data: None,
        })
    };
    let tree = w
        .frame(vec![])
        .platform_output
        .accesskit_update
        .ok_or("內層輔助樹")?;
    let node = |label| {
        tree.nodes
            .iter()
            .find(|(_, n)| n.label() == Some(label))
            .ok_or("對話框缺少節點")
    };
    let background = node("背景操作")?.0;
    let save = node("套用名稱")?.0;
    let sunrise = node("雪山日出")?.0;
    let (_, dialog) = node("建議名稱")?;
    assert_eq!(dialog.role(), Role::Dialog);
    assert!(dialog.is_modal() && !dialog.is_hidden() && !dialog.children().is_empty());
    for label in ["背景操作", "套用名稱", "重新命名"] {
        assert!(node(label)?.1.is_hidden(), "{label} 未遮蔽");
    }
    assert!(!node("雪山日出")?.1.is_hidden());
    w.frame(vec![request(outer_close, Action::Click)]);
    w.rect("雪山日出")?;
    let blocked = w.frame(vec![
        request(background, Action::Click),
        request(save, Action::Click),
        request(outer_close, Action::Focus),
    ]);
    assert_ne!(
        blocked
            .platform_output
            .accesskit_update
            .ok_or("遮罩焦點")?
            .focus,
        outer_close
    );
    w.rect("雪山日出")?;
    assert_eq!(w.state, (false, vec![], 0));
    w.click("背景操作")?;
    assert_eq!(w.state, (false, vec![], 0));
    assert!(w.rect("雪山日出").is_err());
    w.rect("套用名稱")?;
    w.click("挑選建議名稱")?;
    w.press(Key::Escape);
    assert!(w.rect("雪山日出").is_err());
    w.rect("套用名稱")?;
    w.press(Key::Enter);
    w.rect("雪山日出")?;
    w.press(Key::Escape);
    w.press(Key::Escape);
    assert!(w.rect("套用名稱").is_err());
    assert_eq!(w.state, (false, vec![], 0));
    w.press(Key::Enter);
    w.rect("套用名稱")?;
    w.click("挑選建議名稱")?;
    w.click("雪山日出")?;
    assert_eq!(w.state, (true, vec![], 0));
    w.rect("套用名稱")?;
    w.click("套用名稱")?;
    assert_eq!(w.state, (true, vec![true], 0));
    // 有效的內層操作仍須交付。移除最後一層後，背景也能收到新的要求。
    w.click("編輯名稱")?;
    w.click("挑選建議名稱")?;
    w.frame(vec![request(sunrise, Action::Click)]);
    w.rect("套用名稱")?;
    assert!(w.rect("雪山日出").is_err());
    w.frame(vec![request(save, Action::Click)]);
    assert!(w.rect("套用名稱").is_err());
    w.frame(vec![request(background, Action::Click)]);
    assert_eq!(w.state, (true, vec![true, true], 1));
    Ok(())
}
/// <summary>OVL-12、OVL-14。元件離開一個完整繪製回合再以同鍵返回，不應自己開窗。</summary>
#[test]
fn remounted_sources_start_closed() -> Result<()> {
    for trigger in ["對話入口", "抽屜入口", "動作入口", "泡泡入口", "選單入口"]
    {
        let mut w = Window::new(true, |mounted, ui| {
            if *mounted {
                ui.dialog(1, "對話入口", "編輯", |f| {
                    f.button("對話操作").then_some(())
                });
                ui.drawer(2, "抽屜入口", "明細", |f| {
                    f.button("抽屜操作").then_some(())
                });
                ui.action_sheet(3, "動作入口", "操作", &["動作操作"]);
                ui.popover(4, "泡泡入口", |f| f.button("泡泡操作").then_some(()));
                ui.menu(
                    5,
                    "選單入口",
                    &[MenuItemSpec {
                        id: 1,
                        label: "選單操作",
                        disabled: false,
                        separator: false,
                        has_submenu: false,
                    }],
                );
            }
        });
        let action = trigger.replace("入口", "操作");
        w.click(trigger)?;
        w.rect(&action)?;
        w.state = false;
        w.frame(vec![]);
        w.state = true;
        assert!(w.rect(&action).is_err(), "{trigger} 重掛時重開");
        w.click(trigger)?;
        w.rect(&action)?;
    }
    Ok(())
}

/// <summary>OVL-12。離開的懸停來源不累計等待時間，重新進入需要完整等候。</summary>
#[test]
fn remounted_hover_cannot_complete_an_old_deadline() -> Result<()> {
    let mut w = Window::new((true, false), |state, ui| {
        if state.0
            && let (Some(mount), Some(anchor)) = (MountId::from_raw(1), MountId::from_raw(2))
        {
            state.1 = ui.hover_card(
                "預覽",
                HoverCardSpec {
                    mount,
                    anchor,
                    title: "目的地",
                    open: false,
                    open_delay_ms: 200,
                    close_delay_ms: 100,
                },
                |card| card.label("內容"),
            );
        }
    });
    let pos = w.rect("預覽")?.center();
    w.frame(vec![Event::PointerMoved(pos)]);
    w.frame(vec![]);
    w.state.0 = false;
    w.frame(vec![]);
    w.time += 1.;
    w.state.0 = true;
    w.frame(vec![Event::PointerMoved(pos)]);
    w.frame(vec![]);
    assert!(!w.state.1);
    w.time += 0.21;
    w.frame(vec![]);
    assert!(w.state.1);
    w.state.0 = false;
    w.frame(vec![Event::PointerGone]);
    w.state.0 = true;
    w.frame(vec![]);
    assert!(!w.state.1, "新來源不應繼承上次的關閉延遲");
    Ok(())
}

/// <summary>OVL-31。同一來源鍵由對話框改為抽屜時，新的類型不應取得舊開啟狀態。</summary>
#[test]
fn changing_modal_kind_does_not_transfer_an_open_layer() -> Result<()> {
    let mut w = Window::new(false, |drawer, ui| {
        if *drawer {
            ui.drawer("detail", "詳細", "行程", |f| {
                f.button("修改").then_some(())
            });
        } else {
            ui.dialog("detail", "詳細", "摘要", |f| {
                f.button("查看").then_some(())
            });
        }
    });
    w.click("詳細")?;
    w.rect("查看")?;
    w.state = true;
    assert!(w.rect("修改").is_err());
    w.click("詳細")?;
    w.rect("修改")?;
    Ok(())
}

/// <summary>OVL-12。父層卸載後即使同鍵重掛，內層也需重新明確開啟。</summary>
#[test]
fn removed_parent_disposes_the_entire_dialog_chain() -> Result<()> {
    let mut w = Window::new(true, |mounted, ui| {
        if *mounted {
            ui.dialog(1, "開啟行程", "旅程", |outer| {
                outer.dialog(1, "行程詳細", "日期", |inner| {
                    inner.button("選擇日期").then_some(())
                })
            });
        }
    });
    w.click("開啟行程")?;
    w.click("行程詳細")?;
    w.rect("選擇日期")?;
    w.state = false;
    w.frame(vec![]);
    w.state = true;
    assert!(w.rect("行程詳細").is_err());
    w.click("開啟行程")?;
    w.rect("行程詳細")?;
    assert!(w.rect("選擇日期").is_err());
    Ok(())
}
/// <summary>選單跳過停用與分隔，確認鍵、首字查詢及再次開啟不得重播命令。</summary>
#[test]
fn command_navigation() -> Result<()> {
    let mut w = Window::new(Vec::new(), |log, ui| {
        let items =
            [(1, "建立"), (2, "停用"), (3, ""), (4, "備份"), (5, "搜尋")].map(|(id, label)| {
                MenuItemSpec {
                    id,
                    label,
                    disabled: id == 2,
                    separator: id == 3,
                    has_submenu: false,
                }
            });
        if let Some(id) = ui.menu("menu", "操作", &items) {
            log.push(id);
        }
    });
    w.click("操作")?;
    w.click("停用")?;
    assert!(w.state.is_empty());
    w.press(Key::ArrowDown);
    w.press(Key::Enter);
    assert_eq!(w.state, [4]);
    w.click("操作")?;
    w.rect("建立")?;
    w.frame(vec![Event::Text("搜".into())]);
    w.press(Key::Enter);
    assert_eq!(w.state, [4, 5]);
    Ok(())
}
/// <summary>樹狀鍵盤展收、子孫連動與停用保護。整批資料替換時穩定鍵不沿用舊索引。</summary>
#[test]
fn tree_focus_and_cascade() -> Result<()> {
    let mut t = TreeEngine::<6>::new(false);
    for (id, parent, off) in [
        (1, None, false),
        (2, Some(0), false),
        (3, Some(0), true),
        (4, Some(0), false),
        (5, None, false),
    ] {
        t.push_node(id, parent, off, false).map_err(|e| e.code)?;
    }
    let mut w = Window::new(t.clone(), |tree, ui| {
        ui.tree("city", tree, true, |id| {
            ["國內", "南站", "西站", "北站", "海外"][id as usize - 1]
        });
    });
    w.click("國內")?;
    w.press(Key::ArrowRight);
    w.press(Key::ArrowDown);
    w.press(Key::ArrowDown);
    assert_eq!(w.state.active_index(), Some(3));
    w.press(Key::Space);
    assert_eq!(
        w.state.node(0).ok_or("父")?.checked,
        TreeCheckState::Indeterminate
    );
    w.click("西站")?;
    assert_eq!(
        w.state.node(2).ok_or("停用")?.checked,
        TreeCheckState::Unchecked
    );
    w.click("南站")?;
    w.press(Key::ArrowLeft);
    w.press(Key::ArrowLeft);
    assert!(w.rect("南站").is_err());
    assert_eq!(w.state.focus_node(2), None);
    let mut c = Window::new(
        (t.clone(), vec![1, 2], None),
        |(tree, path, selected), ui| {
            if let Some(key) = ui.cascader("a", tree, path, |id| {
                ["國內", "南站", "西站", "北站", "海外"][id as usize - 1]
            }) {
                *selected = Some(key);
            }
        },
    );
    c.click("北站")?;
    assert_eq!(c.state.2, Some(4));
    let mut reordered = TreeEngine::new(false);
    reordered
        .push_node(5, None, false, false)
        .map_err(|e| e.code)?;
    reordered
        .push_node(1, None, false, false)
        .map_err(|e| e.code)?;
    reordered
        .push_node(4, Some(1), false, false)
        .map_err(|e| e.code)?;
    c.state.0 = reordered;
    c.frame(vec![]);
    assert_eq!(c.state.1, [1, 4]);
    c.state.0 = t;
    c.state.1 = vec![1, 3];
    c.frame(vec![]);
    assert_eq!(c.state.1, [1]);
    Ok(())
}
/// <summary>延遲預覽出現後不取得鍵盤焦點，離開後等待關閉延遲。</summary>
#[test]
fn hover_delay() -> Result<()> {
    let mut w = Window::new(false, |open, ui| {
        if let (Some(mount), Some(anchor)) = (MountId::from_raw(1), MountId::from_raw(2)) {
            *open = ui.hover_card(
                "預覽",
                HoverCardSpec {
                    mount,
                    anchor,
                    title: "旅客",
                    open: false,
                    open_delay_ms: 200,
                    close_delay_ms: 150,
                },
                |u| u.label("內容"),
            );
        }
    });
    let pos = w.rect("預覽")?.center();
    w.frame(vec![Event::PointerMoved(pos)]);
    assert!(!w.state);
    w.time += 0.25;
    w.frame(vec![]);
    assert!(w.state && w.ctx.memory(|m| m.focused().is_none()));
    w.frame(vec![Event::PointerMoved(pos2(3., 3.))]);
    assert!(w.state);
    w.time += 0.2;
    w.frame(vec![]);
    assert!(!w.state);
    Ok(())
}
/// <summary>訊息關閉、結果主按鈕與不可關閉提示各自獨立。</summary>
#[test]
fn feedback_actions() -> Result<()> {
    let mut w = Window::new((false, false), |s, ui| {
        if !s.0 {
            s.0 = ui.callout(CalloutSpec {
                tone: SemanticTone::Warning,
                title: "提醒",
                body: "航班時間異動",
                dismissible: true,
            });
        }
        s.1 |= ui.result(ResultSpec {
            title: "已確認",
            subtitle: "資料已更新",
            primary_action: Some("繼續"),
            tone: SemanticTone::Success,
        });
    });
    w.click("關閉 提醒")?;
    assert_eq!(w.state, (true, false));
    w.click("繼續")?;
    assert_eq!(w.state, (true, true));
    Ok(())
}

/// <summary>移動後保留窄窗偏好，雙欄批次轉移略過停用項。</summary>
#[test]
fn split_and_transfer() -> Result<()> {
    let mut t = TransferEngine::<3>::new();
    for i in 1..=3 {
        t.add_item(i, TransferPane::Source, i == 2)
            .map_err(|e| e.code)?;
    }
    let mut w = Window::new((125, t), |(width, t), ui| {
        ui.split_pane("pane", width, 94, |index, col| {
            col.title(["第一欄", "第二欄"][index])
        });
        ui.transfer("stations", t, ["可用", "已加入"], |id| {
            ["北站", "南站", "西站"][id as usize - 1]
        });
    });
    let p = w.rect("調整分欄")?.center();
    w.drag(p, p + rust_ui_bricks::egui::vec2(50., 0.));
    let new = w.state.0;
    assert!((173..=177).contains(&new));
    w.width = 303.;
    w.click("可用 · 全選")?;
    assert_eq!(
        w.state.1.item_state(1),
        Some((TransferPane::Source, true, false))
    );
    w.click("加入")?;
    assert_eq!(w.state.0, new);
    assert_eq!(w.state.1.count_in(TransferPane::Target), 2);
    assert_eq!(
        w.state.1.item_state(2),
        Some((TransferPane::Source, false, true))
    );
    Ok(())
}
/// <summary>左右展開互斥，下拉門檻及單一在途請求守衛。</summary>
#[test]
fn pointer_gestures() -> Result<()> {
    let mut rows = SwipeCellEngine::<2>::new(72, 30);
    for i in 1..=2 {
        rows.register_row(i).map_err(|e| e.code)?;
    }
    let mut w = Window::new(
        (rows, PullRefreshEngine::new(44, 160), 0, None),
        |(rows, pull, calls, action), ui| {
            if let Some(req) = RequestId::from_raw(10)
                && ui.pull_refresh("recent", pull, true, req)
            {
                *calls += 1;
            }
            for (id, title) in [(1, "航班"), (2, "住宿")] {
                if let Some(side) = ui.swipe_cell(rows, id, title, ["收藏", "刪除"]) {
                    *action = Some((id, side));
                }
            }
        },
    );
    let p = w.rect("下拉或點擊更新")?.center();
    w.drag(p, p + rust_ui_bricks::egui::vec2(0., 20.));
    assert_eq!(w.state.2, 0);
    w.drag(p, p + rust_ui_bricks::egui::vec2(0., 120.));
    assert_eq!(w.state.2, 1);
    w.click("正在更新")?;
    assert_eq!(w.state.2, 1);
    let p = w.rect("航班")?.center();
    w.drag(p, p + rust_ui_bricks::egui::vec2(-95., 0.));
    w.rect("刪除")?;
    let p = w.rect("住宿")?.center();
    w.drag(p, p + rust_ui_bricks::egui::vec2(95., 0.));
    assert!(w.rect("刪除").is_err());
    w.click("收藏")?;
    assert_eq!(w.state.3, Some((2, SwipeSide::LeftOpen)));
    Ok(())
}
/// <summary>只有抵達可見頁尾才請求資料，模擬失敗、手動重試、版次刷新及遲到回應。</summary>
#[test]
fn page_boundary() -> Result<()> {
    let mut w = Window::new(
        (InfiniteScrollEngine::new(), 1, 1, true),
        |(pager, version, id, long), ui| {
            ui.scroll_area("log", 170., |list| {
                if *long {
                    for _ in 0..20 {
                        list.label("行程");
                    }
                }
                if let (Some(req), Some(rev)) = (
                    RequestId::from_raw(*id),
                    CollectionRevision::from_raw(*version),
                ) && list.infinite_scroll(pager, req, rev)
                {
                    *id += 1;
                }
            });
        },
    );
    assert_eq!(w.state.2, 1);
    w.state.3 = false;
    w.frame(vec![]);
    w.frame(vec![]);
    assert_eq!(w.state.2, 2);
    assert!(
        w.state
            .0
            .complete_failure(RequestId::from_raw(1).ok_or("編號")?, "offline")
    );
    w.click("重新載入")?;
    assert_eq!(w.state.2, 3);
    w.state.1 = 2;
    w.frame(vec![]);
    assert_eq!(w.state.2, 4);
    assert!(!w.state.0.complete_success(
        RequestId::from_raw(2).ok_or("編號")?,
        CollectionRevision::from_raw(1).ok_or("版次")?,
        false
    ));
    Ok(())
}

/// <summary>快捷鍵不得攔截文字輸入，不可啟動冷卻項或重複發動。</summary>
#[test]
fn shortcuts_respect_input() -> Result<()> {
    let mut w = Window::new((String::new(), Vec::new()), |(name, events), ui| {
        ui.input("name", "名字", name);
        if let Some(mount) = MountId::from_raw(100)
            && let Some(i) = ui.skill_hotbar(SkillHotbarSpec {
                mount,
                labels: &["偵查", "攀登", "滑翔"],
                active_slot: None,
                cooldown_mask: 2,
            })
        {
            events.push(i);
        }
    });
    w.press(Key::Num1);
    w.press(Key::Num2);
    w.press(Key::Num3);
    assert_eq!(w.state.1, [0, 2]);
    w.click("名字")?;
    w.press(Key::Num1);
    w.frame(vec![Event::Text("1".into())]);
    assert_eq!(w.state.0, "1");
    assert_eq!(w.state.1, [0, 2]);
    Ok(())
}
/// <summary>兩個色盤共用相同色票名稱，變更任一端只會更新該端。切換紋理後保持精確色值。</summary>
#[test]
fn background_palette_scope() -> Result<()> {
    let mut w = Window::new(
        BackgroundSpec::LinearGradient {
            start: Color::BLACK,
            end: Color::WHITE,
            angle_deg: 15,
        },
        |bg, ui| {
            ui.background_editor("main", bg);
        },
    );
    w.click("底色 · 冰川")?;
    w.click("第二色 · 松林")?;
    assert_eq!(
        w.state,
        BackgroundSpec::LinearGradient {
            start: Color::hex(0x225ce3),
            end: Color::hex(0x13745f),
            angle_deg: 15
        }
    );
    w.click("紋理")?;
    w.click("花瓣")?;
    assert!(
        matches!(w.state,BackgroundSpec::Pattern{kind:PatternKind::SakuraPetals,base,ink,..}if base==Color::hex(0x225ce3)&&ink==Color::hex(0x13745f))
    );
    Ok(())
}
/// <summary>調整確認彈層內的開關，只有完成才會交付結果。按外側只隱藏彈層。</summary>
#[test]
fn popover_commit() -> Result<()> {
    let mut w = Window::new((false, None), |(draft, value), ui| {
        if let Some(v) = ui.popover("sharing", "偏好", |panel| {
            panel.switch("含旅店", draft);
            panel.button("套用設定").then_some(*draft)
        }) {
            *value = Some(v);
        }
    });
    w.click("偏好")?;
    w.click("含旅店")?;
    assert_eq!(w.state, (true, None));
    w.drag(pos2(5., 5.), pos2(5., 5.));
    assert!(w.rect("套用設定").is_err());
    w.click("偏好")?;
    w.click("套用設定")?;
    assert_eq!(w.state, (true, Some(true)));
    Ok(())
}
/// <summary>線性步驟無法跳過待完成項。完成後可藉由路徑返回。</summary>
#[test]
fn step_guard() -> Result<()> {
    let mut w = Window::new(
        StepperEngine::new(3, true).map_err(|e| e.code)?,
        |model, ui| {
            let labels = ["訂票", "旅客", "確認"];
            if let Some(index) = ui.breadcrumb(BreadcrumbSpec {
                items: &labels[..=usize::from(model.active_step())],
            }) {
                let _ = model.goto(index as u8);
            }
            ui.steps("order", &labels, model);
            if ui.button("下一步") {
                let _ = model.complete_and_next();
            }
        },
    );
    w.click("03  確認")?;
    assert_eq!(w.state.active_step(), 0);
    w.click("下一步")?;
    assert_eq!(w.state.active_step(), 1);
    w.click("訂票")?;
    assert_eq!(w.state.active_step(), 0);
    Ok(())
}

/// <summary>原生提示的觸發節點在鍵盤聚焦前就能取得完整說明。空值不開啟且不攔截按鍵。</summary>
#[test]
fn tooltip_focus_description_and_blank_content() -> Result<()> {
    let mut w = Window::new((false, false), |state, ui| {
        let text = if state.1 {
            "  "
        } else {
            "按下後重新整理"
        };
        state.0 = ui.help("資料說明", text, Placement::BottomCenter).is_some();
    });
    let tree = w
        .frame(vec![])
        .platform_output
        .accesskit_update
        .ok_or("缺少節點")?;
    let trigger = tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("資料說明"))
        .ok_or("缺少觸發")?;
    assert_eq!(trigger.1.description(), Some("按下後重新整理"));
    w.press(Key::Tab);
    assert!(w.state.0);
    w.state.1 = true;
    w.frame(vec![]);
    assert!(!w.state.0);
    w.state.1 = false;
    w.frame(vec![]);
    assert!(w.state.0);
    w.press(Key::Escape);
    assert!(!w.state.0);
    Ok(())
}

/// <summary>跨幀組字保留選單。候選確認不產生命令，下一次跳位離開後按鍵不重播。</summary>
#[test]
fn menu_ime_and_tab_preserve_single_delivery() -> Result<()> {
    use rust_ui_bricks::egui::ImeEvent;
    let mut w = Window::new(Vec::new(), |log, ui| {
        let items = [MenuItemSpec {
            id: 7,
            label: "下載",
            disabled: false,
            separator: false,
            has_submenu: false,
        }];
        if let Some(action) = ui.menu(7, "工具", &items) {
            log.push(action);
        }
    });
    w.click("工具")?;
    w.rect("下載")?;
    w.frame(vec![Event::Ime(ImeEvent::Preedit("ㄓ".into()))]);
    w.press(Key::Escape);
    w.rect("下載")?;
    w.frame(vec![
        Event::Ime(ImeEvent::Commit("中".into())),
        Window::<Vec<u64>>::key(Key::Enter, true),
    ]);
    w.frame(vec![Window::<Vec<u64>>::key(Key::Enter, false)]);
    w.rect("下載")?;
    assert!(w.state.is_empty());
    w.press(Key::Tab);
    assert!(w.rect("下載").is_err());
    assert!(w.state.is_empty());
    w.click("工具")?;
    w.rect("下載")?;
    w.press(Key::Enter);
    assert_eq!(w.state, [7]);
    Ok(())
}

/// <summary>同一個發布同時提供對比、文字倍率及閱讀方向，保留表面與控制項一致的來源。</summary>
#[cfg(feature = "settings")]
fn accessible_palette(rtl: bool) -> Result<Palette> {
    use rust_ui_bricks::{
        theme::{ThemePublisher, ThemeSpec},
        tokens::Direction,
    };
    let spec = ThemeSpec::default();
    let mut publisher = ThemePublisher::new(&spec)?;
    let mut env = publisher.current().appearance;
    env.high_contrast = true;
    env.reduced_motion = true;
    env.scale_percent = 200;
    env.direction = if rtl { Direction::Rtl } else { Direction::Ltr };
    let candidate = publisher.prepare_with_appearance(&spec, env)?;
    publisher.commit_prepared(candidate)?;
    Ok(Palette::published(publisher.current(), None)?)
}

/// <summary>同頁的減少動效區直接顯示目標值，不應改寫呼叫端設定或停止其他區域的時間軸。</summary>
#[cfg(feature = "settings")]
#[test]
fn published_motion_is_scoped() -> Result<()> {
    use rust_ui_bricks::egui::{self, Shape};
    use std::time::Duration;
    let quiet = accessible_palette(false)?;
    let normal = Theme::Frost.palette();
    let ctx = egui::Context::default();
    let mut value = AnimatedNumber::new(0, 0);
    let mut sibling = AnimatedNumber::new(0, 0);
    let system = cfg!(target_os = "macos") && svg::reduced_motion();
    let mut frame = |time, target, palette, preview: bool, other: bool| {
        let raw = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let output = ctx.run(raw, |ctx| {
            show_styled(ctx, palette, &mut preview.then_some(Theme::Plum), |root| {
                root.styled(normal, |child| {
                    child.number_flow(&mut value, target, "", "");
                    child.skeleton(SkeletonSpec {
                        loading: true,
                        reduced_motion: false,
                    });
                });
            });
            if other {
                egui::Area::new(egui::Id::new("同窗一般區")).show(ctx, |ui| {
                    let mut theme = Theme::Frost;
                    let mut page = View::new(ui, &mut theme);
                    page.styled(quiet, |p| {
                        p.skeleton(SkeletonSpec {
                            loading: true,
                            reduced_motion: false,
                        });
                    });
                    page.number_flow(&mut sibling, target, "", "");
                });
            }
        });
        assert!(!value.reduced_motion && !sibling.reduced_motion);
        let bars: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) if r.rect.height() == 13. => Some(r.fill),
                _ => None,
            })
            .collect();
        let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        (value.displayed(), sibling.displayed(), bars, delay)
    };
    frame(0., 0, normal, false, true);
    frame(0.01, 100, normal, false, true);
    let (first, second, _, _) = frame(0.11, 100, quiet, false, true);
    assert_eq!(first, 100, "發布減少動效後仍在播放數字");
    if !system {
        assert!((1..100).contains(&second), "相鄰區的動畫被停止");
    }
    let (next, _, _, _) = frame(0.18, 500, quiet, true, false);
    assert_eq!(next, 500, "預覽配色時遺失動效偏好");
    let (_, _, earlier, _) = frame(0.25, 500, quiet, false, false);
    let (_, _, later, delay) = frame(0.61, 500, quiet, false, false);
    assert_eq!(earlier.len(), 3);
    assert_eq!(earlier, later, "減少動效時骨架顏色仍在變化");
    assert!(delay > Duration::from_millis(40), "靜止骨架仍在排程");
    let (again, _, _, _) = frame(0.63, 700, normal, false, false);
    assert_eq!(again, if system { 700 } else { 500 });
    Ok(())
}

/// <summary>受限區的原稿與匯入圖形只顯示靜止影格，保留手動定位，不改寫同窗播放器。</summary>
#[cfg(feature = "settings")]
#[test]
fn scoped_vectors_do_not_drive_the_window_clock() -> Result<()> {
    use rust_ui_bricks::egui::{self, Shape, vec2};
    use std::time::Duration;
    let quiet = accessible_palette(false)?;
    let ctx = egui::Context::default();
    let mut preview = VectorPreview::default();
    preview.select_logo(&ctx, BrandLogo::Mark)?;
    let image = preview.image.as_ref().ok_or("缺少圖層")?;
    let draw = |time| {
        let mut raw = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        raw.viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .focused = Some(true);
        let output = ctx.run(raw, |ctx| {
            show(ctx, &mut Theme::Frost, |ui| {
                ui.styled(quiet, |p| {
                    brand_mark(false).show(p.native(), vec2(80., 80.), "內嵌");
                    image.show(p.native(), vec2(80., 80.), "執行期");
                });
            });
        });
        let meshes: Vec<_> = output
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                Shape::Mesh(m) => Some(m),
                _ => None,
            })
            .collect();
        (
            meshes,
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay,
        )
    };
    svg::seek(&ctx, Duration::ZERO);
    draw(0.);
    let (start, _) = draw(0.01);
    assert!(start.len() >= 2);
    let manual = Duration::from_millis(1600);
    svg::seek(&ctx, manual);
    let (selected, _) = draw(0.02);
    assert_ne!(start, selected, "手動定位應能顯示指定影格");
    svg::set_paused(&ctx, false);
    draw(0.03);
    draw(0.04);
    let (still, delay) = draw(0.2);
    assert_eq!(svg::position(&ctx), manual, "受限區推進或清除了視窗時鐘");
    assert!(!svg::paused(&ctx));
    assert!(still == start, "受限區沒有回到靜止影格");
    assert!(delay > Duration::from_millis(33), "受限區仍要求播放");
    Ok(())
}

/// <summary>換色後的對話框雖然另建圖層，仍應收到來源要求。原視窗不應被設為永久靜止。</summary>
#[cfg(feature = "settings")]
#[test]
fn scoped_dialog_inherits_motion() -> Result<()> {
    let quiet = accessible_palette(false)?;
    let mut w = Window::new(
        (quiet, AnimatedNumber::new(0, 0)),
        |(palette, value), ui| {
            ui.styled(*palette, |outside| {
                outside.styled(Theme::Plum.palette(), |inside| {
                    inside.dialog("motion", "檢查報價", "報價", |dialog| {
                        dialog.number_flow(value, 500, "", "");
                        None::<()>
                    });
                });
            });
        },
    );
    w.click("檢查報價")?;
    assert_eq!(w.state.1.displayed(), 500, "另建圖層時遺失來源偏好");
    w.press(Key::Escape);
    assert!(w.ctx.style().animation_time > 0.);
    Ok(())
}

/// <summary>只依賴原生套件。切換預覽區不會切換視窗的播放意圖，按下暫停後仍能定位。</summary>
#[test]
fn scoped_preview_preserves_manual_pause() -> Result<()> {
    let mut w = Window::new(
        (false, VectorPreview::default()),
        |(reduce, preview), ui| {
            ui.switch("此區減少動效", reduce);
            ui.native().spacing_mut().item_spacing.x = 13.;
            ui.with_reduced_motion(*reduce, |panel| {
                panel.with_reduced_motion(false, |nested| {
                    assert_eq!(nested.native().spacing().item_spacing.x, 13.);
                    assert!(!*reduce || nested.reduced_motion());
                    preview.show(nested);
                });
            });
        },
    );
    svg::set_paused(&w.ctx, false);
    w.click("此區減少動效")?;
    assert!(w.state.0 && !svg::paused(&w.ctx));
    let label = "暫停此視窗的向量動畫以定位";
    w.click(label)?;
    assert!(svg::paused(&w.ctx));
    w.rect("播放時間（毫秒）")?;
    w.click("此區減少動效")?;
    assert!(!w.state.0 && svg::paused(&w.ctx));
    if !Theme::Frost.palette().reduced_motion() {
        w.rect("播放標誌動畫")?;
    }
    Ok(())
}

/// <summary>TH-33。雙倍字級與高對比下，勾選、危險、停用和鍵盤焦點不競爭同一塊文字空間。</summary>
#[cfg(feature = "settings")]
#[test]
fn decorated_menu_separates_state_icons_and_commands() -> Result<()> {
    use rust_ui_bricks::egui::{Rect, Shape};
    for rtl in [false, true] {
        let t = accessible_palette(rtl)?;
        let mut win = Window::new((t, Vec::new()), |(t, log), ui| {
            ui.styled(*t, |page| {
                let items =
                    [(1, "移除項目"), (2, "禁止清除"), (3, "重新命名")].map(|(id, label)| {
                        MenuItemSpec {
                            id,
                            label,
                            disabled: id == 2,
                            has_submenu: id < 3,
                            separator: false,
                        }
                    });
                if let Some(id) =
                    page.menu_decorated("ops", "操作", &items, |id| MenuDecoration {
                        selected: id < 3,
                        danger: id < 3,
                    })
                {
                    log.push(id);
                }
            });
        });
        win.click("操作")?;
        let top = win.rect("移除項目")?;
        let off = win.rect("禁止清除")?;
        let output = win.frame(vec![]);
        assert!(!top.intersects(off));
        let tree = output
            .platform_output
            .accesskit_update
            .ok_or("缺少命令節點")?;
        let node = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("禁止清除"))
            .ok_or("缺少停用命令")?;
        assert!(node.1.is_disabled());
        assert_eq!(node.1.is_selected(), Some(true));
        assert_eq!(node.1.description(), Some("危險操作"));
        for rect in [top, off] {
            let text = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(line) if rect.contains(line.pos) => {
                        Some(Rect::from_min_size(line.pos, line.galley.size()))
                    }
                    _ => None,
                })
                .ok_or("未繪製命令文字")?;
            assert!(
                rect.shrink2(rust_ui_bricks::egui::vec2(32., 4.))
                    .contains_rect(text),
                "{text:?} 超出 {rect:?}"
            );
            assert!(text.height() > 22.);
            let mut markers = 0;
            for item in &output.shapes {
                if let Shape::LineSegment { points, .. } = &item.shape
                    && rect.contains(points[0])
                {
                    assert!(rect.contains(points[1]));
                    assert!(!text.intersects(Rect::from_two_pos(points[0], points[1])));
                    markers += 1;
                }
            }
            assert!(markers >= 4);
        }
        assert!(output.shapes.iter().any(|s|matches!(&s.shape,Shape::Rect(r) if r.stroke.color==t.text&&r.stroke.width==2.&&top.contains_rect(r.rect)&&s.clip_rect.contains_rect(r.rect))));
        win.click("禁止清除")?;
        assert!(win.state.1.is_empty());
        win.press(if rtl { Key::ArrowRight } else { Key::ArrowLeft });
        assert!(win.state.1.is_empty());
        win.press(if rtl { Key::ArrowLeft } else { Key::ArrowRight });
        assert_eq!(win.state.1, [1]);
        win.click("操作")?;
        win.rect("移除項目")?;
        win.press(Key::ArrowDown);
        win.press(Key::Enter);
        assert_eq!(win.state.1, [1, 3]);
    }
    Ok(())
}

/// <summary>TH-37。把手在兩種方向保留實際焦點線與八點步階。拖曳中途停用或改方向不得提交之前的寬度。</summary>
#[cfg(feature = "settings")]
#[test]
fn split_focus_drag_and_disable_follow_published_direction() -> Result<()> {
    use rust_ui_bricks::egui::{Modifiers, PointerButton, Shape, vec2};
    for rtl in [false, true] {
        let t = accessible_palette(rtl)?;
        let mut win = Window::new((t, 154, false), |(t, width, off), ui| {
            ui.styled(*t, |page| {
                if *off {
                    page.native().disable();
                }
                page.split_pane("layout", width, 90, |index, col| {
                    col.title(["第一", "第二"][index]);
                });
            });
        });
        let grip = win.rect("調整分欄")?;
        assert!(grip.width() >= 12. && grip.height() >= 32.);
        assert_eq!(grip.center().x > win.width / 2., rtl);
        win.click("調整分欄")?;
        let painted = win.frame(vec![Event::PointerMoved(grip.center())]);
        assert!(painted.shapes.iter().any(|s|matches!(&s.shape,Shape::Rect(r) if r.stroke.color==t.text&&r.stroke.width==2.&&grip.contains_rect(r.rect)&&s.clip_rect.contains_rect(r.rect))));
        let grow = if rtl { Key::ArrowLeft } else { Key::ArrowRight };
        win.press(grow);
        assert_eq!(win.state.1, 162);
        let origin = win.rect("調整分欄")?.center();
        let delta = vec2(if rtl { -28. } else { 28. }, 0.);
        win.drag(origin, origin + delta);
        assert_eq!(win.state.1, 190);
        let start = win.rect("調整分欄")?.center();
        let button = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        win.frame(vec![Event::PointerMoved(start)]);
        win.frame(vec![button(start, true)]);
        let dragged = win.frame(vec![Event::PointerMoved(start + delta)]);
        assert!(dragged.shapes.iter().any(|s|matches!(&s.shape,Shape::LineSegment{points,stroke} if stroke.color==t.text&&(points[0].x-start.x-delta.x).abs()<1.)));
        win.state.2 = true;
        win.frame(vec![]);
        win.frame(vec![button(start + delta, false)]);
        win.press(grow);
        assert_eq!(win.state.1, 190);
        win.state.2 = false;
        let origin = win.rect("調整分欄")?.center();
        win.frame(vec![Event::PointerMoved(origin)]);
        win.frame(vec![button(origin, true)]);
        win.frame(vec![Event::PointerMoved(origin + delta)]);
        win.state.0 = accessible_palette(!rtl)?;
        win.frame(vec![button(origin + delta, false)]);
        assert_eq!(win.state.1, 190);
        win.state.0 = t;
        win.width = 194.;
        assert!(win.rect("調整分欄").is_err());
        win.width = 420.;
        assert!(win.rect("調整分欄").is_ok());
        assert_eq!(win.state.1, 190);
    }
    Ok(())
}

/// <summary>TH-34。四角使用實際字型換行與半透明模態遮罩。縮小安全區模擬鍵盤後，文字、箭頭及觸發命中必須仍在同一方向。</summary>
#[cfg(feature = "settings")]
#[test]
fn translated_tooltips_obey_modal_mask_and_keyboard_insets() -> Result<()> {
    use rust_ui_bricks::{
        behavior::FloatingSide,
        egui::{self, Rect, Shape, vec2},
        skin,
    };
    const TIP: &str = "確認後仍可在工作區變更設定，請保留這份備份以便日後還原所有項目。";
    for right in [false, true] {
        let t = accessible_palette(right)?;
        for bottom in [false, true] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            skin::fonts(&ctx);
            let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(540., 600.));
            let mask = egui::Color32::from_black_alpha(82);
            let mut theme = Theme::Frost;
            let mut draw = |keyboard: f32, escape: bool| {
                let safe = Rect::from_min_max(pos2(14., 14.), pos2(526., 586. - keyboard));
                let corner = pos2(
                    if right {
                        safe.right() - 168.
                    } else {
                        safe.left()
                    },
                    if bottom {
                        safe.bottom() - 32.
                    } else {
                        safe.top()
                    },
                );
                let trigger = Rect::from_min_size(corner, vec2(168., 32.));
                let mut plan = None;
                let mut events = vec![Event::PointerMoved(trigger.center())];
                if escape {
                    events.push(Window::<()>::key(Key::Escape, true));
                }
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                };
                let output = ctx.run(input, |ctx| {
                    let id = egui::Id::new("corner-mask");
                    egui::Modal::new(id)
                        .area(
                            t.modal_area(id)
                                .fixed_pos(screen.min)
                                .pivot(egui::Align2::LEFT_TOP),
                        )
                        .frame(egui::Frame::NONE)
                        .backdrop_color(mask)
                        .show(ctx, |ui| {
                            ui.set_min_size(screen.size());
                            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(trigger));
                            View::new(&mut child, &mut theme).styled(t, |page| {
                                plan = page.help_in(
                                    "還原說明",
                                    TIP,
                                    if bottom {
                                        Placement::BottomCenter
                                    } else {
                                        Placement::TopCenter
                                    },
                                    safe,
                                );
                            });
                        });
                });
                (output, plan, trigger, safe)
            };
            for keyboard in [0., 180.] {
                draw(keyboard, false);
                draw(keyboard, false);
                let (output, plan, trigger, safe) = draw(keyboard, false);
                let p = plan.ok_or("四角提示未出現")?;
                let panel = Rect::from_min_size(
                    pos2(p.rect.x as f32, p.rect.y as f32),
                    vec2(p.rect.width as f32, p.rect.height as f32),
                );
                assert!(safe.contains_rect(panel) && !panel.intersects(trigger));
                assert_eq!(
                    p.arrow.attached_side,
                    if bottom {
                        FloatingSide::Bottom
                    } else {
                        FloatingSide::Top
                    }
                );
                let [x, y] = p.origin(12);
                assert_eq!(y, if bottom { p.rect.height } else { 0 });
                assert!((trigger.center().x - panel.left() - x as f32).abs() <= 1.);
                let mut backdrop = false;
                let mut multiline = false;
                let mut arrow = false;
                for item in &output.shapes {
                    match &item.shape {
                        Shape::Rect(r) if r.fill == mask => backdrop = true,
                        Shape::Text(s) if s.galley.text() == TIP => {
                            assert!(
                                backdrop && s.galley.rows.len() > 1,
                                "backdrop={backdrop} rows={}",
                                s.galley.rows.len()
                            );
                            assert!(
                                panel.contains_rect(Rect::from_min_size(s.pos, s.galley.size()))
                            );
                            multiline = true;
                        }
                        Shape::Path(path) if path.fill == t.text && path.points.len() == 3 => {
                            let tip = path.points[2];
                            assert!((tip.x - trigger.center().x).abs() <= 1.);
                            assert!(
                                (tip.y
                                    - if bottom {
                                        trigger.top()
                                    } else {
                                        trigger.bottom()
                                    })
                                .abs()
                                    <= 1.
                            );
                            arrow = true;
                        }
                        _ => {}
                    }
                }
                assert!(backdrop && multiline && arrow);
                let tree = output
                    .platform_output
                    .accesskit_update
                    .ok_or("缺少觸發節點")?;
                let node = tree
                    .nodes
                    .iter()
                    .find(|(_, n)| n.label() == Some("還原說明"))
                    .ok_or("未回報完整說明")?;
                assert_eq!(node.1.description(), Some(TIP));
                let bounds = node.1.bounds().ok_or("缺少觸發區")?;
                assert_eq!(
                    trigger.center(),
                    pos2(
                        (bounds.x0 + bounds.x1) as f32 * 0.5,
                        (bounds.y0 + bounds.y1) as f32 * 0.5
                    )
                );
            }
            assert!(draw(180., true).1.is_none());
            assert!(draw(180., false).1.is_none());
        }
    }
    Ok(())
}
