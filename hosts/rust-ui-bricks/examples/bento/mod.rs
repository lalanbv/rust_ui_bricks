//! 澄序原生展廳。沿用工程的日期、選座、數字、排序和拖放行為。
mod art;
mod board;
pub mod content;
use rust_ui_bricks::skin;
mod nav;
mod tools;
mod trip;
use art::{ACTIVITIES, COVERS};
use egui::{Context, Key, Sense, vec2};
use rust_ui_bricks::behavior::{
    AxisLock, CalendarEngine, CalendarMode, CivilDate, CollisionStrategy, NumberFlowEngine,
    OtpEngine, OtpPattern, SeatMapEngine, SeatState, SeatTier, SortableEngine,
};
use rust_ui_bricks::{
    AgendaItem, ContextMenuSpec, CurrencySwapSpec, MountId, PriceTrendCardSpec, SemanticTone,
    Slide, WeatherCardSpec, WeatherIcon,
};
use rust_ui_bricks::{Icon, NavAction, NavBar, NavItem};
use rust_ui_bricks::{egui, tokens as bricks_tokens};
use skin::*;
use std::time::Duration;

use content::{BOOKED, PLACES, ROUTES};
/// <summary>將內部欄列索引轉成旅客看到的座號。</summary>
fn seat_name(col: usize, row: usize) -> String {
    format!("{}{}", col + 11, (b'F' - row as u8) as char)
}
/// <summary>沿用核心的整數千分位格式，貨幣由呼叫端選擇。</summary>
fn amount(value: i64, currency: &str) -> String {
    let mut buf = [0; 48];
    let n = NumberFlowEngine::new(value, 0).format_current(currency, "", true, &mut buf);
    String::from_utf8_lossy(&buf[..n]).into_owned()
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Commands,
    Summary,
    Studio,
    Confirm,
    Refund,
    Columns,
    Trip(usize),
    Destination(usize),
}
pub struct Gallery {
    settings: Option<Box<rust_ui_bricks::SettingsCenter>>,
    catalog: Option<crate::catalog_ui::Catalog>,
    exploring: bool,
    working: bool,
    board: board::TripBoard,
    board_store: Option<board::TripStore>,
    catalog_theme: Option<rust_ui_bricks::Theme>,
    editing: bool,
    browsing: bool,
    records: Option<Box<rust_ui_bricks::RecordBrowser>>,
    workspace_theme: bool,
    theme: usize,
    trip: usize,
    direct: bool,
    passengers: i32,
    budget: i32,
    currency: CurrencySwapSpec<'static>,
    shortcuts: ContextMenuSpec<'static>,
    fare_day: usize,
    calendar: CalendarEngine,
    seats: SeatMapEngine<8, 6>,
    selected: (usize, usize),
    price: rust_ui_bricks::AnimatedNumber,
    otp: OtpEngine<5>,
    carousel: usize,
    sort: SortableEngine<4>,
    tools: tools::Tools,
    modal: Option<Panel>,
    commands: rust_ui_bricks::CommandPalette,
    jump: Option<usize>,
    toast: rust_ui_bricks::Notices,
    motion: bool,
}
impl Gallery {
    /// <summary>由固定範例資料建構視窗。旅程只在這次執行期間保留，擷取及互動測試不讀個人設定。</summary>
    pub fn new(ctx: &Context) -> Result<Self, &'static str> {
        skin::fonts(ctx);
        let start = CivilDate::new(2026, 12, 24).map_err(|_| "日期無效")?;
        let mut calendar = CalendarEngine::new(CalendarMode::Range, start);
        calendar.min_range_days = Some(1);
        calendar.select(start).map_err(|_| "起日無效")?;
        calendar.select(start.add_days(4)).map_err(|_| "迄日無效")?;
        let mut seats = SeatMapEngine::new(1, Some(2));
        for row in 0..6 {
            for col in 0..8 {
                let state = if BOOKED.contains(&seat_name(col, row).as_str()) {
                    SeatState::Occupied
                } else {
                    SeatState::Available
                };
                let (tier, fee) = if col == 0 {
                    (SeatTier::ExtraLegroom, 9000)
                } else if row == 0 || row == 5 {
                    (SeatTier::Window, 6000)
                } else {
                    (SeatTier::Standard, 4000)
                };
                seats
                    .configure_seat(col, row, state, tier, fee)
                    .map_err(|_| "座位無效")?;
            }
        }
        seats.toggle_seat(4, 5).map_err(|_| "座位無法預選")?;
        let mut otp = OtpEngine::new(5, OtpPattern::Numeric).map_err(|_| "驗證欄無效")?;
        otp.input_char('7');
        let mut sort =
            SortableEngine::new(CollisionStrategy::ClosestCenter, AxisLock::Vertical, true);
        sort.set_items(&[1, 2, 3, 4]).map_err(|_| "行程無效")?;
        Ok(Self {
            settings: None,
            catalog: None,
            exploring: false,
            working: false,
            board: board::create().map_err(|_| "工作台版面無效")?,
            board_store: None,
            catalog_theme: None,
            editing: false,
            browsing: false,
            records: None,
            workspace_theme: false,
            theme: 0,
            trip: 0,
            direct: true,
            passengers: 1,
            budget: 5000,
            currency: CurrencySwapSpec {
                mount: MountId::from_raw(1).ok_or("匯率卡識別無效")?,
                from_label: "人民幣",
                from_amount: "500",
                to_label: "日元",
                to_amount: "10,000",
                swapped: false,
            },
            shortcuts: ContextMenuSpec {
                mount: MountId::from_raw(2).ok_or("捷徑識別無效")?,
                active_index: None,
                items: &[
                    ("改簽航班", SemanticTone::Neutral),
                    ("分享行程", SemanticTone::Neutral),
                    ("加到日曆", SemanticTone::Neutral),
                    ("退票申請", SemanticTone::Danger),
                ],
            },
            fare_day: 6,
            calendar,
            seats,
            selected: (4, 5),
            price: rust_ui_bricks::AnimatedNumber::new(1924, 0),
            otp,
            carousel: 0,
            sort,
            tools: tools::Tools::new(),
            modal: None,
            commands: Default::default(),
            jump: None,
            toast: Default::default(),
            motion: true,
        })
    }
    /// <summary>一般開窗先載入正式設定。壞檔讓展廳維持原樣，稍後仍可重試，不建立空白替代檔。</summary>
    pub fn restore(
        &mut self,
        loaded: Result<rust_ui_bricks::SettingsCenter, bricks_tokens::BricksError>,
    ) {
        match loaded {
            Ok(center) => {
                self.workspace_theme = center.has_saved_settings();
                self.board_store = match center.board_store("journey", &mut self.board) {
                    Ok(store) => Some(store),
                    Err(error) => {
                        self.toast
                            .push(format!("版面未載入，保留原檔 · {}", error.code));
                        None
                    }
                };
                self.settings = Some(Box::new(center));
            }
            Err(error) => {
                self.toast.push(format!("設定讀取失敗 · {}", error.code));
            }
        }
    }
    /// <summary>統一總價來源。日期尚未選齊時只預覽一晚，鎖價必須先選齊。</summary>
    fn total(&self) -> i64 {
        let nights = self.calendar.selected_nights().unwrap_or(1) as i64;
        (nights * [416, 265, 520][self.trip]
            + if self.direct { 200 } else { 0 }
            + (self.seats.total_fee_cents() / 100) as i64)
            * i64::from(self.passengers)
    }
    /// <summary>每次只保留最新三條訊息，逾時主動要求最後一次重繪。</summary>
    fn notify(&mut self, ctx: &Context, text: impl Into<String>) {
        self.toast.push(text);
        ctx.request_repaint();
    }
    /// <summary>開啟對話框前清掉鍵盤排序，避免背景繼續接收指令。</summary>
    fn open(&mut self, p: Panel) {
        self.sort.cancel();
        if p == Panel::Commands {
            self.commands.open();
        } else {
            self.commands.close();
        }
        self.modal = Some(p);
    }
    /// <summary>三欄在 1180 點時與原型等寬，小視窗改為兩欄或直向。每一區保留獨立命中範圍。</summary>
    fn layout(width: f32) -> (f32, f32, [(i32, i32); 6]) {
        if width >= 1000. {
            (
                (width / 1180.).min(1.12),
                1910.,
                [
                    (20, 65),
                    (20, 227),
                    (306, 227),
                    (733, 227),
                    (20, 1145),
                    (701, 1145),
                ],
            )
        } else if width >= 760. {
            (
                width / 896.,
                2520.,
                [
                    (20, 65),
                    (86, 280),
                    (20, 1100),
                    (452, 280),
                    (115, 2020),
                    (442, 1100),
                ],
            )
        } else {
            (
                width / 500.,
                4050.,
                [
                    (16, 65),
                    (115, 336),
                    (44, 1144),
                    (36, 2060),
                    (8, 2886),
                    (20, 3278),
                ],
            )
        }
    }
    /// <summary>導覽固定，內容以捲動視窗裁剪。重播時可指定捲動位置，不改動一般操作。</summary>
    pub fn draw(&mut self, ctx: &Context, capture: Option<f32>) -> f32 {
        if self.browsing
            && let Some(records) = self.records.as_mut()
        {
            if records.show(ctx) {
                self.browsing = false;
                ctx.request_repaint();
            }
            return 0.;
        }
        if self.editing
            && let Some(center) = self.settings.as_mut()
        {
            if center.show(ctx) {
                self.editing = false;
                self.workspace_theme = center.has_saved_settings();
                ctx.request_repaint();
            }
            return 0.;
        }
        let t = if self.workspace_theme
            && let Some(center) = self.settings.as_ref()
        {
            center.palette()
        } else {
            Palette::new(self.theme)
        };
        if self.working {
            rust_ui_bricks::show_styled(ctx, t, &mut None, |page| self.workbench(page));
            return 0.;
        }
        if self.exploring {
            use crate::catalog_ui::{Action, Catalog};
            let catalog = self.catalog.get_or_insert_with(Catalog::gallery);
            rust_ui_bricks::show_styled(ctx, t, &mut self.catalog_theme, |page| {
                if let Some(action) = catalog.draw(page) {
                    if let Action::Jump(index) = action {
                        self.jump = Some(index);
                    }
                    self.exploring = false;
                    ctx.request_repaint();
                }
            });
            return 0.;
        }
        let width = ctx.content_rect().width();
        let (z, mut height, mut slots) = Self::layout(width);
        // 展廳按參考畫布排版。每個相鄰區塊的間距相對標準值調整一次，保持各區命中範圍分離。
        let delta = t.cards.spacing().x as i32 - 16;
        let shifts = if width >= 1000. {
            [0, 0, 0, 0, 4, 4]
        } else if width >= 760. {
            [0, 0, 4, 0, 8, 3]
        } else {
            [0, 0, 4, 8, 11, 12]
        };
        for (slot, shift) in slots.iter_mut().zip(shifts) {
            slot.1 += shift * delta;
        }
        height += ((shifts[5].max(shifts[4]) + 1) * delta) as f32;
        let compact = width < 1000.;
        let narrow = width < 760.;
        let mut height = height + 50. * self.tools.extra_rows() as f32;
        if narrow {
            height += 60.;
        }
        let design = if narrow {
            500.
        } else if compact {
            896.
        } else {
            1180.
        };
        let base = (width - design * z) / 2.;
        if self.modal.is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::K))
        {
            self.open(Panel::Commands);
        }
        let mut offset = 0.;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(t.bg))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(0., 0.);
                let top = (65. * z).round();
                let (header, _) = ui.allocate_exact_size(vec2(width, top), Sense::hover());
                let mut nav = Sheet {
                    ui,
                    origin: header.min + vec2(base, 0.),
                    zoom: z,
                    t,
                    key: "nav",
                };
                self.nav(&mut nav, design as i32);
                let mut area = egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
                if let Some(y) = capture.or_else(|| {
                    self.jump
                        .take()
                        .map(|i| (slots[i].1 - 85).max(0) as f32 * z)
                }) {
                    area = area.vertical_scroll_offset(
                        y.min((height * z - ctx.content_rect().height()).max(0.)),
                    );
                }
                area.show(ui, |ui| {
                    let (page, _) =
                        ui.allocate_exact_size(vec2(width, (height - 65.) * z), Sense::hover());
                    offset = header.bottom() - page.top();
                    for (i, (x, y)) in slots.into_iter().enumerate() {
                        let mut s = Sheet {
                            ui,
                            origin: page.min + vec2(base + x as f32 * z, (y - 65) as f32 * z),
                            zoom: z,
                            t,
                            key: ["intro", "left", "center", "right", "flights", "tools"][i],
                        };
                        if compact && !narrow && i == 5 {
                            s.zoom *= 0.94;
                        }
                        if narrow && i == 4 {
                            s.zoom *= 0.727;
                        }
                        match i {
                            0 => self.heading(&s, design as i32),
                            1 => self.preferences(&mut s),
                            2 => self.journey(&mut s),
                            3 => self.booking(&mut s),
                            4 => self.flights(&mut s),
                            _ => self.utilities(&mut s),
                        }
                    }
                });
            });
        self.overlays(ctx, t);
        if self.editing || self.browsing || self.exploring || self.working {
            ctx.request_repaint();
        }
        offset
    }
}
#[cfg(test)]
mod tests;
