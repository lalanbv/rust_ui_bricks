//! 從套件公開入口送入真實的版面、指標與鍵盤事件，覆蓋四種資訊卡。
use rust_ui_bricks::{
    egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2},
    prelude::*,
    skin,
};

struct Page {
    ctx: egui::Context,
    theme: Theme,
    width: f32,
    currency: CurrencySwapSpec<'static>,
    menu: ContextMenuSpec<'static>,
    trend: PriceTrendCardSpec<'static>,
    days: Vec<(&'static str, &'static str)>,
    labels: Vec<(String, Rect)>,
    forecast: Vec<usize>,
    actions: Vec<usize>,
    picked: Vec<usize>,
    edge: f32,
}

impl Page {
    /// <summary>使用相同的卡片資料驗證不同欄寬，不載入範例的行程或外部服務。</summary>
    fn new() -> Result<Self, &'static str> {
        let ctx = egui::Context::default();
        skin::fonts(&ctx);
        ctx.enable_accesskit();
        let mut page = Self {
            ctx,
            theme: Theme::Frost,
            width: 310.,
            currency: CurrencySwapSpec {
                mount: MountId::from_raw(1).ok_or("掛載")?,
                from_label: "公尺",
                from_amount: "1,500",
                to_label: "公里",
                to_amount: "1.5",
                swapped: false,
            },
            menu: ContextMenuSpec {
                mount: MountId::from_raw(2).ok_or("掛載")?,
                items: &[
                    ("出發", SemanticTone::Accent),
                    ("放棄", SemanticTone::Danger),
                    ("取消", SemanticTone::Danger),
                ],
                active_index: Some(0),
            },
            trend: PriceTrendCardSpec {
                title: "用電曲線",
                current_value: "88 kW",
                delta_label: "負載上升",
                points: &[0, 88, u16::MAX, 88, 0],
                highlight_index: 3,
            },
            days: vec![
                ("甲", "12°"),
                ("乙", "0°"),
                ("丙", "-9°"),
                ("丁", "-1°"),
                ("戊", "8°"),
                ("己", "11°"),
                ("庚", "13°"),
            ],
            labels: vec![],
            forecast: vec![],
            actions: vec![],
            picked: vec![],
            edge: 0.,
        };
        page.frame(vec![]);
        page.frame(vec![]);
        Ok(page)
    }
    /// <summary>每次從卡片回傳值記錄實際結果。多次排版時只記錄此次使用者輸入。</summary>
    fn frame(&mut self, events: Vec<Event>) {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.width, 1800.))),
            events,
            ..Default::default()
        };
        let out = self.ctx.run(raw, |ctx| {
            show(ctx, &mut self.theme, |page| {
                let w = WeatherCardSpec {
                    temperature_text: "-13°",
                    location_summary: "測試觀測站",
                    forecast_days: &self.days,
                };
                if let Some(i) = page.weather_card(
                    &w,
                    WeatherIcon::Cloud,
                    &[WeatherIcon::Snow, WeatherIcon::Rain],
                ) {
                    self.forecast.push(i);
                }
                page.currency_swap(&mut self.currency);
                if let Some(i) = page.price_trend_card(&mut self.trend) {
                    self.picked.push(i);
                }
                if let Some(i) = page.context_menu_card(&self.menu, &[Icon::Ticket]) {
                    self.actions.push(i);
                }
                self.edge = page.native().min_rect().bottom();
            })
        });
        self.labels.clear();
        for item in out.shapes {
            if let egui::Shape::Text(t) = item.shape {
                self.labels.push((
                    t.galley.text().into(),
                    Rect::from_min_size(t.pos, t.galley.size()),
                ));
            }
        }
    }
    /// <summary>從實際繪製的文字定位，缺項要明確回報。</summary>
    fn find(&self, label: &str) -> Result<Rect, String> {
        self.labels
            .iter()
            .find(|(s, _)| s == label)
            .map(|(_, r)| *r)
            .ok_or_else(|| format!("找不到 {label}"))
    }
    /// <summary>先移入，再在相同的位置按下和放開。</summary>
    fn click(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.frame(vec![]);
    }
    /// <summary>重播方向鍵、端點與鍵盤啟動。</summary>
    fn key(&mut self, key: Key) {
        self.frame(
            [true, false]
                .map(|pressed| Event::Key {
                    key,
                    pressed,
                    repeat: false,
                    physical_key: None,
                    modifiers: Modifiers::NONE,
                })
                .to_vec(),
        );
        self.frame(vec![]);
    }
}

/// <summary>預報折行與圖示缺省不應截斷日期。窄窗與較寬容器之間切換，原始序號不變。</summary>
#[test]
fn forecast_wraps_and_keeps_all_days() -> Result<(), String> {
    let mut p = Page::new()?;
    for width in [232., 288., 310., 390., 520., 1080.] {
        p.width = width;
        p.frame(vec![]);
        p.frame(vec![]);
        let end = p.find("庚")?;
        assert!(p.find("13°")?.bottom() < p.find("公尺")?.top());
        assert_eq!(end.top() == p.find("甲")?.top(), width >= 462.);
        p.click(end.center());
    }
    assert_eq!(p.forecast, [6; 6]);
    p.days.clear();
    p.frame(vec![]);
    assert!(p.find("甲").is_err());
    assert!(p.find("測試觀測站")?.bottom() < p.find("公尺")?.top());
    Ok(())
}

/// <summary>交換方向後重新排版，按空白鍵可換回原方向。危險項只回報被點擊的那一項。</summary>
#[test]
fn swap_reflows_and_intents_are_isolated() -> Result<(), String> {
    let mut p = Page::new()?;
    let start = p.find("公尺")?;
    let end = p.find("1.5")?;
    p.click(pos2(p.width / 2., (start.center().y + end.center().y) / 2.));
    assert!(p.currency.swapped);
    assert!(p.find("公里")?.left() < p.find("公尺")?.left());
    p.width = 520.;
    p.frame(vec![]);
    p.key(Key::Space);
    assert!(!p.currency.swapped);
    p.click(p.find("放棄")?.center());
    assert_eq!(p.actions, [1]);
    p.menu.mount = MountId::INVALID;
    p.currency.mount = MountId::SENTINEL;
    p.frame(vec![]);
    p.click(p.find("取消")?.center());
    p.click(pos2(p.width / 2., p.find("公尺")?.center().y + 15.));
    assert_eq!(p.actions, [1]);
    assert!(!p.currency.swapped);
    Ok(())
}

/// <summary>可用鍵盤遍歷趨勢原始索引，空值、常數、超密採樣和資料縮短也能處理。</summary>
#[test]
fn trend_responds_to_pointer_and_keyboard() -> Result<(), String> {
    let mut p = Page::new()?;
    let y = p.find("用電曲線")?.center().y + 59.;
    p.click(pos2(155., y));
    p.key(Key::ArrowRight);
    p.key(Key::ArrowRight);
    p.key(Key::Home);
    p.key(Key::End);
    p.key(Key::ArrowLeft);
    assert_eq!(p.picked, [2, 3, 4, 0, 4, 3]);
    p.trend.points = &[9];
    p.frame(vec![]);
    assert_eq!(p.trend.highlight_index, 0);
    p.trend.points = &[7; 4096];
    p.frame(vec![]);
    // 從卡片右緣扣掉繪圖留白，精確點到 4096 筆資料中最後一個樣本。
    let right = p.width - 12. - ((p.width - 24.) / 9.).floor();
    p.click(pos2(right, y));
    assert_eq!(p.trend.highlight_index, 4095);
    let count = p.picked.len();
    p.trend.points = &[];
    p.frame(vec![]);
    assert!(p.find("尚無資料").is_ok());
    p.click(pos2(155., y));
    assert_eq!(p.picked.len(), count);
    Ok(())
}

/// <summary>同一欄寬下切換四個主題。超長內容不能越界，空選單不應佔用空白區。</summary>
#[test]
fn long_labels_and_empty_menu_stay_inside_parent() -> Result<(), String> {
    let mut p = Page::new()?;
    let long = "這是一個超過任何一個欄位可容納範圍的長名稱，字型寬度不應影響相鄰資料";
    p.menu.items = &[
        ("作業指示", SemanticTone::Info),
        ("提醒", SemanticTone::Warning),
        ("完成", SemanticTone::Success),
    ];
    p.currency.to_label = long;
    p.currency.from_label = long;
    p.currency.to_amount = "-9,223,372,036,854.775808";
    p.trend.title = long;
    p.trend.delta_label = long;
    p.trend.current_value = long;
    for theme in Theme::ALL {
        p.theme = theme;
        for width in [226., 250., 310., 415., 812.] {
            p.width = width;
            p.frame(vec![]);
            for (label, r) in &p.labels {
                assert!(
                    r.left() >= 19. && r.right() <= width - 19.,
                    "{theme:?} {width} {label} {r:?}"
                );
            }
        }
    }
    let bottom = p.edge;
    p.menu.items = &[];
    p.frame(vec![]);
    assert!(bottom - p.edge >= 155.);
    Ok(())
}

// 直接引用交給新專案的程式，避免測試與範本各自維護一份費用計算。
#[path = "../examples/bento_start.rs"]
mod starter;

/// <summary>實際範本的頁籤、折線、收藏和總價互相連動，切換貨幣後保留兩個原始金額。</summary>
#[test]
fn standalone_itinerary_keeps_a_single_quote() -> Result<(), String> {
    let ctx = egui::Context::default();
    skin::fonts(&ctx);
    let mut page = starter::trip_page()?;
    let mut theme = Theme::Frost;
    let mut frame = |width, events| {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 2200.))),
            events,
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| show(ctx, &mut theme, &mut page));
        let mut labels = vec![];
        for shape in output.shapes {
            if let egui::Shape::Text(t) = shape.shape {
                assert!(
                    t.pos.x >= -1. && t.pos.x + t.galley.size().x <= width + 1.,
                    "{} {width}",
                    t.galley.text()
                );
                labels.push((t.galley.text().to_owned(), t.pos + t.galley.size() / 2.));
            }
        }
        labels
    };
    for width in [360., 720., 816., 1120.] {
        frame(width, vec![]);
        let labels = frame(width, vec![]);
        for expected in ["¥4,248", "84,960", "12/24 · ¥1,924", "收藏行程", "-3°"] {
            assert!(
                labels.iter().any(|(s, _)| s == expected),
                "{width} 缺少 {expected}"
            );
        }
    }
    let mut labels = frame(1120., vec![]);
    for (control, expected) in [
        ("海岸漫遊", "¥3,560"),
        ("+", "¥5,340"),
        ("直飛航班", "¥4,740"),
        ("日價", "¥4,320"),
        ("換算", "86,400"),
        ("收藏行程", "取消收藏"),
        ("還原人數與航班偏好", "¥3,280"),
        ("極光之夜", "¥6,040"),
        ("海岸漫遊", "取消收藏"),
    ] {
        let center = |name: &str| {
            labels
                .iter()
                .find(|(s, _)| s == name)
                .map(|(_, p)| *p)
                .ok_or_else(|| format!("找不到{name}"))
        };
        let pos = match control {
            "日價" => {
                let t = center("近 7 日票價趨勢")?;
                pos2(t.x - 20., t.y + 62.)
            }
            "換算" => {
                let l = center("人民幣")?;
                let r = center("示範換算 · 日元")?;
                pos2((l.x + r.x) / 2. + 20., l.y + 15.)
            }
            _ => center(control)?,
        };
        frame(1120., vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                1120.,
                vec![Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        labels = frame(1120., vec![]);
        assert!(
            labels.iter().any(|(s, _)| s == expected),
            "{control} 後找不到 {expected}，{labels:?}"
        );
        if control == "換算" {
            let x = |n: &str| {
                labels
                    .iter()
                    .find(|(s, _)| s == n)
                    .map(|(_, p)| p.x)
                    .ok_or("換算欄遺失")
            };
            assert!(x("86,400")? < x("4,320")?);
        }
    }
    Ok(())
}
