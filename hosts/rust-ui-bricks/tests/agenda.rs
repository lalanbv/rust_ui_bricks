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
    assert!(cover.left() >= 20. && cover.right() <= 280.);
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
