//! 同一趟旅程的工作台。明確儲存後可跨視窗還原版面，行程和預算只在本次視窗保留。
use super::*;
use rust_ui_bricks::{Board, View};

pub(super) type TripBoard = Board<&'static str, 3, 7>;
pub(super) type TripStore = rust_ui_bricks::BoardStore<&'static str, 3, 7>;

/// <summary>識別與標題分離。改名或翻譯不用變更歷史紀錄的鍵。</summary>
pub(super) fn create() -> Result<TripBoard, bricks_tokens::BricksError> {
    Board::new(
        ["出發準備", "探索行程", "旅費管理"],
        [
            ("flight", "航班偏好", 0),
            ("dates", "往返日期", 0),
            ("destination", "目的地", 1),
            ("plan", "第 2 天", 1),
            ("fare", "旅費預算", 2),
            ("exchange", "匯率換算", 2),
            ("trend", "票價趨勢", 2),
        ],
    )
}

impl Gallery {
    /// <summary>僅提交完整排列。發生跨視窗衝突時保留兩端版本，讀回後仍可用復原取回本地排列。</summary>
    fn save_board(&mut self, ctx: &Context) {
        let Some(store) = &mut self.board_store else {
            return;
        };
        let message = match store.save(&self.board) {
            Ok(()) => "版面已儲存，下次開啟將沿用".to_owned(),
            Err(e) if e.code == "storage.conflict" => {
                "其他視窗已更新版面，請先讀回。可按復原找回目前排列".to_owned()
            }
            Err(e) if e.code == "storage.busy" => "版面正在儲存，請稍後重試".to_owned(),
            Err(e) => format!("版面未儲存 · {}", e.code),
        };
        self.notify(ctx, message);
    }

    /// <summary>讀回只影響卡片位置。壞檔修復後可直接重試，不必關閉視窗。</summary>
    fn read_board(&mut self, ctx: &Context) {
        let result = if let Some(store) = &mut self.board_store {
            store.reload(&mut self.board).map(|_| ())
        } else if let Some(center) = self.settings.as_ref() {
            center
                .board_store("journey", &mut self.board)
                .map(|s| self.board_store = Some(s))
        } else {
            return;
        };
        match result {
            Ok(()) => self.notify(ctx, "已讀回工作台版面"),
            Err(e) => self.notify(ctx, format!("版面未載入，保留目前排列 · {}", e.code)),
        }
    }

    /// <summary>工作台和首頁直接共用模型。版面復原不覆寫已編輯的日期、預算、乘客或輪播狀態。</summary>
    pub fn workbench(&mut self, page: &mut View<'_>) {
        let status = match &self.board_store {
            Some(store) if store.changed(&self.board) => " · 未儲存",
            None if self.settings.is_some() => " · 版面檔待修復",
            _ => "",
        };
        let low = page.native().ctx().content_rect().height() < 480.;
        let compact = page.native().available_width() < 500.;
        page.intro(
            "",
            &format!("行程編排{status}"),
            if low {
                "拖曳標題或用空白鍵與方向鍵排列。"
            } else {
                "拖曳標題跨欄排列，或用空白鍵取放、方向鍵定位。儲存後下次開啟會沿用排列。"
            },
        );
        let tabs = [
            NavItem::new(Icon::Dashboard, "返回展廳"),
            NavItem::new(Icon::Layout, "行程工作台"),
            NavItem::new(Icon::Ticket, "查看航班"),
            NavItem::new(Icon::Undo, "復原"),
            NavItem::new(Icon::Redo, "重做"),
            NavItem::new(Icon::Tiles, "還原版面"),
            NavItem::new(Icon::Save, "儲存版面"),
            NavItem::new(Icon::Swap, "讀回版面"),
        ];
        let dirty = self
            .board_store
            .as_ref()
            .is_some_and(|store| store.changed(&self.board));
        let idle = self.board.moving().is_none();
        let disabled = [
            if self.board.can_undo() { usize::MAX } else { 3 },
            if self.board.can_redo() { usize::MAX } else { 4 },
            if dirty && idle { usize::MAX } else { 6 },
            if self.settings.is_some() && idle {
                usize::MAX
            } else {
                7
            },
        ];
        let ctx = page.native().ctx().clone();
        let save = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::S));
        let mut action = None;
        page.toolbar(|bar| {
            for (i, tab) in tabs.iter().enumerate() {
                if i != 1
                    && bar
                        .toolbar_button(
                            tab.label,
                            if tab.label.chars().count() > 2 {
                                if compact { 76. } else { 88. }
                            } else if compact {
                                48.
                            } else {
                                62.
                            },
                            i == 6,
                            !disabled.contains(&i),
                        )
                        .clicked()
                {
                    action = Some(NavAction::Section(i));
                }
            }
            if bar
                .toolbar_button(
                    "開啟紀錄瀏覽器",
                    if compact { 116. } else { 136. },
                    false,
                    true,
                )
                .clicked()
            {
                action = Some(NavAction::Section(8));
            }
        });
        match action {
            Some(NavAction::Section(8)) => {
                self.navigate(Route::Records);
                return;
            }
            Some(action @ (NavAction::Home | NavAction::Section(0 | 2))) => {
                self.route = Route::Home;
                self.board.cancel();
                self.sort.cancel();
                self.jump = Some(if matches!(action, NavAction::Section(2)) {
                    4
                } else {
                    0
                });
                page.native().ctx().request_repaint();
                return;
            }
            Some(NavAction::Section(3)) => {
                self.board.undo();
            }
            Some(NavAction::Section(4)) => {
                self.board.redo();
            }
            Some(NavAction::Section(5)) => {
                self.board.reset();
            }
            Some(NavAction::Section(6)) => self.save_board(&ctx),
            Some(NavAction::Section(7)) => self.read_board(&ctx),
            None if save && dirty && idle => self.save_board(&ctx),
            _ => {}
        }
        let total = self.total();
        let slides: [Slide; 4] =
            std::array::from_fn(|i| Slide::new(COVERS[i], PLACES[i].0, PLACES[i].1));
        page.board("journey", &mut self.board, |key, card| match key {
            "flight" => {
                card.segments(&ROUTES, &mut self.trip);
                card.switch("只看直飛", &mut self.direct);
                card.stepper("乘客", &mut self.passengers, 1..=9);
            }
            "dates" => {
                card.calendar(&mut self.calendar);
            }
            "destination" => {
                card.carousel(&slides, &mut self.carousel);
            }
            "plan" => {
                let titles = trip::PLAN.map(|(time, title, _)| format!("{time}　{title}"));
                let event = card.sortable(&mut self.sort, |key| {
                    let index = key as usize - 1;
                    (titles[index].as_str(), trip::PLAN[index].2)
                });
                if let Some(id) = event.opened {
                    let (time, title, detail) = trip::PLAN[id as usize - 1];
                    self.toast.push(format!("{time}　{title} · {detail}"));
                }
            }
            "fare" => {
                card.metric(&amount(total, "¥"));
                card.slider("預算上限", &mut self.budget, 1500..=12000, 100);
                card.progress((total as f32 / self.budget as f32).min(1.));
                let balance = i64::from(self.budget) - total;
                let label = if balance >= 0 {
                    "可用餘額"
                } else {
                    "超出預算"
                };
                card.note(&format!(
                    "{}　{}　·　座位 {}",
                    label,
                    amount(balance.abs(), "¥"),
                    seat_name(self.selected.0, self.selected.1)
                ));
            }
            "trend" => {
                let price = format!(
                    "12/{}  ·  {}",
                    18 + self.fare_day,
                    amount(i64::from(content::FARES[self.fare_day]), "¥")
                );
                let mut chart = PriceTrendCardSpec {
                    title: "近 7 日",
                    points: &content::FARES,
                    highlight_index: self.fare_day,
                    current_value: &price,
                    delta_label: "點選日期比較票價",
                };
                if let Some(day) = card.price_trend_card(&mut chart) {
                    self.fare_day = day;
                }
            }
            _ => {
                card.currency_swap(&mut self.currency);
            }
        });
    }
}
