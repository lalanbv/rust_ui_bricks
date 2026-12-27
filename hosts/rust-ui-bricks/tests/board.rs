//! 從原生輔助節點投遞指標與按鍵。檢查版面提交及子元件識別，不直接呼叫視圖事件處理器。
mod support;
use rust_ui_bricks::{
    behavior::{BlockKind, ZoneLayoutEngine, ZoneSlot},
    egui::{self, Key},
    prelude::*,
};
use support::{Result, Window};

type Layout = Board<usize, 3, 4>;
struct State {
    board: Layout,
    ids: [egui::Id; 4],
    commits: usize,
    direct: bool,
}

/// <summary>三欄中最後一欄留空，作為拖入及鍵盤索引夾限的目標。</summary>
fn layout() -> Result<Layout> {
    Ok(Board::new(
        ["出發", "途中", "抵達"],
        [
            (0, "航班", 0),
            (1, "天氣", 0),
            (2, "住宿", 1),
            (3, "票券", 0),
        ],
    )?)
}

/// <summary>每次繪製使用同一份狀態，量測實際掛載次數及穩定識別。</summary>
fn window() -> Result<Window<State>> {
    let mut w = Window::new(
        State {
            board: layout()?,
            ids: [egui::Id::NULL; 4],
            commits: 0,
            direct: true,
        },
        |s, ui| {
            let mut counts = [0; 4];
            let changed = ui.board("board", &mut s.board, |k, card| {
                counts[k] += 1;
                s.ids[k] = card.native().id();
                if k == 0 {
                    card.switch("只看直飛", &mut s.direct);
                } else {
                    card.label("已確認");
                }
            });
            if changed {
                s.commits += 1;
            }
            assert_eq!(counts, [1; 4]);
        },
    );
    w.width = 1080.;
    w.frame(vec![]);
    w.frame(vec![]);
    Ok(w)
}

/// <summary>含隱藏卡片的整批提交失敗時，舊槽位、置頂位和版本都不受影響。</summary>
#[test]
fn atomic_zone_plan() -> Result<()> {
    let mut model = ZoneLayoutEngine::<2, 2>::new();
    let left = model.add_zone(ZoneSlot::Main, 1, 50, None)?;
    let right = model.add_zone(ZoneSlot::Sidebar, 1, 50, None)?;
    let first = model.add_block(left, BlockKind::QuickForm, 1, 2, None, None)?;
    let last = model.add_block(right, BlockKind::MiniChart, 1, 1, None, None)?;
    model.set_block_visible(last, false)?;
    let before = (model.revision(), model.block(first), model.block(last));
    assert!(model.arrange_blocks(&[(first, right, true)]).is_err());
    assert!(
        model
            .arrange_blocks(&[(first, right, true), (first, left, false)])
            .is_err()
    );
    assert!(
        model
            .arrange_blocks(&[
                (first, right, true),
                (last, rust_ui_bricks::tokens::ZoneId::INVALID, false)
            ])
            .is_err()
    );
    assert_eq!(
        before,
        (model.revision(), model.block(first), model.block(last))
    );
    let plan = [(last, left, false), (first, right, true)];
    assert!(model.arrange_blocks(&plan)?);
    let revision = model.revision();
    assert_ne!(before.0, revision);
    assert!(!model.arrange_blocks(&plan)?);
    assert_eq!(revision, model.revision());
    assert!(
        model
            .block(first)
            .is_some_and(|b| b.pinned && b.zone == right && b.row_span == 2)
    );
    assert!(
        model
            .block(last)
            .is_some_and(|b| !b.visible && b.zone == left)
    );
    model.verify_integrity()?;
    Ok(())
}

/// <summary>檢查同名卡、缺項、壞鍵和無效欄位，載入的順序不能依賴新應用的宣告順序。</summary>
#[test]
fn roundtrip_does_not_depend_on_titles() -> Result<()> {
    let mut a = layout()?;
    assert!(Board::new(["欄"], [(1, "重複", 0), (1, "重複", 0)]).is_err());
    assert!(Board::new(["欄"], [(1, "超界", 1)]).is_err());
    assert!(a.pin(3, true)?);
    assert!(a.move_to(2, 0, 0)?);
    assert!(a.move_to(0, 2, usize::MAX)?);
    let snapshot = a.layout();
    assert_eq!(
        snapshot,
        [(3, 0, true), (2, 0, false), (1, 0, false), (0, 2, false)]
    );
    let mut b = Board::new(
        ["左", "中", "右"],
        [
            (2, "資料", 0),
            (3, "資料", 0),
            (0, "資料", 0),
            (1, "資料", 0),
        ],
    )?;
    assert!(b.restore(snapshot)?);
    let version = b.revision();
    for row in [(3, 0, false), (99, 0, false), (1, 5, true)] {
        let mut broken = snapshot;
        broken[2] = row;
        assert!(b.restore(broken).is_err());
    }
    assert!(b.move_to(3, 1, 0).is_err());
    assert!(b.move_to(1, 3, 0).is_err());
    assert_eq!(version, b.revision());
    assert_eq!(b.layout(), snapshot);
    assert!(b.reset());
    assert!(!b.reset());
    Ok(())
}

const FLIGHT: &str = "移動 航班，空白鍵取放，方向鍵定位";
const HOTEL: &str = "移動 住宿，空白鍵取放，方向鍵定位";

/// <summary>拖動至另一欄與空欄，內部表單仍然回到同一個控制項。拖到視窗外不提交。</summary>
#[test]
fn drag_between_columns() -> Result<()> {
    let mut w = window()?;
    let ids = w.state.ids;
    let from = w.rect(FLIGHT)?.center();
    let hotel = w.rect(HOTEL)?.center();
    w.drag(from, hotel);
    assert_eq!(
        w.state.board.layout(),
        [(1, 0, false), (3, 0, false), (0, 1, false), (2, 1, false)]
    );
    assert_eq!(w.state.ids, ids);
    let flight = w.rect(FLIGHT)?.center();
    w.drag(flight, egui::pos2(900., flight.y));
    assert_eq!(w.state.board.layout()[3], (0, 2, false));
    assert_eq!(w.state.ids, ids);
    w.click("只看直飛")?;
    assert!(!w.state.direct);
    let from = w.rect(FLIGHT)?.center();
    w.drag(from, egui::pos2(1., 1.));
    assert_eq!(w.state.commits, 2);
    assert_eq!(w.state.board.moving(), None);
    Ok(())
}

/// <summary>方向鍵只改變預覽，退出鍵取消，按空白鍵才提交。移動後焦點應留在同一把手。</summary>
#[test]
fn keyboard_drop_cancel_and_focus() -> Result<()> {
    let mut w = window()?;
    let before = w.state.board.layout();
    w.click(FLIGHT)?;
    assert_eq!(w.state.board.moving(), Some(0));
    w.press(Key::ArrowRight);
    w.press(Key::ArrowDown);
    assert_eq!(w.state.board.layout(), before);
    w.press(Key::Escape);
    assert_eq!(w.state.board.moving(), None);
    assert_eq!(w.state.commits, 0);
    w.press(Key::Space);
    assert_eq!(w.state.board.moving(), Some(0));
    w.press(Key::ArrowRight);
    w.press(Key::ArrowDown);
    w.press(Key::Space);
    assert_eq!(w.state.board.layout()[3], (0, 1, false));
    assert_eq!(w.state.commits, 1);
    w.press(Key::Space);
    w.press(Key::ArrowRight);
    w.press(Key::Space);
    assert_eq!(w.state.board.layout()[3], (0, 2, false));
    assert_eq!(w.state.commits, 2);
    Ok(())
}

/// <summary>置頂後不再提供移動把手，解除後在窄窗操作仍以同一欄號儲存。</summary>
#[test]
fn pin_reflow_and_reorder() -> Result<()> {
    let mut w = window()?;
    w.click("置頂 天氣")?;
    assert_eq!(w.state.board.layout()[0], (1, 0, true));
    assert!(w.rect("移動 天氣，空白鍵取放，方向鍵定位").is_err());
    let ids = w.state.ids;
    w.width = 360.;
    let from = w.rect(FLIGHT)?;
    let hotel = w.rect(HOTEL)?;
    assert!(hotel.top() > from.bottom() && from.right() <= 340.);
    assert_eq!(w.state.ids, ids);
    w.click("解除置頂 天氣")?;
    w.click(FLIGHT)?;
    w.press(Key::ArrowUp);
    w.press(Key::Space);
    assert_eq!(w.state.board.layout()[0], (0, 0, false));
    assert_eq!(w.state.commits, 3);
    Ok(())
}

/// <summary>只有已提交的變化進入環狀歷史。復原後分岔清掉尚未重做的舊版面。</summary>
#[test]
fn history_is_bounded_and_tracks_layout_only() -> Result<()> {
    let mut b = layout()?;
    let initial = b.layout();
    assert!(!b.can_undo());
    assert!(b.move_to(0, 2, 0)?);
    let moved = b.layout();
    assert!(!b.move_to(0, 2, 0)?);
    assert!(b.undo());
    assert_eq!(initial, b.layout());
    assert!(b.can_redo());
    assert!(b.redo());
    assert_eq!(moved, b.layout());
    assert!(b.reset());
    assert!(b.undo());
    assert!(b.pin(1, true)?);
    assert!(!b.can_redo());
    for i in 0..30 {
        assert!(b.move_to(0, i % 2, 0)?);
    }
    for _ in 0..15 {
        assert!(b.undo());
    }
    assert!(!b.undo());
    for _ in 0..15 {
        assert!(b.redo());
    }
    assert!(!b.redo());
    Ok(())
}

/// <summary>每欄可獨立覆寫外觀，跨欄後採用目的欄的色盤，結束後不影響同頁其他元件。</summary>
#[test]
fn independent_columns() -> Result<()> {
    let mut b = layout()?;
    b.set_palette(1, Some(Theme::Midnight.palette()))?;
    assert!(b.set_palette(3, None).is_err());
    let mut w = Window::new((b, [false; 4]), |(b, dark), page| {
        let before = page.palette().paper;
        page.board("scopes", b, |key, card| {
            dark[key] = card.palette().paper == Theme::Midnight.palette().paper;
            card.label("外觀");
        });
        assert_eq!(before, page.palette().paper);
    });
    assert_eq!(w.state.1, [false, false, true, false]);
    w.state.0.move_to(3, 1, 0)?;
    w.frame(vec![]);
    assert_eq!(w.state.1, [false, false, true, true]);
    w.state.0.set_palette(1, None)?;
    w.frame(vec![]);
    assert_eq!(w.state.1, [false; 4]);
    Ok(())
}

/// <summary>折為單欄後，保持按住貼近視窗下緣捲到原本不可見的分區。放開前不提交。</summary>
#[test]
fn scroll_while_dragging_to_hidden_column() -> Result<()> {
    let cards = std::array::from_fn::<_, 10, _>(|i| (i, format!("卡片{i}"), 0));
    let board = Board::new(["第一欄", "第二欄"], cards)?;
    let mut w = Window::new(board, |b, ui| {
        ui.board("long", b, |_, card| {
            card.label("保留捲動空間");
            card.native().add_space(35.);
        });
    });
    w.width = 360.;
    let start = w.rect("移動 卡片0，空白鍵取放，方向鍵定位")?.center();
    let down = egui::pos2(160., 793.);
    let mouse = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let before = w.state.layout();
    w.frame(vec![egui::Event::PointerMoved(start)]);
    w.frame(vec![mouse(start, true)]);
    w.frame(vec![egui::Event::PointerMoved(down)]);
    for _ in 0..330 {
        w.frame(vec![]);
    }
    assert_eq!(before, w.state.layout());
    assert_eq!(w.state.moving(), Some(0));
    assert!(w.rect("移動 卡片9，空白鍵取放，方向鍵定位")?.bottom() < 690.);
    let end = egui::pos2(160., 758.);
    w.frame(vec![egui::Event::PointerMoved(end)]);
    w.frame(vec![mouse(end, false)]);
    w.frame(vec![]);
    assert_eq!(w.state.layout()[9], (0, 1, false));
    Ok(())
}

/// <summary>MAN-22、MAN-U。跨欄操作使用相同的原生中斷矩陣，不可新增歷史或留下被抓起的卡片。</summary>
#[test]
fn interrupted_board_drag_cannot_move_a_card() -> Result<()> {
    for (button, events) in [
        (egui::PointerButton::Secondary, Vec::new()),
        (egui::PointerButton::Primary, vec![egui::Event::PointerGone]),
        (
            egui::PointerButton::Primary,
            vec![Window::<State>::key(Key::Tab, true)],
        ),
        (
            egui::PointerButton::Primary,
            vec![Window::<State>::key(Key::Escape, true)],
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
        let mut w = window()?;
        let before = w.state.board.layout();
        let from = w.rect(FLIGHT)?.center();
        let to = w.rect(HOTEL)?.center();
        w.interrupted_drag(from, to, button, events.clone());
        assert_eq!(w.state.commits, 0, "{button:?} {events:?}");
        assert_eq!(w.state.board.layout(), before);
        assert_eq!(w.state.board.moving(), None);
    }
    Ok(())
}
