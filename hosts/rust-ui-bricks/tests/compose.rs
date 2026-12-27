//! 只經由預設公開入口與輸入事件驗證不同應用可以依賴的共用行為。
use rust_ui_bricks::{
    egui::{self, Event, Key, Modifiers, PointerButton, pos2, vec2},
    prelude::*,
    skin,
};
/// <summary>模擬一個有焦點的視窗。</summary>
fn input(time: f64, events: Vec<Event>) -> egui::RawInput {
    egui::RawInput {
        time: Some(time),
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            vec2(510., 640.),
        )),
        events,
        ..Default::default()
    }
}
/// <summary>相同文字與局部識別可在不同卡片重用。以文字座標送入游標與鍵盤事件。</summary>
#[test]
fn duplicate_cards_keep_inputs_separate() {
    let ctx = egui::Context::default();
    skin::fonts(&ctx);
    let mut fields = [String::new(), String::new()];
    let mut toggles = [false, false];
    let mut tick = 0;
    let mut frame = |events| {
        tick += 1;
        ctx.run(input(tick as f64 / 60., events), |ctx| {
            show(ctx, &mut Theme::Frost, |page| {
                for i in 0..2 {
                    page.card(i, |ui| {
                        ui.input("owner", "name", &mut fields[i]);
                        ui.switch("on", &mut toggles[i]);
                    });
                }
            });
        })
    };
    frame(vec![]);
    let output = frame(vec![]);
    let mut centers = vec![];
    for shape in output.shapes {
        if let egui::Shape::Text(t) = shape.shape
            && matches!(t.galley.text(), "on" | "name")
        {
            centers.push(t.pos + t.galley.size() / 2.);
        }
    }
    assert_eq!(centers.len(), 4);
    for (i, name) in [(0, "first"), (2, "second"), (1, "")] {
        let pos = centers[i];
        frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers::NONE,
            }]);
        }
        if !name.is_empty() {
            frame(vec![Event::Text(name.into())]);
        }
    }
    assert_eq!(toggles, [true, false]);
    assert_eq!(fields, ["first", "second"]);
}
/// <summary>以鍵盤巡覽並切換第一個開關，不可連帶改變下一個同名欄位。</summary>
#[test]
fn keyboard_switch() {
    let ctx = egui::Context::default();
    skin::fonts(&ctx);
    let mut flags = [false; 2];
    for (tick, key) in [None, Some(Key::Tab), None, Some(Key::Space), None]
        .into_iter()
        .enumerate()
    {
        let events = key
            .into_iter()
            .flat_map(|key| {
                [true, false].map(|pressed| Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                })
            })
            .collect();
        let _ = ctx.run(input(tick as f64 / 60., events), |ctx| {
            show(ctx, &mut Theme::Frost, |page| {
                for flag in &mut flags {
                    page.switch("on", flag);
                }
            })
        });
    }
    assert_eq!(flags, [true, false]);
}
/// <summary>通知在等待、懸停和失焦期間不倒數。重複完成與過期識別不能修改新訊息。</summary>
#[test]
fn notifications_pause_and_expire() -> Result<(), &'static str> {
    let ctx = egui::Context::default();
    let mut q = Notices::default();
    let id = q.pending("wait").ok_or("pending")?;
    let frame = |time, focused, pos: egui::Pos2, q: &mut Notices| {
        let mut raw = input(time, vec![Event::PointerMoved(pos)]);
        raw.focused = focused;
        let _ = ctx.run(raw, |ctx| q.show(ctx, Theme::Frost.palette()));
    };
    let away = pos2(0., 0.);
    frame(0., true, away, &mut q);
    frame(12., true, away, &mut q);
    assert!(q.finish(id, true, "done"));
    assert!(!q.finish(id, false, "duplicate"));
    for i in 0..5 {
        q.push(i.to_string());
    }
    assert_eq!(q.len(), 3);
    frame(13., true, pos2(460., 594.), &mut q);
    frame(25., true, away, &mut q);
    frame(26., false, away, &mut q);
    frame(42., true, away, &mut q);
    assert_eq!(q.len(), 3);
    frame(45.3, true, away, &mut q);
    assert!(q.is_empty());
    assert!(!q.finish(id, true, "expired"));
    Ok(())
}
/// <summary>資料與標題由外部提供。依數字排序、次序穩定、跨欄搜尋並處理清空資料。</summary>
#[test]
fn reusable_table() {
    let rows = [("B", 9), ("A", 10), ("A", 2), ("A", 2)]
        .map(|(v, n)| [Cell::text(v), Cell::number(n, format!("¥{n}"))]);
    let mut table = Table::new(2);
    assert!(table.sort(0, false) && table.sort(1, true));
    assert_eq!(table.indices(&rows), [2, 3, 1, 0]);
    assert_eq!(table.pagination().page_count, 2);
    table.filter("a");
    assert_eq!(table.indices(&rows), [2, 3, 1]);
    table.filter("¥9");
    assert_eq!(table.indices(&rows), [0]);
    assert_eq!(table.pagination().page_count, 1);
    assert!(table.indices(&[]).is_empty());
    assert!(!table.sort(2, true));
}

/// <summary>LIST-14、LIST-16。相同數值用實體鍵打破平手，空值固定在最後。隱藏在篩選外的重複鍵也應阻止更新。</summary>
#[test]
fn stable_table_keys_are_checked_before_filtering() {
    use rust_ui_bricks::{Cell, Table};
    let rows = [
        [Cell::number(10, "A")],
        [Cell::number(10, "Alpha")],
        [Cell::missing("缺")],
        [Cell::number(2, "Beta")],
    ];
    let mut state = Table::<1>::new(2);
    let mut indices = Vec::new();
    assert!(state.sort(0, false));
    assert!(
        state
            .keyed_indices(&rows, &[7, 3, 8, 1], &mut indices)
            .is_ok()
    );
    assert_eq!(indices, [3, 1, 0, 2]);
    let capacity = indices.capacity();
    assert!(state.sort(0, false));
    assert!(
        state
            .keyed_indices(&rows, &[7, 3, 8, 1], &mut indices)
            .is_ok()
    );
    assert_eq!(indices, [1, 0, 3, 2]);
    state.filter(" ALP ");
    assert!(
        state
            .keyed_indices(&rows, &[7, 3, 7, 1], &mut indices)
            .is_err()
    );
    assert!(state.keyed_indices(&rows, &[7, 3], &mut indices).is_err());
    assert_eq!(state.pagination().total_rows, 4);
    assert!(
        state
            .keyed_indices(&rows, &[7, 3, 8, 1], &mut indices)
            .is_ok()
    );
    assert_eq!(indices, [1]);
    assert_eq!(indices.capacity(), capacity);
    assert_eq!(state.pagination().total_rows, 1);
}

/// <summary>LIST-27。輔助樹讀到排序方向與順位。鍵盤再次啟動相同表頭可逆轉方向。</summary>
#[test]
fn column_headers_expose_direction_and_priority() -> Result<(), Box<dyn std::error::Error>> {
    use egui::accesskit::{Role, SortDirection};
    use rust_ui_bricks::{Cell, Table};
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    skin::fonts(&ctx);
    let mut state = Table::<2>::new(2);
    let cells = [[Cell::text("北站"), Cell::number(7, "七")]];
    assert!(state.sort(0, false));
    assert!(state.sort(1, true));
    let mut frame = |time, events| {
        ctx.run(input(time, events), |ctx| {
            show(ctx, &mut Theme::Frost, |ui| {
                assert!(
                    ui.keyed_table(&["站名", "月台"], &cells, &[17], &mut state)
                        .is_ok()
                );
            });
        })
    };
    frame(0., vec![]);
    let root = frame(0.1, vec![])
        .platform_output
        .accesskit_update
        .ok_or("無輔助樹")?;
    let (_, second) = root
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::ColumnHeader && n.label() == Some("月台"))
        .ok_or("無月台排序")?;
    assert_eq!(second.sort_direction(), Some(SortDirection::Ascending));
    assert!(
        second
            .description()
            .is_some_and(|d| d.contains("第 2 順位"))
    );
    let b = second.bounds().ok_or("缺少按鈕邊界")?;
    let pos = pos2(((b.x0 + b.x1) / 2.) as f32, ((b.y0 + b.y1) / 2.) as f32);
    let pointer = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    frame(0.2, vec![Event::PointerMoved(pos), pointer(true)]);
    let clicked = frame(0.3, vec![pointer(false)])
        .platform_output
        .accesskit_update
        .ok_or("無第二次更新")?;
    let column = clicked
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::ColumnHeader && n.label() == Some("月台"))
        .ok_or("無排序表頭")?;
    assert_eq!(column.1.sort_direction(), Some(SortDirection::Descending));
    // 最右表頭緊貼水平捲動邊界，整個焦點環必須落在自身命中區和裁切區內。
    let bounds = egui::Rect::from_min_max(
        pos2(b.x0 as f32, b.y0 as f32),
        pos2(b.x1 as f32, b.y1 as f32),
    );
    let focused = frame(0.35, vec![]);
    assert!(
        focused
            .shapes
            .iter()
            .any(|s| matches!(&s.shape,egui::Shape::Rect(r)
        if r.stroke.width>=1.5 && r.rect.contains(pos) && r.rect.width()>bounds.width()*0.9
        && bounds.contains_rect(r.rect) && s.clip_rect.contains_rect(r.rect)))
    );
    let keyboard = frame(
        0.4,
        vec![Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        }],
    )
    .platform_output
    .accesskit_update
    .ok_or("無鍵盤更新")?;
    let after = keyboard
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::ColumnHeader && n.label() == Some("月台"))
        .ok_or("無排序表頭")?;
    assert_eq!(after.1.sort_direction(), None);
    Ok(())
}

/// <summary>LIST-34。重繪借回同一份索引。換序、篩選、無效候選與等長資料替換均不能沿用前一次結果。</summary>
#[test]
fn table_cache_only_reuses_a_valid_publication() {
    let rows = [[Cell::text("北")], [Cell::text("南")], [Cell::text("北")]];
    let keys = [2, 3, 1];
    let mut table = Table::new(2);
    assert_eq!(
        table.revision_indices(&rows, &keys, 1),
        Ok([0, 1, 2].as_slice())
    );
    assert!(table.sort(0, false));
    assert_eq!(
        table.revision_indices(&rows, &keys, 1),
        Ok([2, 0, 1].as_slice())
    );
    table.filter("北");
    assert_eq!(
        table.revision_indices(&rows, &keys, 1),
        Ok([2, 0].as_slice())
    );
    let ptr = table
        .revision_indices(&rows, &keys, 1)
        .ok()
        .map(|v| v.as_ptr());
    table.filter(" 北 ");
    assert_eq!(
        table
            .revision_indices(&rows, &keys, 1)
            .ok()
            .map(|v| v.as_ptr()),
        ptr
    );
    assert!(table.revision_indices(&rows, &[2, 2, 1], 2).is_err());
    assert_eq!(
        table.revision_indices(&rows, &keys, 1),
        Ok([2, 0].as_slice())
    );
    assert_eq!(
        table.revision_indices(&rows, &[1, 2, 3], 2),
        Ok([0, 2].as_slice())
    );
    assert!(table.revision_indices(&rows, &[1, 2], 2).is_err());
    assert_eq!(
        table.revision_indices(&rows, &keys, 3),
        Ok([2, 0].as_slice())
    );
}
