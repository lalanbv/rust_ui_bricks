//! 使用原生圖形輸入驗證卡片的資料識別、重排和長字串處理。
mod support;
use rust_ui_bricks::{
    egui::{self, Key},
    prelude::*,
    write_png,
};
use support::{Result, Window};

#[derive(Default)]
struct Schedule {
    order: SortableEngine<3>,
    opened: Option<u64>,
    commits: usize,
    cover: usize,
}

/// <summary>兩個同名活動使用不相鄰的業務識別，長描述仍能從輔助介面取得。</summary>
fn page(state: &mut Schedule, ui: &mut View<'_>) {
    let event = ui.agenda_card(
        "十二月二十四日的白雪小鎮行程與景點",
        &mut state.order,
        |id| AgendaItem {
            time: "06:10",
            title: if id == 42 {
                "市區博物館與周邊常設展覽"
            } else {
                "早餐"
            },
            detail: if id == 97 {
                "第一家店"
            } else {
                "第二家店和港區熱門步行景點"
            },
            icon: if id == 42 {
                AgendaIcon::Symbol(Icon::Office)
            } else {
                AgendaIcon::Coffee
            },
        },
    );
    state.opened = event.opened.or(state.opened);
    state.commits += usize::from(event.changed);
    if ui.cover_card(&Slide::new(
        Cover::Valley,
        "週末漫步翡翠山谷與森林",
        "六天五晚限定行程",
    )) {
        state.cover += 1;
    }
}

type App = Window<Schedule>;
/// <summary>用同一份順序測試滑鼠與鍵盤操作。</summary>
fn fixture() -> Result<App> {
    let mut state = Schedule::default();
    state
        .order
        .set_items(&[97, 42, 89])
        .map_err(|_| "資料無效")?;
    Ok(Window::new(state, page))
}

/// <summary>輔助節點不保證回傳順序。按照畫面位置找出最上方的同名活動。</summary>
fn first_same_name(w: &mut App) -> Result<()> {
    let frame = w.frame(vec![]);
    let tree = frame.platform_output.accesskit_update.ok_or("缺少節點")?;
    let mut bounds = tree
        .nodes
        .iter()
        .filter(|(_, n)| n.label() == Some("早餐"))
        .filter_map(|(_, n)| n.bounds())
        .collect::<Vec<_>>();
    assert_eq!(bounds.len(), 2);
    bounds.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    let first = bounds[0];
    let position = egui::pos2(
        (first.x0 + first.x1) as f32 / 2.,
        (first.y0 + first.y1) as f32 / 2.,
    );
    w.drag(position, position);
    Ok(())
}

/// <summary>拖曳後點擊第一個同名項目，回傳的業務鍵必須已經變更。</summary>
#[test]
fn order_and_open() -> Result<()> {
    let mut w = fixture()?;
    let first = w.rect("調整第 1 項順序，空白鍵取放，上下鍵移動")?;
    let last = w.rect("調整第 3 項順序，空白鍵取放，上下鍵移動")?;
    first_same_name(&mut w)?;
    assert_eq!(w.state.opened, Some(97));
    w.drag(first.center(), last.center());
    assert_eq!(w.state.order.committed_slice(), [42, 89, 97]);
    assert_eq!(w.state.commits, 1);
    first_same_name(&mut w)?;
    assert_eq!(w.state.opened, Some(89));
    w.click("週末漫步翡翠山谷與森林")?;
    assert_eq!(w.state.cover, 1);
    Ok(())
}

/// <summary>窄窗只收起插畫。取消預覽不提交，確認後順序與控制項位置一致。</summary>
#[test]
fn narrow_keyboard() -> Result<()> {
    let mut w = fixture()?;
    w.width = 300.;
    let label = "調整第 1 項順序，空白鍵取放，上下鍵移動";
    let title = w.rect("早餐")?;
    let grip = w.rect(label)?;
    assert!(title.left() >= 20. && title.right() < grip.left() && grip.right() <= 280.);
    w.click(label)?;
    w.press(Key::ArrowDown);
    assert_eq!(w.state.order.preview_slice(), [42, 97, 89]);
    w.press(Key::Escape);
    assert_eq!(w.state.order.committed_slice(), [97, 42, 89]);
    assert_eq!(w.state.commits, 0);
    w.click(label)?;
    w.press(Key::ArrowDown);
    w.press(Key::Space);
    assert_eq!(w.state.order.committed_slice(), [42, 97, 89]);
    assert_eq!(w.state.commits, 1);
    let f = w.frame(vec![]);
    let tree = f.platform_output.accesskit_update.ok_or("缺少節點")?;
    assert!(
        tree.nodes
            .iter()
            .any(|(_, n)| n.description() == Some("06:10 第二家店和港區熱門步行景點"))
    );
    let cover = w.rect("週末漫步翡翠山谷與森林")?;
    assert_eq!((cover.left(), cover.right()), (12., w.width - 12.));
    Ok(())
}

/// <summary>空清單不保留高度，後續卡片可以直接使用空出的空間。</summary>
#[test]
fn empty_layout() -> Result<()> {
    let mut w = Window::new(Schedule::default(), page);
    assert!(w.rect("早餐").is_err());
    assert!(w.rect("週末漫步翡翠山谷與森林")?.top() < 25.);
    Ok(())
}

/// <summary>外部展廳和一般擷取共用的編碼入口拒絕超長尺寸、短資料和既有檔案。</summary>
#[test]
fn png_is_exclusive() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("卡片.png");
    assert!(write_png(&path, usize::MAX, 2, &[0; 4]).is_err());
    assert!(write_png(&path, 0, 1, &[]).is_err());
    assert!(write_png(&path, 2, 2, &[0; 15]).is_err());
    assert!(!path.exists());
    let pixel = egui::Color32::LIGHT_BLUE.to_srgba_unmultiplied();
    write_png(&path, 1, 1, &pixel)?;
    let before = std::fs::read(&path)?;
    assert!(before.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(write_png(&path, 1, 1, &[0; 4]).is_err());
    assert_eq!(std::fs::read(path)?, before);
    Ok(())
}

/// <summary>MAN-22、MAN-U。已出現有效預覽後，最後一幀的越界、取消及切換焦點都優先於放開。</summary>
#[test]
fn invalid_release_never_publishes_a_schedule() -> Result<()> {
    let first = "調整第 1 項順序，空白鍵取放，上下鍵移動";
    let last = "調整第 3 項順序，空白鍵取放，上下鍵移動";
    let mut w = fixture()?;
    let from = w.rect(first)?.center();
    let to = w.rect(last)?.center();
    w.drag(from, egui::pos2(-10., to.y));
    assert_eq!(w.state.commits, 0, "離開畫布");
    for (button, events) in [
        (egui::PointerButton::Secondary, Vec::new()),
        (egui::PointerButton::Primary, vec![egui::Event::PointerGone]),
        (
            egui::PointerButton::Primary,
            vec![Window::<Schedule>::key(Key::Tab, true)],
        ),
        (
            egui::PointerButton::Primary,
            vec![Window::<Schedule>::key(Key::Escape, true)],
        ),
        (
            egui::PointerButton::Primary,
            vec![egui::Event::Touch {
                device_id: egui::TouchDeviceId(1),
                id: egui::TouchId(1),
                phase: egui::TouchPhase::Cancel,
                pos: egui::Pos2::ZERO,
                force: None,
            }],
        ),
        (
            egui::PointerButton::Primary,
            vec![egui::Event::WindowFocused(false)],
        ),
    ] {
        let mut w = fixture()?;
        w.interrupted_drag(from, to, button, events.clone());
        assert_eq!(w.state.commits, 0, "{button:?} {events:?}");
        assert_eq!(w.state.order.active_id(), None);
        assert_eq!(w.state.order.preview_slice(), [97, 42, 89]);
    }
    Ok(())
}

/// <summary>鍵盤拾起後按 Tab，未提交的預覽復原，框架仍能移動焦點。</summary>
#[test]
fn tab_keeps_default_focus_navigation() -> Result<()> {
    let mut w = fixture()?;
    w.click("調整第 1 項順序，空白鍵取放，上下鍵移動")?;
    let before = w.ctx.memory(|m| m.focused());
    w.press(Key::ArrowDown);
    w.press(Key::Tab);
    assert!(before.is_some());
    assert_ne!(before, w.ctx.memory(|m| m.focused()));
    assert_eq!(w.state.order.active_id(), None);
    assert_eq!(w.state.order.committed_slice(), [97, 42, 89]);
    assert_eq!(w.state.commits, 0);
    Ok(())
}

/// <summary>MAN-20、MAN-N、MAN-O。重播每次按鍵的輔助樹。拾起、移動、取消與放下後，同一個把手保有焦點及即時狀態。</summary>
#[test]
fn live_updates_follow_the_focused_item() -> Result<()> {
    let mut w = fixture()?;
    w.click("調整第 1 項順序，空白鍵取放，上下鍵移動")?;
    let focused = w.ctx.memory(|m| m.focused()).ok_or("未聚焦")?;
    let mut node_id = None;
    for (key, message) in [
        (None, "移動中，第 1 項，共 3 項"),
        (Some(Key::ArrowDown), "移動中，第 2 項，共 3 項"),
        (Some(Key::Escape), "已取消，第 1 項，共 3 項"),
        (Some(Key::Space), "移動中，第 1 項，共 3 項"),
        (Some(Key::ArrowDown), "移動中，第 2 項，共 3 項"),
        (Some(Key::ArrowDown), "移動中，第 3 項，共 3 項"),
        (Some(Key::Space), "已放下，第 3 項，共 3 項"),
    ] {
        let out = w.frame(key.map_or_else(Vec::new, |k| vec![App::key(k, true)]));
        let tree = out.platform_output.accesskit_update.ok_or("缺少輔助樹")?;
        let (id, node) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.value() == Some(message))
            .ok_or(message)?;
        assert_eq!(node.live(), Some(egui::accesskit::Live::Polite));
        assert_eq!(*node_id.get_or_insert(*id), *id);
        assert_eq!(tree.focus, *id);
        assert_eq!(w.ctx.memory(|m| m.focused()), Some(focused));
        if let Some(k) = key {
            w.frame(vec![App::key(k, false)]);
        }
    }
    assert_eq!(w.state.order.committed_slice(), [42, 89, 97]);
    assert_eq!(w.state.commits, 1);
    Ok(())
}

/// <summary>MAN-16、MAN-21。逐幀核對指標與鍵盤焦點框，裝飾不應建立第二個按鈕或改變來源身分。</summary>
#[test]
fn preview_is_decoration_and_only_keyboard_draws_focus() -> Result<()> {
    let mut w = fixture()?;
    let label = "調整第 1 項順序，空白鍵取放，上下鍵移動";
    let a = w.rect(label)?.center();
    let b = w.rect("調整第 3 項順序，空白鍵取放，上下鍵移動")?.center();
    let color = rust_ui_bricks::skin::Palette::new(0).blue;
    let highlighted = |out: &egui::FullOutput| {
        out.shapes.iter().any(|s| matches!(&s.shape,
        egui::Shape::Rect(r) if r.rect.width()>160. && (r.rect.height()-65.).abs()<1. && r.stroke.color==color))
    };
    let indicators = |out: &egui::FullOutput| {
        out.shapes.iter().filter(|s| matches!(&s.shape,
        egui::Shape::LineSegment{points,stroke} if stroke.color==color && points[1].x-points[0].x>160.)).count()
    };
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        pressed,
        button: egui::PointerButton::Primary,
        modifiers: egui::Modifiers::NONE,
    };
    w.frame(vec![egui::Event::PointerMoved(a)]);
    w.frame(vec![button(a, true)]);
    let moving = w.frame(vec![egui::Event::PointerMoved(b)]);
    let during = w.ctx.memory(|m| m.focused()).ok_or("無拖曳焦點")?;
    w.frame(vec![button(b, false)]);
    let after = w.frame(vec![]);
    assert_eq!(w.state.order.committed_slice(), [42, 89, 97]);
    assert_eq!(w.ctx.memory(|m| m.focused()), Some(during));
    assert!(!highlighted(&after), "指標放下後不應出現鍵盤焦點框");
    assert!(!highlighted(&moving));
    assert_eq!(indicators(&moving), 1);
    assert_eq!(indicators(&after), 0);
    for out in [moving, after] {
        let tree = out.platform_output.accesskit_update.ok_or("缺少節點")?;
        let grips = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.label().is_some_and(|v| v.contains("項順序")))
            .collect::<Vec<_>>();
        assert_eq!(grips.len(), 3);
        assert_eq!(grips.iter().filter(|(id, _)| *id == tree.focus).count(), 1);
        assert_eq!(
            tree.nodes
                .iter()
                .filter(|(_, n)| n.label() == Some("早餐"))
                .count(),
            2
        );
    }
    w.press(Key::Space);
    w.press(Key::ArrowUp);
    let keyboard = w.frame(vec![]);
    assert!(highlighted(&keyboard));
    assert_eq!(indicators(&keyboard), 1);
    w.press(Key::Escape);
    let cancelled = w.frame(vec![]);
    assert!(highlighted(&cancelled));
    assert_eq!(indicators(&cancelled), 0);
    assert_eq!(w.ctx.memory(|m| m.focused()), Some(during));
    assert_eq!(w.state.commits, 1);
    Ok(())
}
