//! 將本檔複製到新專案的 src/main.rs，替換行程資料就能使用。
use rust_ui_bricks::prelude::*;

/// <summary>導覽和輪播讀寫同一筆選取狀態。預算摘要只依應用資料計算。</summary>
pub(crate) fn trip_page() -> Result<impl FnMut(&mut View<'_>), &'static str> {
    let tabs = [
        NavItem::new(Icon::Calendar, "冬日雪山"),
        NavItem::new(Icon::Calendar, "海岸漫遊"),
        NavItem::new(Icon::Calendar, "極光之夜"),
    ];
    let scenes = [
        Slide::new(Cover::Snow, "雪山", "6 天 5 晚"),
        Slide::new(Cover::Sea, "海岸", "4 天 3 晚"),
        Slide::new(Cover::Aurora, "極光", "7 天 6 晚"),
    ];
    let mut trip = 0;
    let mut day = 6;
    let mut swapped = false;
    let mut saved = [false; 3];
    let travel_days = [
        "12/18", "12/19", "12/20", "12/21", "12/22", "12/23", "12/24",
    ];
    let fares = [
        [1650, 1705, 1792, 1748, 1825, 1880, 1924],
        [1440, 1503, 1495, 1580, 1550, 1600, 1580],
        [2820, 2810, 2710, 2720, 2580, 2510, 2630],
    ];
    let weather = [
        (
            "雪山 · 小雪",
            "-3°",
            WeatherIcon::Snow,
            [
                ("週四", "-2°"),
                ("週五", "0°"),
                ("週六", "-5°"),
                ("週日", "1°"),
            ],
        ),
        (
            "海岸 · 晴",
            "21°",
            WeatherIcon::Sun,
            [
                ("週四", "22°"),
                ("週五", "21°"),
                ("週六", "23°"),
                ("週日", "19°"),
            ],
        ),
        (
            "營地 · 多雲",
            "-8°",
            WeatherIcon::Cloud,
            [
                ("週四", "-6°"),
                ("週五", "-9°"),
                ("週六", "-7°"),
                ("週日", "-8°"),
            ],
        ),
    ];
    // 這裡僅使用固定示範比例。以元為單位的人民幣 1 元對應日元 20 元。
    let rate = ExchangeRate::new(1, 20).ok_or("換算比例無效")?;
    let exchange_id = MountId::from_raw(1).ok_or("換算卡識別無效")?;
    let menu_id = MountId::from_raw(2).ok_or("操作列識別無效")?;

    let mut guests = 2;
    let mut direct = true;
    let mut notices = Notices::default();
    // 範例金額均為整數。畫面標題、換算和明細使用相同的千分位格式。
    let amount = |n: i32| {
        AmountText::new(i64::from(n), 0).map_or_else(|| n.to_string(), |v| v.as_str().to_owned())
    };
    Ok(move |page: &mut View<'_>| {
        match page.top_bar(NavBar::new("澄序", &tabs, trip)) {
            Some(NavAction::Section(i)) => {
                trip = i;
            }
            Some(NavAction::Home) => {
                trip = 0;
            }
            _ => {}
        }
        page.intro(
            "澄序旅遊",
            "我的旅程",
            "選擇行程或滑動風景圖，查看同行旅費。",
        );
        page.bento("trip", |i, col| match i {
            0 => {
                col.card("options", |ui| {
                    ui.title("出行偏好");
                    ui.stepper("同行人數", &mut guests, 1..=8);
                    ui.switch("直飛航班", &mut direct);
                    ui.note("直飛每人加 ¥200");
                });
                let (location_summary, temperature_text, icon, days) = weather[trip];
                let report = WeatherCardSpec {
                    location_summary,
                    temperature_text,
                    forecast_days: &days,
                };
                if let Some(i) = col.weather_card(
                    &report,
                    icon,
                    &[icon, WeatherIcon::Cloud, icon, WeatherIcon::Sun],
                ) {
                    notices.push(format!(
                        "{} · {} {}",
                        tabs[trip].label, days[i].0, days[i].1
                    ));
                }
            }
            1 => {
                col.carousel(&scenes, &mut trip);
                let mut trend = PriceTrendCardSpec {
                    title: "近 7 日票價趨勢",
                    points: &fares[trip],
                    highlight_index: day,
                    current_value: &format!(
                        "{} · ¥{}",
                        travel_days[day],
                        amount(i32::from(fares[trip][day]))
                    ),
                    delta_label: "點選折線可比較不同日期的旅費",
                };
                if let Some(i) = col.price_trend_card(&mut trend) {
                    day = i;
                }
            }
            _ => {
                let fare = i32::from(fares[trip][day]) + if direct { 200 } else { 0 };
                let total = fare * guests;
                let formatted = amount(total);
                col.card("quote", |ui| {
                    ui.badge("往返預估");
                    ui.title(&format!("{} · {}", tabs[trip].label, travel_days[day]));
                    ui.metric(&format!("¥{formatted}"));
                    if ui.button("查看明細") {
                        notices.push(format!(
                            "每人 ¥{} × {guests} 人，共 ¥{formatted}",
                            amount(fare)
                        ));
                    }
                });
                if let Some(yen) = rate
                    .convert(i64::from(total))
                    .and_then(|n| AmountText::new(n, 0))
                {
                    let mut amounts = CurrencySwapSpec {
                        mount: exchange_id,
                        from_label: "人民幣",
                        from_amount: &formatted,
                        to_label: "示範換算 · 日元",
                        to_amount: yen.as_str(),
                        swapped,
                    };
                    col.currency_swap(&mut amounts);
                    swapped = amounts.swapped;
                }
                let list = ContextMenuSpec {
                    mount: menu_id,
                    active_index: None,
                    items: &[
                        (
                            if saved[trip] {
                                "取消收藏"
                            } else {
                                "收藏行程"
                            },
                            SemanticTone::Neutral,
                        ),
                        ("還原人數與航班偏好", SemanticTone::Danger),
                    ],
                };
                match col.context_menu_card(&list, &[Icon::Records, Icon::Settings]) {
                    Some(0) => {
                        saved[trip] = !saved[trip];
                    }
                    Some(1) => {
                        guests = 2;
                        direct = true;
                        notices.push("已還原出行偏好");
                    }
                    _ => {}
                }
            }
        });
        page.notices(&mut notices);
    })
}

/// <summary>正常開窗與視覺回歸共用一份畫面，所有資料僅在當次執行中存在。</summary>
#[cfg(not(test))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    if let Some(flag) = args.next() {
        if flag != "--capture" || args.len() != 1 {
            return Err("請使用 --capture 和新的 PNG 檔名".into());
        }
        return rust_ui_bricks::snapshot(args.next().ok_or("缺少路徑")?, [1120, 760], trip_page()?);
    }
    run("我的旅程", trip_page()?)?;
    Ok(())
}
