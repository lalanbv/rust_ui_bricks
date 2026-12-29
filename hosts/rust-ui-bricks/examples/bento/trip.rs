pub(super) use super::content::PLAN;
use super::*;
/// <summary>只移動下一張卡的座標原點，繪圖、點擊和拖曳共用同一轉換，焦點識別不隨密度改變。</summary>
pub(super) fn next_gap(s: &mut Sheet<'_>) {
    s.origin.y += (s.t.cards.spacing().x - 16.) * s.zoom;
}
impl Gallery {
    /// <summary>用已選座位和實際的日期區間產生共用摘要。</summary>
    pub(super) fn summary(&self) -> String {
        let dates = match (self.calendar.selected_start, self.calendar.selected_end) {
            (Some(a), Some(b)) => format!("{}/{} 至 {}/{}", a.month, a.day, b.month, b.day),
            _ => "請選擇回程日".to_owned(),
        };
        format!(
            "{}　{}　{} 位乘客\n座位 {}　總價 {}",
            dates,
            ROUTES[self.trip],
            self.passengers,
            seat_name(self.selected.0, self.selected.1),
            amount(self.total(), "¥")
        )
    }
    /// <summary>只在驗證碼取得焦點時處理按鍵。貼上完整驗證碼時，從第一個格子取代原值。</summary>
    fn digits(&mut self, s: &Sheet<'_>) {
        let t = s.t;
        s.code((19, 19), &mut self.otp);
        if self.otp.is_complete() {
            s.text(
                (19, 90),
                L,
                "已填入 5 位數字 · 示範驗證完成",
                12.4,
                true,
                t.ok,
            );
        } else {
            s.note(19, 86, "驗證碼示範 · 支援直接貼上 5 位數字");
        }
    }
    /// <summary>左欄的選項、天氣、匯率與旅程捷徑。</summary>
    pub(super) fn preferences(&mut self, s: &mut Sheet<'_>, width: i32) {
        let t = s.t;
        s.card((0, 0, width, 285));
        // 驗證碼保留原按鍵大小，移動整組的原點並在排列下一個控制項前還原。
        let start = s.origin;
        s.origin.x += (width - 270) as f32 * s.zoom / 2.;
        self.digits(s);
        s.origin = start;
        s.segmented((19, 124, width - 38, 40), &ROUTES, &mut self.trip);
        s.path(
            &[(31, 180), (21, 190), (29, 188), (23, 196)],
            1.2,
            hex(0xf59e0b),
        );
        s.switch((42, 171, width - 61, 36), "只看直飛", &mut self.direct);
        s.note(19, 226, "預算上限");
        s.number(
            width - 19,
            226,
            R,
            &amount(self.budget.into(), "¥"),
            14.,
            t.text,
        );
        s.slider(
            (19, 238, width - 38, 32),
            "預算上限",
            &mut self.budget,
            1500..=12000,
            100,
        );
        next_gap(s);
        let weather = WeatherCardSpec {
            temperature_text: "9°",
            location_summary: "東京 · 多雲",
            forecast_days: &[
                ("週四", "11°"),
                ("週五", "8°"),
                ("週六", "3°"),
                ("週日", "7°"),
            ],
        };
        let icons = [
            WeatherIcon::Sun,
            WeatherIcon::Rain,
            WeatherIcon::Snow,
            WeatherIcon::Sun,
        ];
        if let Some(index) = s.weather_card((0, 301), width, &weather, WeatherIcon::Sun, &icons) {
            let (day, temp) = weather.forecast_days[index];
            self.notify(s.ui.ctx(), format!("東京 · {day}　{temp}"));
        }
        next_gap(s);
        s.currency_swap((0, 478), width, &mut self.currency);
        next_gap(s);
        if let Some(i) = s.context_menu_card(
            (0, 579),
            width,
            &self.shortcuts,
            &[Icon::Ticket, Icon::Share, Icon::Calendar, Icon::Trash],
        ) {
            match i {
                0 => self.jump = Some(4),
                1 => {
                    s.ui.ctx().copy_text(self.summary());
                    self.notify(s.ui.ctx(), "行程摘要已複製");
                }
                2 => {
                    self.jump = Some(3);
                    self.notify(s.ui.ctx(), "請先在行程日曆選取出發及回程日");
                }
                _ => self.open(Panel::Refund),
            }
        }
    }
    /// <summary>經由核心循環狀態機切到指定位置。</summary>
    pub(super) fn choose_slide(&mut self, n: usize) {
        self.carousel = n;
    }
    /// <summary>中欄的搜尋、輪播與重新排列。圖片只接收水平拖曳。</summary>
    pub(super) fn journey(&mut self, s: &mut Sheet<'_>) {
        if s.command_trigger((0, 0, 411, 48), "搜尋目的地、元件或頁面…") {
            self.open(Panel::Commands);
        }
        let slides: [Slide; 4] =
            std::array::from_fn(|i| Slide::new(COVERS[i], PLACES[i].0, PLACES[i].1));
        next_gap(s);
        s.carousel(64, &slides, &mut self.carousel);
        next_gap(s);
        self.agenda(s);
        next_gap(s);
        let fares = content::FARES;
        let price = |i: usize| format!("12/{}  ·  {}", 18 + i, amount(i64::from(fares[i]), "¥"));
        let mut trend = PriceTrendCardSpec {
            title: "近 7 日票價趨勢",
            current_value: &price(self.fare_day),
            delta_label: "",
            points: &fares,
            highlight_index: self.fare_day,
        };
        if let Some(i) = s.price_trend_card((0, 738), 411, &mut trend) {
            self.fare_day = i;
            self.notify(s.ui.ctx(), price(i));
        }
    }
    /// <summary>拖動時只顯示預覽順序，放開才提交。鍵盤用空白鍵取放，退出鍵取消。</summary>
    fn agenda(&mut self, s: &Sheet<'_>) {
        let event = s.agenda_card((0, 339), 411, "第 2 天", &mut self.sort, |id| {
            let idx = id as usize - 1;
            let (time, title, detail) = PLAN[idx];
            AgendaItem {
                time,
                title,
                detail,
                icon: ACTIVITIES[idx],
            }
        });
        if let Some(id) = event.opened {
            self.open(Panel::Trip(id as usize - 1));
        }
    }
    /// <summary>班次偏好、日期、座位費與人數共同決定即時總價。</summary>
    pub(super) fn booking(&mut self, s: &mut Sheet<'_>) {
        let t = s.t;
        if s.calendar(&mut self.calendar) == rust_ui_bricks::DateEvent::Rejected {
            self.notify(s.ui.ctx(), "回程與出發日需至少相隔一晚");
        }
        s.card((260, 0, 167, 126));
        s.note(279, 28, &format!("{}總價", ROUTES[self.trip]));
        self.price.reduced_motion = !self.motion || t.reduced_motion();
        let price = self.price.text(s.ui.ctx(), self.total(), "¥", "");
        s.number(279, 59, L, &price, 28., t.text);
        let over = self.total() > i64::from(self.budget);
        let badge = if over { t.danger } else { t.ok };
        s.tile((279, 85, 74, 22), 11, mix(t.paper, badge, 0.10), CLEAR);
        s.text(
            (316, 96),
            C,
            if over {
                "超出預算"
            } else {
                "↓ 比上週低"
            },
            11.4,
            true,
            badge,
        );
        s.text(
            (408, 95),
            R,
            &self
                .calendar
                .selected_nights()
                .map_or_else(|| "待選".into(), |n| format!("{n}  晚")),
            12.5,
            false,
            t.dim,
        );
        s.card((260, 138, 167, 52));
        Icon::Person.draw(s, 284, 164, t.blue);
        s.stepper((308, 149, 104, 30), "乘客", &mut self.passengers, 1..=9);
        if s.button((260, 202, 167, 46), "鎖定價格", true, 14) {
            if self.calendar.selected_nights().is_none() {
                self.notify(s.ui.ctx(), "請先選擇回程日期");
            } else {
                self.open(Panel::Confirm);
            }
        }
        next_gap(s);
        s.card((0, 304, 427, 382));
        for row in 0..6 {
            let y = [340, 381, 423, 497, 538, 580][row];
            s.text(
                (29, y),
                C,
                &((b'F' - row as u8) as char).to_string(),
                12.,
                true,
                t.dim,
            );
            for col in 0..8 {
                let x = 65 + col as i32 * 46;
                let name = seat_name(col, row);
                if row == 2 {
                    s.text((x, 460), C, &(11 + col).to_string(), 12., true, t.dim);
                }
                if let Some(cell) = self.seats.cell(col, row)
                    && s.seat(
                        (x - 20, y - 17, 40, 35),
                        &format!("座位 {name}"),
                        cell.state,
                    )
                    && cell.state != SeatState::Selected
                    && self.seats.toggle_seat(col, row) == Ok(true)
                {
                    self.selected = (col, row);
                }
            }
        }
        s.path(&[(19, 610), (408, 610)], 1., t.line);
        s.note(19, 630, "已選座位");
        s.note(88, 630, "選座費");
        let name = seat_name(self.selected.0, self.selected.1);
        s.number(19, 653, L, &name, 17., t.text);
        s.number(
            88,
            653,
            L,
            &format!("¥{}", self.seats.total_fee_cents() / 100),
            17.,
            t.text,
        );
        if s.button((314, 624, 94, 40), "就坐這裡", true, 13) {
            self.notify(s.ui.ctx(), format!("已確認座位 {name}，費用已計入總價"));
        }
        next_gap(s);
        for (x, n) in [(0, 4), (221, 5)] {
            let slide = Slide::new(COVERS[n], PLACES[n].0, PLACES[n].1);
            if s.cover_card((x, 702), 206, &slide) {
                self.open(Panel::Destination(n));
            }
        }
    }
}
