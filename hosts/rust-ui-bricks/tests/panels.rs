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
