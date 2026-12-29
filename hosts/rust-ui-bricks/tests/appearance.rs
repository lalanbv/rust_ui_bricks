//! 以真實控制項檢查外觀、讀屏資訊和跨斷點的輸入連續性。
mod support;
use rust_ui_bricks::{
    egui::{
        Key,
        accesskit::{Role, Toggled},
    },
    prelude::*,
    skin::Ink,
};
use support::{Result, Window};

/// <summary>用核心的線性亮度演算法驗證實際繪製的前景和底色。透明色不可直接通過。</summary>
#[test]
fn contrast_pairs() {
    let rgb = |ink: Ink| {
        assert_eq!(ink.a(), 255);
        Color::rgb(ink.r(), ink.g(), ink.b())
    };
    let mut minima = [21_f64; 7];
    let mut missed = Vec::new();
    for brand in BrandPreset::ALL {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let t = Palette::brand(brand, mode);
            for (i, (fg, bg, name)) in [
                (t.text, t.paper, "正文"),
                (t.dim, t.paper, "說明"),
                (t.marked, t.chosen, "圖示與選取"),
                (t.marked, t.paper, "分段選定"),
                (t.dim, t.neutral, "分段未選"),
                (t.on, t.blue, "主要動作"),
                (t.dim, t.faint, "輸入提示"),
            ]
            .into_iter()
            .enumerate()
            {
                let ratio = rgb(fg).contrast_ratio(rgb(bg)).unwrap_or_default();
                minima[i] = minima[i].min(ratio);
                if ratio < 4.5 {
                    missed.push((brand, mode, name, ratio));
                }
            }
        }
    }
    println!("36 組明暗色盤的七種前景最低對比 {minima:?}");
    assert!(missed.is_empty(), "{missed:?}");
}

#[derive(Default)]
struct Example {
    index: usize,
    value: i32,
    on: bool,
    changes: usize,
}
const LABELS: [&str; 6] = [
    "行程編排",
    "空間預約",
    "旅程偏好",
    "選擇日期",
    "卡片材質",
    "遠端預約",
];

/// <summary>同時掛載三種控制項，讓方向鍵和空白鍵必須正確分派。</summary>
fn draw(data: &mut Example, ui: &mut View<'_>) {
    if ui.segments(&LABELS, &mut data.index) {
        data.changes += 1;
    }
    ui.switch("接收提醒", &mut data.on);
    ui.stepper("份數", &mut data.value, 0..=1);
}

/// <summary>按鍵送到目前的輔助焦點，單列切雙列仍對應到同一個索引。</summary>
#[test]
fn keyboard_reflow() -> Result<()> {
    let mut w = Window::new(Example::default(), draw);
    w.width = 820.;
    w.click(LABELS[1])?;
    w.width = 390.;
    let first = w.rect(LABELS[1])?;
    assert!(first.bottom() < w.rect(LABELS[4])?.top());
    for (key, expected) in [
        (Key::ArrowDown, 4),
        (Key::ArrowLeft, 3),
        (Key::ArrowUp, 0),
        (Key::End, 5),
        (Key::ArrowRight, 0),
        (Key::ArrowLeft, 5),
        (Key::Home, 0),
    ] {
        w.press(key);
        assert_eq!(w.state.index, expected, "{key:?}");
        let tree = w
            .frame(vec![])
            .platform_output
            .accesskit_update
            .ok_or("無焦點")?;
        let selected = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.is_selected() == Some(true))
            .collect::<Vec<_>>();
        assert_eq!(selected.len(), 1);
        assert_eq!(
            selected[0].0,
            tree.focus,
            "{key:?} {:?}",
            tree.nodes
                .iter()
                .find(|(id, _)| *id == tree.focus)
                .and_then(|(_, n)| n.label())
        );
        assert_eq!(selected[0].1.label(), Some(LABELS[expected]));
        assert_eq!(selected[0].1.position_in_set(), Some(expected + 1));
    }
    assert_eq!(w.state.changes, 8);
    assert!(!w.state.on);
    Ok(())
}

/// <summary>切換狀態與邊界停用對輔助技術可見，重複點擊不可越界。</summary>
#[test]
fn disabled_and_toggled() -> Result<()> {
    let mut w = Window::new(Example::default(), draw);
    w.click("接收提醒")?;
    w.click("增加份數")?;
    w.click("增加份數")?;
    let tree = w
        .frame(vec![])
        .platform_output
        .accesskit_update
        .ok_or("無節點")?;
    let entry = |label: &str| {
        tree.nodes
            .iter()
            .find(|(_, n)| n.label() == Some(label))
            .map(|(_, n)| n)
    };
    let switch = entry("接收提醒").ok_or("缺少開關")?;
    assert_eq!(switch.role(), Role::Switch);
    assert_eq!(switch.toggled(), Some(Toggled::True));
    assert!(entry("增加份數").ok_or("缺少增加鍵")?.is_disabled());
    assert!(!entry("減少份數").ok_or("缺少減少鍵")?.is_disabled());
    assert_eq!(w.state.value, 1);
    w.click("減少份數")?;
    assert_eq!(w.state.value, 0);
    Ok(())
}

/// <summary>欄位可單獨水平捲動，操作分頁無須先水平捲到最後一欄。</summary>
#[test]
fn pagination_stays_in_view() -> Result<()> {
    let mut w = Window::new(Table::<3>::new(1), |table, ui| {
        let data = [["京", "早", "1"], ["南", "晚", "2"]].map(|row| row.map(Cell::text));
        ui.card("table", |card| {
            card.table(&["城市", "時段", "人數"], &data, table);
        });
    });
    w.width = 320.;
    assert!(w.rect("下一頁")?.right() <= 320. - 12. - 19.);
    w.click("下一頁")?;
    assert_eq!(w.state.pagination().page_index, 1);
    w.width = 980.;
    w.click("上一頁")?;
    assert_eq!(w.state.pagination().page_index, 0);
    Ok(())
}
