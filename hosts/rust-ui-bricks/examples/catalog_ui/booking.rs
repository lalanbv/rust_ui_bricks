use rust_ui_bricks::prelude::*;
/// <summary>用完全不同的內容組合預約面板，所有狀態由應用持有。</summary>
pub fn workspace(embedded: bool) -> impl FnMut(&mut View<'_>) {
    let mut room = 0;
    let mut people = 3;
    let mut reminder = true;
    let mut duration = 90;
    let mut owner = String::new();
    let mut notices = Notices::default();
    let mut booking_keys = Vec::<u64>::new();
    let mut confirmed: Vec<[Cell<'static>; 4]> = Vec::new();
    let mut bookings = Table::new(4);
    let mut seats = SeatMapEngine::<2, 6>::new(12, None);
    for col in 0..3 {
        let _ = seats.toggle_seat(0, col);
    }
    let mut calendar = CalendarEngine::new(
        CalendarMode::Single,
        CivilDate {
            year: 2026,
            month: 12,
            day: 24,
        },
    );
    let _ = calendar.select(calendar.focused);
    let mut picked = 6;
    let mut price = AnimatedNumber::new(180, 0);
    let mut usage = AnimatedNumber::new(91, 0);
    let mut commands = CommandPalette::default();
    let mut documents = Documents::<3>::default();
    let mut order = SortableEngine::<3>::default();
    let agenda = [
        ("報到與分組", "10 分鐘"),
        ("提案討論", "50 分鐘"),
        ("確認下次會議", "10 分鐘"),
    ];
    let _ = order.set_items(&[1, 2, 3]);
    let mut section = 0;
    let tabs = [
        NavItem::new(Icon::Dashboard, "空間預約"),
        NavItem::new(Icon::Calendar, "會議準備"),
        NavItem::new(Icon::Records, "預約紀錄"),
    ];
    move |page| {
        let bar = NavBar::new("鏽磚", &tabs, section)
            .commands()
            .account("海岸設計室");
        let action = if embedded {
            // 內嵌的三個頁面與外層工作台有獨立的單選群組，方向鍵一次只切換一層。
            if page.segments_with_id(
                rust_ui_bricks::egui::Id::new("booking-sections"),
                &["預約表單", "會議準備", "預約紀錄"],
                &mut section,
            ) {
                page.scroll_to_top();
            }
            None
        } else {
            page.top_bar(bar)
        };
        match action {
            Some(NavAction::Section(i)) => {
                section = i;
                page.scroll_to_top();
            }
            Some(NavAction::Home) => {
                section = 0;
                page.scroll_to_top();
            }
            Some(NavAction::Account) => {
                notices.push(format!("海岸設計室 · 本次預約 {} 筆", confirmed.len()));
            }
            Some(NavAction::Commands) => commands.open(),
            None => {}
        }
        let (title, description) = [
            ("空間預約", "選擇會議室、日期和座位，預約摘要會同步更新。"),
            ("會議準備", "排好議程，加入會議需要的本機資料。"),
            ("預約紀錄", "搜尋本次視窗中已確認的預約。"),
        ][section];
        page.intro("", title, description);
        if section == 0 {
            page.bento("booking-cards", |index, col| match index {
                0 => {
                    col.card("booking", |ui| {
                        ui.title("會議空間");
                        ui.segments(&["雪山廳", "海岸廳", "極光廳"], &mut room);
                        ui.input("owner", "預約人姓名", &mut owner);
                        if ui.stepper("出席人數", &mut people, 1..=12) {
                            // 人數增加時優先使用空位，減少時從末席回收，盡可能保留手選位置。
                            for i in 0..12 {
                                let current = seats.selected_count() as i32;
                                if current == people {
                                    break;
                                }
                                let index = if current > people { 11 - i } else { i };
                                if seats.cell(index / 6, index % 6).is_some_and(|c| {
                                    (c.state == SeatState::Selected) == (current > people)
                                }) {
                                    let _ = seats.toggle_seat(index / 6, index % 6);
                                }
                            }
                        }
                        ui.slider("時長（分鐘）", &mut duration, 30..=240, 15);
                        ui.switch("會前十分鐘提醒", &mut reminder);
                    });
                    col.card("usage", |ui| {
                        ui.title("本週使用率");
                        let rates = [41, 56, 78, 63, 72, 84, 91];
                        ui.number_flow(&mut usage, rates[picked], "", "%");
                        if let Some(i) = ui.trend(&rates) {
                            picked = i;
                        }
                    });
                }
                1 => {
                    ui_day(col, &mut calendar);
                    col.card("capacity", |ui| {
                        ui.title("座位使用");
                        if let Some((row, col)) =
                            ui.seats(&mut seats, |r, c| format!("第 {} 排第 {} 席", r + 1, c + 1))
                        {
                            if seats.selected_count() == 0 {
                                let _ = seats.toggle_seat(row, col);
                                notices.push("至少選一個座位");
                            }
                            people = seats.selected_count() as i32;
                        }
                        ui.label(&format!("已選 {people} 人，共 12 席"));
                        ui.progress(people as f32 / 12.);
                    });
                }
                _ => {
                    col.carousel(
                        &[
                            Slide::new(Cover::Snow, "雪山廳", "投影 · 白板"),
                            Slide::new(Cover::Sea, "海岸廳", "全景視訊"),
                            Slide::new(Cover::Aurora, "極光廳", "錄音 · 直播"),
                        ],
                        &mut room,
                    );
                    col.card("quote", |ui| {
                        ui.badge("本機預約草稿");
                        ui.title("預約摘要");
                        let date = calendar.selected_start.unwrap_or(calendar.focused);
                        let space = ["雪山廳", "海岸廳", "極光廳"][room];
                        let slot = format!("{} 月 {} 日 · {space}", date.month, date.day);
                        ui.label(&slot);
                        ui.note(&format!("{people} 位出席 · {duration} 分鐘"));
                        ui.number_flow(
                            &mut price,
                            i64::from([120, 180, 240][room] * duration / 60),
                            "¥ ",
                            "",
                        );
                        if ui.button("確認預約") {
                            let user = if owner.trim().is_empty() {
                                "訪客"
                            } else {
                                owner.trim()
                            };
                            // 這份紀錄只增加，因此筆數同時提供穩定鍵及列表版次。
                            booking_keys.insert(0, confirmed.len() as u64 + 1);
                            confirmed.insert(
                                0,
                                [
                                    Cell::text(user.to_owned()),
                                    Cell::text(format!("{} 年 {slot}", date.year)),
                                    Cell::number(people.into(), format!("{people} 人")),
                                    Cell::number(duration.into(), format!("{duration} 分鐘")),
                                ],
                            );
                            bookings.filter("");
                            bookings.first_page();
                            notices.push(format!("{user} 已確認 {slot}，共 {duration} 分鐘。"));
                        }
                    });
                }
            });
        }
        if let Some(i) = page.commands(
            "搜尋會議空間或切換提醒",
            &mut commands,
            &["雪山廳", "海岸廳", "極光廳", "切換會前提醒"],
        ) {
            if i < 3 {
                room = i;
                section = 0;
                page.scroll_to_top();
            } else {
                reminder = !reminder;
                notices.push(if reminder {
                    "會前提醒已開啟"
                } else {
                    "會前提醒已關閉"
                });
            }
        }
        if section != 2 {
            page.weighted_grid("materials", &[665, 459], 320, |index, col| {
                if index == 0 {
                    col.card("plan", |ui| {
                        ui.title("會議議程");
                        ui.note("拖曳把手，或用空白鍵與上下鍵排序");
                        let event = ui.sortable(&mut order, |id| agenda[id as usize - 1]);
                        if event.changed {
                            notices.push("已更新議程順序");
                        }
                        if let Some(id) = event.opened {
                            let (name, time) = agenda[id as usize - 1];
                            notices.push(format!("{name} · {time}"));
                        }
                    });
                } else {
                    col.card("material", |ui| {
                        ui.title("會議資料");
                        let event = ui.documents("拖入 PDF 或 PNG，或點擊加入範例", &mut documents);
                        if event.clicked && documents.sample_pdf("會議提案.pdf", 96 * 1024).is_err()
                        {
                            notices.push("最多可保留三份資料");
                        }
                        if let Some(reason) = event.last_error {
                            notices.push(reason.to_string());
                        }
                        if event.accepted > 0 {
                            notices.push(format!("已加入 {} 份會議資料", event.accepted));
                        }
                        ui.help(
                            "檔案會儲存在哪裡？",
                            "資料只在本次視窗內使用，不會上傳",
                            Placement::TopCenter,
                        );
                    });
                }
            });
        }
        if section != 1 && !confirmed.is_empty() {
            page.card("history", |ui| {
                ui.title("本次預約紀錄");
                if ui
                    .revision_table(
                        &["預約人", "時段", "人數", "時長"],
                        &confirmed,
                        &booking_keys,
                        confirmed.len() as u64,
                        &mut bookings,
                    )
                    .is_err()
                {
                    ui.note("無法核對預約紀錄，請重新載入。");
                }
            });
        }
        if section == 2 && confirmed.is_empty() {
            let back = page.centered_column(520., |page| {
                page.card("empty-history", |ui| {
                    ui.result(ResultSpec {
                        title: "尚無預約紀錄",
                        subtitle: "確認第一筆預約後，就能在這裡查詢。",
                        primary_action: Some("前往空間預約"),
                        tone: SemanticTone::Info,
                    })
                })
            });
            if back {
                section = 0;
                page.scroll_to_top();
            }
        }
        page.notices(&mut notices);
    }
}
/// <summary>月曆內建圓角卡片和月份切換，可和其他卡片直接並排。</summary>
fn ui_day(ui: &mut View<'_>, dates: &mut CalendarEngine) {
    ui.calendar(dates);
}
