//! 以公開的渲染入口測試三種視窗，無須啟動桌面或另外引入圖形框架。
use rust_ui_bricks::{Theme, egui, show, skin};
/// <summary>檢查狹窄視窗自動折行與所有區塊可見性。</summary>
pub(super) fn verify() -> Result<(), String> {
    let ctx = egui::Context::default();
    skin::fonts(&ctx);
    let mut app = super::workspace();
    let mut theme = Theme::Frost;
    for width in [360., 720., 1120.] {
        let mut points = Vec::new();
        for _ in 0..3 {
            points.clear();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 3400.),
                )),
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| show(ctx, &mut theme, &mut app));
            for shape in out.shapes {
                if let egui::Shape::Text(text) = shape.shape {
                    let name = text.galley.text();
                    assert!(
                        text.pos.x >= -1. && text.pos.x + text.galley.size().x <= width + 1.,
                        "{name} {width} {:?}",
                        text.pos
                    );
                    if ["會議空間", "2026 年 12 月", "預約摘要"].contains(&name) {
                        points.push(text.pos);
                    }
                }
            }
        }
        assert_eq!(points.len(), 3);
        if width == 360. {
            assert!(points[0].y < points[1].y && points[1].y < points[2].y);
        }
        if width == 1120. {
            assert!(points[0].x < points[1].x && points[1].x < points[2].x);
        }
    }
    booking_flow(&ctx, app)?;
    println!("單一相依的空間預約面板通過三種視窗檢查、座位聯動、提交與紀錄搜尋");
    Ok(())
}

/// <summary>從使用端的畫面文字定位控制項，經過實際命中測試確認預約與搜尋資料相同。</summary>
fn booking_flow(
    ctx: &egui::Context,
    mut app: impl FnMut(&mut rust_ui_bricks::View<'_>),
) -> Result<(), String> {
    use egui::{Event, Modifiers, PointerButton, Pos2};
    let mut frame = |events| {
        let mut labels = Vec::new();
        let input = egui::RawInput {
            events,
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(1120., 1540.),
            )),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| show(ctx, &mut Theme::Frost, &mut app));
        for shape in output.shapes {
            if let egui::Shape::Text(t) = shape.shape {
                labels.push((t.galley.text().to_owned(), t.pos + t.galley.size() / 2.));
            }
        }
        labels
    };
    let mut labels = frame(vec![]);
    for (target, text, expected) in [
        ("預約紀錄", "", "尚無預約紀錄"),
        ("前往空間預約", "", "會議空間"),
        ("海岸廳", "", "¥ 270"),
        ("+", "", "已選 4 人，共 12 席"),
        ("第二排首席", "", "已選 5 人，共 12 席"),
        ("預約人姓名", "阿澄", "阿澄"),
        ("確認預約", "", "5 人"),
        ("預約紀錄", "", "2026 年 12 月 24 日 · 海岸廳"),
        ("搜尋表格", "不存在", "沒有符合的資料"),
        ("會議準備", "", "會議議程"),
        ("拖入 PDF 或 PNG，或點擊加入範例", "", "會議提案.pdf"),
        ("移除", "", "檔案會儲存在哪裡？"),
        ("檔案會儲存在哪裡？", "", "資料只在本次視窗內使用，不會上傳"),
        ("鏽磚", "", "已選 5 人，共 12 席"),
        ("會議準備", "", "會議資料"),
        ("快速命令", "極光", "極光廳"),
    ] {
        // 以座位標題與選取摘要定位第二排首席，不依賴頁首高度。
        let pos = if target == "第二排首席" {
            let top = labels
                .iter()
                .find(|(s, _)| s == "座位使用")
                .ok_or("缺少座位")?
                .1;
            let bottom = labels
                .iter()
                .find(|(s, _)| s == "已選 4 人，共 12 席")
                .ok_or("缺少座位摘要")?
                .1;
            egui::pos2(top.x + 18., (top.y + bottom.y) / 2. + 21.)
        } else {
            labels
                .iter()
                .find(|(s, _)| s == target)
                .map(|(_, p)| *p)
                .ok_or_else(|| format!("找不到 {target}"))?
        };
        frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers::NONE,
            }]);
        }
        if !text.is_empty() {
            frame(vec![Event::Text(text.to_owned())]);
        }
        if target == "海岸廳" {
            // 提供足夠畫面時間，驗證 320 毫秒動畫完成後的報價。
            for _ in 0..22 {
                frame(vec![]);
            }
        }
        labels = frame(vec![]);
        assert!(
            labels.iter().any(|(s, _)| s == expected),
            "{target} 未顯示 {expected}，實際為 {labels:?}"
        );
        if target == "預約紀錄" || target == "會議準備" {
            assert!(!labels.iter().any(|(s, _)| s == "出席人數"));
        }
        if target == "移除" {
            assert!(!labels.iter().any(|(s, _)| s == "會議提案.pdf"));
        }
        if target == "確認預約" {
            for label in ["阿澄", "2026 年 12 月 24 日 · 海岸廳", "90 分鐘"] {
                assert!(
                    labels.iter().any(|(s, _)| s == label),
                    "預約紀錄缺少 {label}"
                );
            }
        }
    }
    // 場地名稱在背景分段列也出現，從命令輸入框確認，避免測試點到遮罩下的同名項目。
    let enter = [true, false].map(|pressed| Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    frame(enter.to_vec());
    let labels = frame(vec![]);
    assert!(
        labels.iter().any(|(s, _)| s == "12 月 24 日 · 極光廳"),
        "命令未切換場地 {labels:?}"
    );
    // 用第一、二列的文字高度定位把手，實際放下後才檢查下一幀的順序。
    let right = labels
        .iter()
        .find(|(s, _)| s == "會議資料")
        .ok_or("缺少會議資料")?
        .1
        .x;
    let handle = |name: &str| {
        labels
            .iter()
            .find(|(s, _)| s == name)
            .map(|(_, p)| egui::pos2(right - 117., p.y + 10.))
            .ok_or_else(|| format!("找不到議程 {name}"))
    };
    let (first, second) = (handle("報到與分組")?, handle("提案討論")?);
    frame(vec![Event::PointerMoved(first)]);
    let pointer = |pos, pressed| Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Primary,
        modifiers: Modifiers::NONE,
    };
    frame(vec![pointer(first, true)]);
    frame(vec![Event::PointerMoved(second)]);
    frame(vec![pointer(second, false)]);
    let labels = frame(vec![]);
    let position = |name: &str| {
        labels
            .iter()
            .find(|(s, _)| s == name)
            .map(|(_, p)| p.y)
            .ok_or_else(|| format!("缺少議程 {name}"))
    };
    assert!(position("提案討論")? < position("報到與分組")?);
    println!("頁籤切換、返回首頁、空白紀錄與跨頁保留選座通過");
    println!("附件增刪、定位提示、命令切換場地與議程重排通過");
    Ok(())
}
