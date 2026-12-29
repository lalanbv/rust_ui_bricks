//! 遠端預約的原生範例。查詢可以被更新取代，預約寫入要等同一張收據確認後才能繼續。
use crate::{Cover, Icon, Slide, View};
use std::{io, time::Duration};
#[path = "remote_demo.rs"]
mod demo;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Period {
    #[default]
    All,
    Morning,
    Afternoon,
}

/// <summary>十二月示範日曆的查詢快照。座位是最低容量。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conditions {
    pub day: u8,
    pub period: Period,
    pub seats: u8,
}
impl Default for Conditions {
    /// <summary>首次進入使用與空間預約相同的示範日期和人數。</summary>
    fn default() -> Self {
        Self {
            day: 24,
            period: Period::All,
            seats: 3,
        }
    }
}
impl Conditions {
    /// <summary>同一個快照用於查詢、錯誤重試和結果標題。</summary>
    fn caption(self) -> String {
        let time = match self.period {
            Period::All => "全天",
            Period::Morning => "上午",
            Period::Afternoon => "下午",
        };
        format!("12/{} · {time} · {} 人", self.day, self.seats)
    }
}

#[derive(Clone)]
pub struct Slot {
    pub id: u32,
    pub room: String,
    pub time: String,
    pub capacity: u8,
    pub cover: Cover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Search,
    Reserve { slot: u32, key: u64 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub id: u64,
    pub conditions: Conditions,
    pub operation: Operation,
}
pub enum Outcome {
    Slots(Vec<Slot>),
    Booked(String),
    Unavailable,
    Failed,
}
pub struct Reply {
    pub id: u64,
    pub outcome: Outcome,
}
/// <summary>每個預約視窗使用獨立服務工作階段。兩個方法均須立即返回，重送寫入要以工作階段與 key 去重。</summary>
pub trait BookingService {
    /// <summary>接受凍結的條件。請求編號只用於校對回覆，重試時會更新。</summary>
    fn submit(&mut self, request: Request) -> io::Result<()>;
    /// <summary>沒有回覆時返回空值。特定請求失敗請交付帶編號的失敗回覆。</summary>
    fn poll(&mut self) -> io::Result<Option<Reply>>;
}

struct Pending {
    request: Request,
    since: f64,
}
struct Results {
    conditions: Conditions,
    rows: Vec<Slot>,
}

pub struct RemoteBooking {
    service: Box<dyn BookingService>,
    offline: Option<bool>,
    serial: u64,
    draft: Conditions,
    pending: Option<Pending>,
    failed: Option<Request>,
    results: Option<Results>,
    choice: Option<u32>,
    receipts: Vec<String>,
    conflict: bool,
}
impl Default for RemoteBooking {
    /// <summary>示範服務到首次按下套用才開本機連線，建立展廳時沒有網路操作。</summary>
    fn default() -> Self {
        let mut view = Self::with_service(demo::Loopback::default());
        view.offline = Some(false);
        view
    }
}
impl RemoteBooking {
    /// <summary>接上應用提供的傳輸與服務。外部服務不顯示離線模擬，也不加入示範延遲。</summary>
    pub fn with_service(service: impl BookingService + 'static) -> Self {
        Self {
            service: Box::new(service),
            offline: None,
            serial: 0,
            draft: Conditions::default(),
            pending: None,
            failed: None,
            results: None,
            choice: None,
            receipts: Vec::new(),
            conflict: false,
        }
    }

    /// <summary>寫入狀態未知時只容許核對相同預約，避免使用者誤送第二次預約。</summary>
    fn writing(&self) -> bool {
        self.pending
            .as_ref()
            .map(|p| p.request)
            .or(self.failed)
            .is_some_and(|r| matches!(r.operation, Operation::Reserve { .. }))
    }

    /// <summary>每次送出產生新的回覆編號。重試沿用原條件和預約識別碼，絕不讀取修改後的草稿。</summary>
    fn send(&mut self, conditions: Conditions, operation: Operation, now: f64) {
        if self.writing()
            && !self
                .failed
                .is_some_and(|r| r.operation == operation && r.conditions == conditions)
        {
            return;
        }
        let Some(id) = self.serial.checked_add(1) else {
            return;
        };
        self.serial = id;
        let request = Request {
            id,
            conditions,
            operation,
        };
        self.choice = None;
        self.conflict = false;
        self.failed = None;
        self.pending = Some(Pending {
            request,
            since: now,
        });
        if self.offline == Some(true) || self.service.submit(request).is_err() {
            self.receive(Reply {
                id,
                outcome: Outcome::Failed,
            });
        }
    }

    /// <summary>檢查編號和回覆種類後才提交畫面。上一輪的錯誤和成功都不能解除新一輪的等待狀態。</summary>
    fn receive(&mut self, reply: Reply) {
        let Some(pending) = &self.pending else {
            return;
        };
        let request = pending.request;
        if reply.id != request.id {
            return;
        }
        self.pending = None;
        match (request.operation, reply.outcome) {
            (Operation::Search, Outcome::Slots(rows)) => {
                self.results = Some(Results {
                    conditions: request.conditions,
                    rows,
                });
            }
            (
                Operation::Reserve { slot, .. },
                outcome @ (Outcome::Booked(_) | Outcome::Unavailable),
            ) => {
                if let Some(results) = &mut self.results
                    && let Some(i) = results.rows.iter().position(|r| r.id == slot)
                {
                    let row = results.rows.remove(i);
                    if let Outcome::Booked(code) = outcome {
                        self.receipts.push(format!(
                            "{} · 12/{} {} · {} 人 · {code}",
                            row.room, request.conditions.day, row.time, request.conditions.seats
                        ));
                    } else {
                        self.conflict = true;
                    }
                }
            }
            _ => {
                self.failed = Some(request);
            }
        }
    }

    /// <summary>每幀只取一個回覆，延遲僅為示範使用。逾時的寫入保留原識別碼供重試。</summary>
    fn advance(&mut self, now: f64) {
        let Some(pending) = &self.pending else {
            return;
        };
        let elapsed = now - pending.since;
        if self.offline.is_some() && elapsed < 0.65 {
            return;
        }
        let id = pending.request.id;
        match self.service.poll() {
            Ok(Some(reply)) => {
                self.receive(reply);
            }
            Ok(None) => {}
            Err(_) => {
                self.receive(Reply {
                    id,
                    outcome: Outcome::Failed,
                });
            }
        }
        if elapsed >= 8.0 && self.pending.is_some() {
            self.receive(Reply {
                id,
                outcome: Outcome::Failed,
            });
        }
    }

    /// <summary>整組條件由套用提交。只要新草稿與上次結果不同，就先停用預約動作。</summary>
    pub fn show(&mut self, page: &mut View<'_>) {
        let ctx = page.ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        self.advance(now);
        page.intro("", "遠端預約", "先查詢會議空間，選好時段再確認預約。");
        page.weighted_grid("remote-booking", &[346, 680], 300, |index, col| {
            if index == 0 {
                col.card("booking-query", |ui| {
                    ui.section(Icon::Calendar, "查詢條件");
                    ui.note("會議日期");
                    let mut day = usize::from(self.draft.day - 23);
                    ui.segments(&["12/23", "12/24", "12/25"], &mut day);
                    self.draft.day = day as u8 + 23;
                    ui.note("時段");
                    let periods = [Period::All, Period::Morning, Period::Afternoon];
                    let mut period = self.draft.period as usize;
                    ui.segments(&["全天", "上午", "下午"], &mut period);
                    self.draft.period = periods[period];
                    let mut seats = i32::from(self.draft.seats);
                    ui.stepper("出席人數", &mut seats, 1..=12);
                    self.draft.seats = seats as u8;
                    let current = self
                        .pending
                        .as_ref()
                        .map(|p| p.request.conditions)
                        .or_else(|| self.failed.map(|r| r.conditions))
                        .or_else(|| self.results.as_ref().map(|r| r.conditions));
                    let changed = current.is_some_and(|q| q != self.draft);
                    if changed {
                        self.choice = None;
                    }
                    let can_apply = !self.writing() && (self.pending.is_none() || changed);
                    ui.toolbar(|bar| {
                        if bar
                            .toolbar_button("套用條件", 114., true, can_apply)
                            .clicked()
                        {
                            self.send(self.draft, Operation::Search, now);
                        }
                        if changed
                            && let Some(last) = current
                            && bar.toolbar_button("還原條件", 92., false, true).clicked()
                        {
                            self.draft = last;
                        }
                    });
                    if changed {
                        ui.note("草稿尚未套用");
                    }
                    if self.writing() {
                        ui.note("確認完成前，無法送出其他預約。");
                    }
                });
                if let Some(offline) = &mut self.offline {
                    col.card("booking-service", |ui| {
                        ui.section(Icon::Office, "本機示範服務");
                        ui.note("本機預約只在本次視窗有效。");
                        ui.switch("模擬離線", offline);
                    });
                }
            } else {
                self.results_panel(col, now);
            }
        });
        if self.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(32));
        }
    }

    /// <summary>訊息直接附著於可見文字，讓輔助技術取得等待、失敗與收據狀態，不移動使用者焦點。</summary>
    fn status(ui: &mut View<'_>, message: &str, error: bool) {
        let color = if error { ui.t.danger } else { ui.t.text };
        let font = crate::skin::sized(ui.ui, if error { 16. } else { 14. }, error);
        let response = ui
            .ui
            .label(egui::RichText::new(message).font(font).color(color));
        ui.ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(egui::accesskit::Role::Status);
            node.set_label(message);
            node.set_live(egui::accesskit::Live::Polite);
        });
    }

    /// <summary>對等待、斷線、零時段和有結果分別說明。服務未提供完整總數，畫面不推算筆數。</summary>
    fn results_panel(&mut self, col: &mut View<'_>, now: f64) {
        if !self.receipts.is_empty() {
            col.card("booking-receipts", |ui| {
                ui.section(Icon::Records, "已確認的預約");
                for line in self.receipts.iter().rev() {
                    Self::status(ui, line, false);
                }
            });
        }
        col.card("booking-results", |ui| {
            if let Some(pending) = &self.pending {
                let state = if self.writing() {
                    "正在確認預約"
                } else {
                    "正在查詢"
                };
                ui.toolbar(|bar| {
                    if !bar.reduced_motion() {
                        bar.ui.spinner();
                    }
                    Self::status(
                        bar,
                        &format!("{state} · {}", pending.request.conditions.caption()),
                        false,
                    );
                });
            } else if let Some(request) = self.failed {
                let title = if self.writing() {
                    "尚未收到預約確認"
                } else {
                    "查詢未完成"
                };
                Self::status(
                    ui,
                    &format!("{title} · {}", request.conditions.caption()),
                    true,
                );
                ui.note(if self.offline == Some(true) {
                    "請先關閉模擬離線，再重試原條件。"
                } else {
                    "請檢查連線後重試，原條件會保留。"
                });
                if ui
                    .toolbar_button("重試原請求", 128., true, self.offline != Some(true))
                    .clicked()
                {
                    self.send(request.conditions, request.operation, now);
                }
            } else if self.conflict {
                Self::status(ui, "此時段已被預約，請選擇其他時段。", true);
            }
            if let Some(Request {
                operation: Operation::Reserve { slot, .. },
                ..
            }) = self.pending.as_ref().map(|p| p.request).or(self.failed)
                && let Some(row) = self
                    .results
                    .as_ref()
                    .and_then(|r| r.rows.iter().find(|r| r.id == slot))
            {
                ui.label(&format!("{} · {}", row.room, row.time));
            }
            let Some(results) = &self.results else {
                if self.pending.is_none() && self.failed.is_none() {
                    ui.section(Icon::Office, "選擇會議空間");
                    ui.note("套用條件後，這裡會顯示可預約的時段。");
                }
                return;
            };
            let ready =
                self.pending.is_none() && self.failed.is_none() && self.draft == results.conditions;
            let label = if ready {
                "可預約時段"
            } else {
                "上次查詢結果"
            };
            ui.section(
                Icon::Calendar,
                &format!("{label} · {}", results.conditions.caption()),
            );
            if results.rows.is_empty() {
                Self::status(ui, "沒有可預約的時段", false);
                ui.note("試試其他日期、時段或人數，再套用條件。");
                return;
            }
            let mut picked = self.choice;
            ui.grid(results.rows.len(), 202., |i, slot| {
                let row = &results.rows[i];
                let active = picked == Some(row.id);
                let width = slot.ui.available_width().min(295.);
                slot.ui.set_max_width(width);
                slot.ui.add_enabled_ui(ready, |native| {
                    let mut tile = View::using(native, slot.theme, slot.t);
                    let info = format!("{} 席", row.capacity);
                    if tile.cover_card(&Slide::new(row.cover, &row.room, &info)) && ready {
                        picked = Some(row.id);
                    }
                    tile.typography(&row.time, 15., true, tile.t.text);
                    let text = if active {
                        "已選取".into()
                    } else {
                        format!("選擇{}", row.room)
                    };
                    if tile.toolbar_button(&text, width, active, ready).clicked() {
                        picked = Some(row.id);
                    }
                });
            });
            self.choice = picked;
            if ready && let Some(row) = results.rows.iter().find(|row| Some(row.id) == picked) {
                let slot = row.id;
                ui.label(&format!(
                    "{} · 12/{} {} · {} 人",
                    row.room, self.draft.day, row.time, self.draft.seats
                ));
                ui.toolbar(|bar| {
                    if bar.toolbar_button("確認預約", 114., true, true).clicked() {
                        self.send(
                            self.draft,
                            Operation::Reserve {
                                slot,
                                key: self.serial.saturating_add(1),
                            },
                            now,
                        );
                    }
                    if bar.toolbar_button("取消選擇", 100., false, true).clicked() {
                        self.choice = None;
                    }
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Silent;
    impl BookingService for Silent {
        /// <summary>延後交付，測試可精確控制回覆次序。</summary>
        fn submit(&mut self, _: Request) -> io::Result<()> {
            Ok(())
        }
        /// <summary>沒有自動回覆，用單調時鐘驅動逾時。</summary>
        fn poll(&mut self) -> io::Result<Option<Reply>> {
            Ok(None)
        }
    }

    /// <summary>新請求先回，舊查詢、錯誤及重複封包均不得影響畫面。逾時後重試保留原草稿快照。</summary>
    #[test]
    fn superseded_requests_do_not_publish() -> io::Result<()> {
        let mut view = RemoteBooking::with_service(Silent);
        let first = Conditions::default();
        let next = Conditions { day: 23, ..first };
        view.send(first, Operation::Search, 0.);
        view.send(next, Operation::Search, 0.1);
        view.receive(Reply {
            id: 1,
            outcome: Outcome::Slots(Vec::new()),
        });
        assert!(view.pending.is_some() && view.results.is_none());
        view.receive(Reply {
            id: 2,
            outcome: Outcome::Slots(Vec::new()),
        });
        view.receive(Reply {
            id: 1,
            outcome: Outcome::Failed,
        });
        view.receive(Reply {
            id: 2,
            outcome: Outcome::Failed,
        });
        assert!(view.failed.is_none());
        assert_eq!(view.results.as_ref().map(|r| r.conditions), Some(next));
        view.send(first, Operation::Search, 1.);
        view.draft = next;
        view.advance(9.);
        let failed = view.failed.ok_or(io::ErrorKind::InvalidData)?;
        assert_eq!(failed.conditions, first);
        assert_eq!(view.results.as_ref().map(|r| r.conditions), Some(next));
        view.send(failed.conditions, failed.operation, 10.);
        view.receive(Reply {
            id: 3,
            outcome: Outcome::Failed,
        });
        view.receive(Reply {
            id: 4,
            outcome: Outcome::Slots(Vec::new()),
        });
        assert_eq!(view.draft, next);
        assert_eq!(view.results.as_ref().map(|r| r.conditions), Some(first));
        Ok(())
    }

    /// <summary>回環也可能隔幀交付。真實時間只限制等候長度，測試的應用時鐘保持不動。</summary>
    fn packet(view: &mut RemoteBooking) -> io::Result<Reply> {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(1) {
            if let Some(reply) = view.service.poll()? {
                return Ok(reply);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Err(io::ErrorKind::TimedOut.into())
    }

    /// <summary>測試經過本機資料報的查詢、空結果、遺失收據、重送去重、衝突和重新查詢。</summary>
    #[test]
    fn service_confirms_once() -> io::Result<()> {
        let mut view = RemoteBooking::default();
        let q = Conditions::default();
        view.send(Conditions { seats: 12, ..q }, Operation::Search, 0.);
        let reply = packet(&mut view)?;
        view.receive(reply);
        assert!(view.results.as_ref().is_some_and(|r| r.rows.is_empty()));
        view.send(q, Operation::Search, 2.);
        let reply = packet(&mut view)?;
        view.receive(reply);
        let snapshot = view
            .results
            .as_ref()
            .ok_or(io::ErrorKind::InvalidData)?
            .rows
            .clone();
        assert_eq!(snapshot.len(), 3);
        let write = Operation::Reserve { slot: 3, key: 3 };
        view.send(q, write, 4.);
        let lost = packet(&mut view)?;
        view.advance(13.);
        assert!(view.writing());
        view.send(q, Operation::Search, 14.);
        assert_eq!(view.serial, 3);
        view.send(q, write, 15.);
        view.receive(lost);
        assert!(view.receipts.is_empty());
        let reply = packet(&mut view)?;
        view.receive(reply);
        assert_eq!(view.receipts.len(), 1);
        view.results = Some(Results {
            conditions: q,
            rows: snapshot,
        });
        view.send(q, Operation::Reserve { slot: 3, key: 5 }, 17.);
        let reply = packet(&mut view)?;
        view.receive(reply);
        assert!(view.conflict);
        assert_eq!(view.receipts.len(), 1);
        view.send(q, Operation::Search, 19.);
        let reply = packet(&mut view)?;
        view.receive(reply);
        assert!(
            view.results
                .is_some_and(|r| r.rows.len() == 2 && r.rows.iter().all(|slot| slot.id != 3))
        );
        Ok(())
    }
}
