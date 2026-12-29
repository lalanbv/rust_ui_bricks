//! 從外部專案可使用的入口核對視窗、導覽和分欄。所有操作送入實際介面事件。
use rust_ui_bricks::{
    egui::{self, Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2},
    prelude::*,
    skin,
};
const LINKS: [NavItem; 4] = [
    NavItem::new(Icon::Dashboard, "首頁"),
    NavItem::new(Icon::Calendar, "月曆"),
    NavItem::new(Icon::Records, "預約紀錄"),
    NavItem::new(Icon::Settings, "設定中心"),
];
struct Example {
    ctx: egui::Context,
    width: f32,
    scale: f32,
    theme: Theme,
    current: usize,
    actions: Vec<NavAction>,
    labels: Vec<(String, Rect)>,
    columns: Vec<Rect>,
    body_clicks: usize,
}
impl Example {
    /// <summary>用實際系統字型載入初始頁面。</summary>
    fn new(width: f32) -> Self {
        let ctx = egui::Context::default();
        skin::fonts(&ctx);
        let mut this = Self {
            ctx,
            width,
            scale: 1.,
            theme: Theme::Frost,
            current: 0,
            actions: Vec::new(),
            labels: Vec::new(),
            columns: Vec::new(),
            body_clicks: 0,
        };
        for _ in 0..2 {
            this.frame(vec![]);
        }
        this
    }
    /// <summary>記錄的座標皆來自排版與文字繪製結果，不以預期位置代替實際量測。</summary>
    fn frame(&mut self, events: Vec<Event>) {
        let mut input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.width, 540.))),
            ..Default::default()
        };
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(self.scale);
        let out = self.ctx.run(input, |ctx| {
            show(ctx, &mut self.theme, |page| {
                self.columns.clear();
                let bar = NavBar::new("鏽磚", &LINKS, self.current)
                    .commands()
                    .account("海岸設計室");
                if let Some(action) = page.top_bar(bar) {
                    self.actions.push(action);
                    match action {
                        NavAction::Home => {
                            self.current = 0;
                            page.scroll_to_top();
                        }
                        NavAction::Section(i) => {
                            self.current = i;
                        }
                        _ => {}
                    }
                }
                page.intro(
                    "原生視窗",
                    "工作區標題",
                    "窄視窗中的說明文字應自動換行，不會覆蓋主題控制項或延伸到行外。",
                );
                page.themes();
                page.bento("tiles", |i, col| {
                    let area = col.native().available_rect_before_wrap();
                    col.card(i, |ui| {
                        ui.title(["甲卡", "乙卡", "丙卡"][i]);
                        if i == 1 {
                            ui.note("較高的卡片");
                        }
                    });
                    self.columns.push(Rect::from_min_max(
                        area.min,
                        pos2(area.right(), col.native().min_rect().bottom()),
                    ));
                });
                for _ in 0..20 {
                    if page.button("背景動作") {
                        self.body_clicks += 1;
                    }
                }
            })
        });
        self.labels.clear();
        for clipped in out.shapes {
            if let egui::Shape::Text(shape) = clipped.shape {
                let rect = Rect::from_min_size(shape.pos, shape.galley.size());
                if rect.intersects(clipped.clip_rect) {
                    self.labels.push((shape.galley.text().into(), rect));
                }
            }
        }
    }
    /// <summary>依照畫面文字尋找目前可見控制項。</summary>
    fn locate(&self, name: &str) -> Result<Rect, String> {
        self.labels
            .iter()
            .find(|(s, _)| s == name)
            .map(|(_, r)| *r)
            .ok_or_else(|| format!("找不到 {name}，畫面為 {:?}", self.labels))
    }
    /// <summary>依序送入指標位置與按鍵，再等待彈出選單定位。</summary>
    fn click(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos: p,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers::NONE,
            }]);
        }
        for _ in 0..3 {
            self.frame(vec![]);
        }
    }
    /// <summary>點擊一個可見的文字按鈕。</summary>
    fn activate(&mut self, label: &str) -> Result<(), String> {
        let pos = self.locate(label)?.center();
        self.click(pos);
        Ok(())
    }
}
/// <summary>在設計稿寬度精確核對欄邊界與第一列頂端。切換視窗比例後仍以同一邏輯尺寸排版。</summary>
#[test]
fn reference_width_and_breakpoints() -> Result<(), String> {
    let mut app = Example::new(1180.);
    for scale in [1., 1.25, 2.] {
        app.scale = scale;
        for width in [
            320., 360., 450., 535., 536., 539., 540., 551., 552., 599., 600., 720., 783., 784.,
            815., 816., 1000., 1180., 1512.,
        ] {
            app.width = width;
            app.frame(vec![]);
            app.frame(vec![]);
            assert_eq!(app.columns.len(), 3);
            let [a, b, c] = [app.columns[0], app.columns[1], app.columns[2]];
            for (name, r) in &app.labels {
                assert!(
                    r.left() >= -1. && r.right() <= width + 1.,
                    "{scale} {width} {name} {r:?}"
                );
            }
            if width == 1180. {
                assert_eq!([a.left(), b.left(), c.left()], [20., 306., 733.]);
                assert_eq!([a.width(), b.width(), c.width()], [270., 411., 427.]);
            }
            // 窄窗每邊 12 點。兩欄各需 248 點，中間另留 16 點。
            if width < 536. {
                assert!(a.bottom() < b.top() && b.bottom() < c.top());
            } else if width < 816. {
                assert_eq!(a.top(), b.top());
                assert!(c.top() > b.bottom());
                assert_eq!(c.width(), width - if width < 600. { 24. } else { 40. });
            } else {
                assert_eq!(a.top(), c.top());
                assert!(a.right() < b.left() && b.right() < c.left());
            }
            assert!(app.locate("紫韻通透")?.bottom() < a.top());
        }
    }
    Ok(())
}
/// <summary>窄窗可透過同一個選單前往任意頁籤，緊湊按鈕仍可開啟命令與帳戶。</summary>
#[test]
fn mobile_menu_and_theme() -> Result<(), String> {
    let mut app = Example::new(360.);
    assert!(app.locate("預約紀錄").is_err());
    app.activate("首頁")?;
    app.activate("預約紀錄")?;
    assert_eq!(app.current, 2);
    app.activate("深空冰川")?;
    assert_eq!(app.theme, Theme::Midnight);
    app.click(pos2(284., 32.));
    app.click(pos2(332., 32.));
    assert_eq!(
        app.actions,
        [
            NavAction::Section(2),
            NavAction::Commands,
            NavAction::Account
        ]
    );
    app.activate("預約紀錄")?;
    app.activate("月曆")?;
    assert_eq!(app.current, 1);
    app.width = 1180.;
    app.frame(vec![]);
    app.activate("設定中心")?;
    assert_eq!(app.current, 3);
    Ok(())
}
/// <summary>捲動到底，頂部按鈕仍可用，按下不會觸發下方控制項。點品牌後第一列重新可見。</summary>
#[test]
fn pinned_bar_does_not_leak_clicks() -> Result<(), String> {
    let mut app = Example::new(1180.);
    let initial = app.locate("設定中心")?;
    app.frame(vec![
        Event::PointerMoved(pos2(580., 421.)),
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., -1900.),
            modifiers: Modifiers::NONE,
        },
    ]);
    for _ in 0..45 {
        app.frame(vec![]);
    }
    assert!(app.locate("工作區標題").is_err());
    assert_eq!(app.locate("設定中心")?, initial);
    app.activate("設定中心")?;
    app.activate("快速命令")?;
    app.activate("海岸設計室")?;
    app.activate("鏽磚")?;
    for _ in 0..45 {
        app.frame(vec![]);
    }
    assert!(app.locate("工作區標題")?.top() > 65.);
    assert_eq!(
        app.actions,
        [
            NavAction::Section(3),
            NavAction::Commands,
            NavAction::Account,
            NavAction::Home
        ]
    );
    assert_eq!(app.body_clicks, 0);
    Ok(())
}
/// <summary>權重懸殊、含零、空列及尾列只有單一項目時，所有欄位都受容器邊界保護。</summary>
#[test]
fn extreme_weights_and_last_row() {
    let ctx = egui::Context::default();
    skin::fonts(&ctx);
    let mut columns = Vec::new();
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(840., 1500.))),
        ..Default::default()
    };
    let _ = ctx.run(raw, |ctx| {
        show(ctx, &mut Theme::Frost, |ui| {
            columns.clear();
            ui.weighted_grid("none", &[], 240, |_, _| {
                columns.push(-1.);
            });
            ui.weighted_grid("values", &[0, 1, 65535, 0], 240, |_, col| {
                columns.push(col.native().available_width());
                col.label("項目");
            });
        })
    });
    assert_eq!(columns, [240., 240., 288., 800.]);
}

/// <summary>長標題需留出足夠的自動行高。從三欄折成一欄再展開，焦點應跟隨原本的輸入欄位。</summary>
#[test]
fn reflow_keeps_the_same_field_focused() -> Result<(), String> {
    let ctx = egui::Context::default();
    skin::fonts(&ctx);
    let mut values = [String::new(), String::new(), String::new()];
    let title =
        "標題很長時，文字應該留在主題按鈕旁邊或換到下一行，切換寬度也能使用相同的輸入欄位。"
            .repeat(2);
    let mut frame = |width, events| {
        let raw = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 1700.))),
            ..Default::default()
        };
        let result = ctx.run(raw, |ctx| {
            show(ctx, &mut Theme::Frost, |page| {
                page.intro("工作區", &title, "輸入代碼");
                page.themes();
                page.bento("cards", |i, col| {
                    col.card("entry", |ui| {
                        ui.input("value", "代碼", &mut values[i]);
                    });
                });
            })
        });
        let mut fields = Vec::new();
        let mut heading = Rect::NOTHING;
        let mut picker = Rect::NOTHING;
        for clipped in result.shapes {
            if let egui::Shape::Text(t) = clipped.shape {
                let r = Rect::from_min_size(t.pos, t.galley.size());
                match t.galley.text() {
                    "代碼" => {
                        fields.push(r.center());
                    }
                    "冰川清透" => {
                        picker = r;
                    }
                    s if s == title => {
                        heading = r;
                    }
                    _ => {}
                }
            }
        }
        assert!(heading.is_positive() && picker.is_positive());
        assert!(
            !heading.intersects(picker),
            "重疊 {width} {heading:?} {picker:?}"
        );
        assert!(
            fields
                .iter()
                .all(|p| p.y > heading.bottom().max(picker.bottom()))
        );
        fields
    };
    frame(1180., vec![]);
    let points = frame(1180., vec![]);
    let pos = *points.get(2).ok_or("第三個輸入框未顯示")?;
    frame(1180., vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(
            1180.,
            vec![Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    for (width, s) in [(1180., "a"), (360., "b"), (720., "c"), (1180., "d")] {
        frame(width, vec![]);
        frame(width, vec![Event::Text(s.into())]);
    }
    assert_eq!(values, ["", "", "abcd"]);
    Ok(())
}
