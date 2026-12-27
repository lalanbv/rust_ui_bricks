//! 原生偏好表單。直接引用一個套件即可重用三欄、主題、輸入行為與通知。
use rust_ui_bricks::prelude::*;

/// <summary>鍵相同才是同一筆資料，篩選同名站點時保留次要說明。</summary>
const STOPS: [ComboboxOption<'static>; 4] = [
    ComboboxOption {
        id: 10,
        label: "南站",
        secondary: "南區",
        enabled: true,
    },
    ComboboxOption {
        id: 20,
        label: "北站",
        secondary: "河東區",
        enabled: true,
    },
    ComboboxOption {
        id: 30,
        label: "北站",
        secondary: "山城區（暫停服務）",
        enabled: false,
    },
    ComboboxOption {
        id: 40,
        label: "北站",
        secondary: "港區",
        enabled: true,
    },
];

/// <summary>表單狀態只建立一次。範例將確認結果留在記憶體中，關窗後即清除。</summary>
pub(crate) fn preferences() -> Result<impl FnMut(&mut View<'_>), &'static str> {
    let mut from = Picker::new(10);
    let mut to = Picker::new(40);
    let mut time = TimePickerEngine::new(9, 30, 0, true).map_err(|e| e.code)?;
    time.minute_step = 5;
    time.show_seconds = false;
    let price = RangeSliderEngine::new(0, 6000, 100, 500, 1200, 4200).map_err(|e| e.code)?;
    let mut rating = RateEngine::new(5, true, true).map_err(|e| e.code)?;
    rating.select_tenths(40);
    let mut tags = TagEditor::<4>::default();
    tags.add("山景").map_err(|e| e.code)?;
    tags.add("近車站").map_err(|e| e.code)?;
    let mut ids = rust_ui_bricks::tokens::IdAllocator::new();
    let mut guests =
        NumberState::from_range(ids.next_id().map_err(|e| e.code)?, "同行人數", 2, 1..=8, 1)
            .map_err(|e| e.code)?;
    let mut seat = SegmentState::from_labels(
        ids.next_id().map_err(|e| e.code)?,
        &["靠窗", "中間", "走道"],
        0,
    )
    .map_err(|e| e.code)?;
    let mut price =
        RangeState::from_engine(ids.next_id().map_err(|e| e.code)?, "每晚房價（元）", price)
            .map_err(|e| e.code)?;
    let mut rating =
        RatingState::from_engine(ids.next_id().map_err(|e| e.code)?, "住客評價", rating)
            .map_err(|e| e.code)?;
    let mut direct = true;
    let mut breakfast = true;
    let mut notify = Checked::On;
    let mut memo = String::new();
    let mut summary = None::<String>;
    let mut notices = Notices::default();
    Ok(move |page: &mut View<'_>| {
        page.intro(
            "鏽磚  /  我的旅程",
            "旅程偏好",
            "設定接駁與住宿條件，確認後可在這裡查看上次選擇。",
        );
        page.weighted_grid("journey", &[315, 375, 340], 290, |index, col| match index {
            0 => {
                col.card("route", |ui| {
                    ui.section(Icon::Ticket, "接駁路線");
                    ui.label("出發站");
                    ui.combobox("start", "搜尋站名或地區", &mut from, &STOPS);
                    ui.label("抵達站");
                    ui.select("end", "目的地", &mut to, &STOPS);
                    if ui.number_stepper(&mut guests).is_err() {
                        ui.note("請重新選擇人數");
                    }
                });
                col.card("depart", |ui| {
                    ui.section(Icon::Calendar, "出發時間");
                    ui.time_picker("depart", &mut time);
                    ui.switch("只看直達車", &mut direct);
                });
            }
            1 => {
                col.card("hotel", |ui| {
                    ui.section(Icon::Office, "住宿條件");
                    if ui.range_field(&mut price).is_err() {
                        ui.note("請重新選擇價格區間");
                    }
                    ui.divider();
                    ui.label(&format!(
                        "住客評價    {:.1} 分以上",
                        f32::from(rating.value_tenths()) / 10.
                    ));
                    if ui.rating_field(&mut rating).is_err() {
                        ui.note("請重新選擇評價");
                    }
                    ui.switch("包含早餐", &mut breakfast);
                });
                col.card("tags", |ui| {
                    ui.section(Icon::Tiles, "自訂標籤");
                    ui.tag_input("tags", "輸入後按確認鍵", &mut tags);
                    ui.note(&format!("已加入 {} / 4 項偏好", tags.values().len()));
                });
            }
            _ => {
                col.card("notes", |ui| {
                    ui.section(Icon::Person, "旅客需求");
                    ui.label("座位偏好");
                    if ui.segmented_control("座位偏好", &mut seat).is_err() {
                        ui.note("請重新選擇座位");
                    }
                    ui.textarea("memo", "其他需求", &mut memo, 3, 120);
                    ui.checkbox("出發前提醒我", &mut notify);
                    ui.divider();
                    let valid = from.can_submit(&STOPS)
                        && to.can_submit(&STOPS)
                        && from.confirmed() != to.confirmed();
                    if !valid {
                        ui.note("請先確認兩個不同的站點");
                    }
                    let w = ui.native().available_width();
                    if ui.toolbar_button("確認偏好", w, true, valid).clicked() {
                        let station = |key| {
                            STOPS
                                .iter()
                                .find(|o| o.id == key)
                                .map_or("", |o| o.secondary)
                        };
                        let (lo, hi) = price.range();
                        let features = [
                            direct.then_some("直達"),
                            breakfast.then_some("含早餐"),
                            (notify == Checked::On).then_some("出發提醒"),
                        ];
                        let extras = features
                            .into_iter()
                            .flatten()
                            .chain(tags.values().iter().map(String::as_str))
                            .collect::<Vec<_>>()
                            .join("、");
                        let guests = guests.value();
                        let route = format!(
                            "{} → {}    {:02}:{:02}    {guests} 位",
                            station(from.confirmed()),
                            station(to.confirmed()),
                            time.hour(),
                            time.minute()
                        );
                        let stars = f32::from(rating.value_tenths()) / 10.;
                        let hotel = format!("每晚 {lo} – {hi} 元    {stars:.1} 分以上");
                        let seat = seat.spec().labels[seat.selected()];
                        let note = memo.trim();
                        summary = Some(format!("{route}\n{hotel}\n{seat}    {extras}\n{note}"));
                        notices.push("已更新本次旅程偏好");
                    }
                });
                col.card("saved", |ui| {
                    ui.section(Icon::Records, "上次確認");
                    if let Some(text) = &summary {
                        ui.label(text.trim());
                    } else {
                        ui.note("尚未確認。這份偏好只保留到關閉視窗。");
                    }
                });
            }
        });
        page.notices(&mut notices);
    })
}
/// <summary>擷取與正常使用同一套原生頁面，方便比對不同系統的中文字型與欄寬。</summary>
#[cfg(not(test))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    if let Some(flag) = args.next() {
        if flag != "--capture" || args.len() != 1 {
            return Err("請使用 --capture 和新的 PNG 檔名".into());
        }
        return rust_ui_bricks::snapshot(
            args.next().ok_or("缺少路徑")?,
            [1120, 690],
            preferences()?,
        );
    }
    run("鏽磚 · 旅程偏好", preferences()?)?;
    Ok(())
}
