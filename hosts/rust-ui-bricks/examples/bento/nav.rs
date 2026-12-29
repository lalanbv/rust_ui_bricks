use super::*;
const MENU: [(Route, Icon, &str); 4] = [
    (Route::Catalog, Icon::Tiles, "元件圖鑑"),
    (Route::Home, Icon::Dashboard, "元件展廳"),
    (Route::Board, Icon::Layout, "範例工作台"),
    (Route::Settings, Icon::Settings, "設定中心"),
];
const EXAMPLES: [&str; 6] = [
    "行程編排",
    "空間預約",
    "旅程偏好",
    "選擇日期",
    "卡片材質",
    "遠端預約",
];
pub(super) const COMMANDS: [(&str, &str); 21] = [
    ("元件圖鑑", "catalog"),
    ("元件展廳", "home"),
    ("範例工作台", "templates"),
    ("設定中心 · 主題與配色", "settings"),
    ("向量圖片與標誌動畫", "bricks.vector_preview"),
    ("工作區入口", "bricks.account"),
    ("站點快選", "bricks.combobox"),
    (PLACES[0].0, "slide0"),
    (PLACES[1].0, "slide1"),
    (PLACES[2].0, "slide2"),
    (PLACES[3].0, "slide3"),
    ("機艙選座", "seats"),
    ("行程憑證上傳", "documents"),
    ("航班比較", "flights"),
    (EXAMPLES[0], "board"),
    (EXAMPLES[1], "dashboard"),
    (EXAMPLES[2], "preferences"),
    (EXAMPLES[3], "dates"),
    (EXAMPLES[4], "surfaces"),
    (EXAMPLES[5], "remote"),
    ("紀錄瀏覽器 · 搜尋與匯出", "records"),
];
impl Gallery {
    /// <summary>啟動參數和導覽列經過相同切頁處理。未知元件鍵應回報錯誤，避免默默展示預設案例。</summary>
    pub fn start_at(&mut self, page: &str) -> Result<(), &'static str> {
        // 保留工坊舊命令的可用性，直接定位向量元件。印件紀錄則有自己的應用頁。
        let page = match page {
            "studio" | "vector" => "bricks.vector_preview",
            other => other,
        };
        let route = match page {
            "home" | "bento" => {
                self.jump = Some(0);
                Route::Home
            }
            "settings" => Route::Settings,
            "records" => Route::Records,
            "catalog" => Route::Catalog,
            "workspace" | "templates" => Route::Board,
            "board" | "dashboard" | "preferences" | "dates" | "surfaces" | "remote" => {
                self.example = match page {
                    "board" => 0,
                    "dashboard" => 1,
                    "preferences" => 2,
                    "dates" => 3,
                    "remote" => 5,
                    _ => 4,
                };
                Route::Board
            }
            "slide0" | "slide1" | "slide2" | "slide3" => {
                self.choose_slide(usize::from(page.as_bytes()[5] - b'0'));
                self.jump = Some(2);
                Route::Home
            }
            "seats" | "documents" | "flights" => {
                self.jump = Some(match page {
                    "seats" => 3,
                    "flights" => 4,
                    _ => 5,
                });
                Route::Home
            }
            key if key.starts_with("bricks.") => {
                if !self
                    .catalog
                    .get_or_insert_with(crate::catalog_ui::Catalog::gallery)
                    .focus(key)
                {
                    return Err("找不到元件鍵");
                }
                Route::Catalog
            }
            _ => return Err("找不到指定頁面"),
        };
        self.navigate(route);
        if self.route != route {
            return Err("無法載入工作區");
        }
        Ok(())
    }

    /// <summary>同一個導航入口供上方選單和搜尋結果呼叫。離開圖鑑時即釋放外部圖片。</summary>
    pub(super) fn navigate(&mut self, route: Route) {
        if matches!(route, Route::Settings | Route::Records) {
            // 一般開窗已讀取正式設定。首次載入失敗時可從這裡重試，擷取不主動載入。
            if self.settings.is_none() {
                self.restore(content::settings());
                if self.settings.is_none() {
                    return;
                }
            }
            if route == Route::Records {
                let Some(center) = &self.settings else {
                    return;
                };
                if let Some(browser) = &mut self.records {
                    if browser.sync_settings(center).is_err() {
                        return;
                    }
                } else if let Ok(browser) = rust_ui_bricks::RecordBrowser::from_settings(center) {
                    self.records = Some(Box::new(browser));
                } else {
                    return;
                }
                if self.route != Route::Records && self.route != Route::Settings {
                    self.before_records = self.route;
                }
            } else if self.route != Route::Settings {
                self.before_settings = self.route;
            }
        }
        if route != Route::Catalog
            && let Some(catalog) = &mut self.catalog
        {
            catalog.leave();
        }
        self.modal = None;
        self.board.cancel();
        self.sort.cancel();
        self.commands.close();
        self.route = route;
    }
    /// <summary>只在前景接受一次新的快捷鍵。元件自有的對話框與選單優先於應用導覽。</summary>
    pub(super) fn command_shortcut(&mut self, ctx: &Context) {
        if matches!(self.route, Route::Settings | Route::Records) || self.modal.is_some() {
            return;
        }
        // 只查應用自己的 modal 會漏掉圖鑑中的元件彈層。攔截時保留原事件給擁有輸入的元件。
        if self.commands.open_shortcut(ctx) {
            self.sort.cancel();
            self.modal = Some(Panel::Commands);
        }
    }
    /// <summary>所有次頁共用一列導覽。先交給目前頁面的編輯器處理組字與確認，再決定是否允許離頁。</summary>
    pub(super) fn subpage(&mut self, ctx: &Context, base: Palette) {
        let route = self.route;
        let mut t = base;
        self.command_shortcut(ctx);
        let mut locked = self.modal.is_some();
        if route == Route::Settings
            && let Some(page) = &self.settings
        {
            locked |= !page.can_leave();
            t = page.preview_palette();
        }
        if route == Route::Records
            && let Some(page) = &self.records
        {
            locked |= !page.can_leave();
            t = page.palette();
        }
        let width = ctx.content_rect().width();
        let (zoom, design, inset) = Self::header_geometry(width);
        egui::TopBottomPanel::top("bricks-navigation")
            .exact_height((65. * zoom).round())
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(t.paper))
            .show(ctx, |ui| {
                if locked {
                    ui.disable();
                }
                ui.style_mut().visuals = t.visuals();
                let origin = ui.max_rect().min + vec2(inset, 0.);
                let mut sheet = Sheet {
                    ui,
                    origin,
                    zoom,
                    t,
                    key: "nav",
                };
                self.nav(&mut sheet, design as i32);
            });
        if self.route != route {
            ctx.request_repaint();
            return;
        }
        match route {
            Route::Settings => {
                if let Some(center) = self.settings.as_mut()
                    && center.show(ctx)
                {
                    self.navigate(self.before_settings);
                }
            }
            Route::Records => {
                if let Some(browser) = self.records.as_mut()
                    && browser.show(ctx)
                {
                    self.navigate(self.before_records);
                }
            }
            Route::Board => {
                let key = EXAMPLES[self.example];
                rust_ui_bricks::show_section(ctx, key, base, &mut None, |page| {
                    if page.segments_with_id(
                        egui::Id::new("gallery-template-tabs"),
                        &EXAMPLES,
                        &mut self.example,
                    ) {
                        self.board.cancel();
                        self.sort.cancel();
                        page.scroll_to_top();
                        ctx.request_repaint();
                        return;
                    }
                    if self.example == 5 {
                        self.remote.show(page);
                    } else if self.example == 0 {
                        self.workbench(page);
                    } else {
                        self.templates.draw_at(self.example - 1, page);
                    }
                });
            }
            Route::Catalog => {
                use crate::catalog_ui::{Action, Catalog};
                rust_ui_bricks::show_section(ctx, "catalog", base, &mut None, |page| {
                    if let Some(action) =
                        self.catalog.get_or_insert_with(Catalog::gallery).draw(page)
                    {
                        self.jump = Some(match action {
                            Action::Jump(i) => i,
                            Action::Back => 0,
                        });
                        self.navigate(Route::Home);
                    }
                });
            }
            Route::Home => {}
        }
        self.overlays(ctx, t);
        if self.route != route {
            ctx.request_repaint();
        }
    }
    /// <summary>內容換欄時仍共用同一套導覽座標，切換頁面不會讓指標下方的入口跳動。</summary>
    pub(super) fn header_geometry(width: f32) -> (f32, f32, f32) {
        if width < 760. {
            return (1., width, 0.);
        }
        let (zoom, _, _) = Self::layout(width);
        let design = if width < 1000. { 896. } else { 1180. };
        (zoom, design, (width - design * zoom) / 2.)
    }
    /// <summary>固定導覽列。窄視窗保留品牌與命令入口，其他目的地可由命令選取。</summary>
    pub(super) fn nav(&mut self, s: &mut Sheet<'_>, w: i32) {
        let items = MENU.map(|(_, icon, name)| NavItem::new(icon, name));
        let active = MENU
            .iter()
            .position(|(route, _, _)| *route == self.route)
            .unwrap_or(2);
        let mut bar = NavBar::new(content::BRAND, &items, active);
        if !matches!(self.route, Route::Settings | Route::Records) {
            bar = bar.commands();
        }
        match s.navigation(w, bar) {
            Some(NavAction::Home) => self.navigate(Route::Catalog),
            Some(NavAction::Section(i)) => self.navigate(MENU[i].0),
            Some(NavAction::Commands) => self.open(Panel::Commands),
            _ => {}
        }
    }

    /// <summary>標題沿用工作區品牌色。展廳只保留和行程直接相關的操作，窄窗在說明下方排列。</summary>
    pub(super) fn heading(&mut self, s: &Sheet<'_>, w: i32) {
        let t = s.t;
        s.text(
            (0, 32),
            L,
            "R U S T   U I   B R I C K S    /    B E N T O",
            10.,
            true,
            t.blue,
        );
        s.text((0, 65), L, content::HEADLINE, 25., true, t.text);
        s.text(
            (0, 95),
            L,
            if w < 460 {
                "選日期與座位，查看即時報價。"
            } else {
                "試用日期、選座與即時報價。切到範例工作台可重排行程卡片。"
            },
            13.5,
            false,
            t.dim,
        );
        let (x, y) = if w < 760 { (0, 114) } else { (w - 350, 68) };
        s.switch((x, y, 172, 34), "票價數字平滑過渡", &mut self.motion);
        if s.button(
            (if w < 760 { w - 136 } else { x + 195 }, y, 112, 34),
            "行程摘要",
            true,
            13,
        ) {
            self.open(Panel::Summary);
        }
    }

    /// <summary>搜尋已註冊的目的地和動作，按上下鍵選擇，確認鍵執行。</summary>
    fn commands(&mut self, ui: &mut egui::Ui) -> bool {
        let (action, close) = self.commands.content_with_close(
            ui,
            "搜尋目的地、元件或頁面",
            &COMMANDS.map(|(name, _)| name),
            "關閉",
        );
        if let Some(i) = action
            && let Err(reason) = self.start_at(COMMANDS[i].1)
        {
            self.notify(ui.ctx(), reason);
        }
        close
    }
    /// <summary>原生對話框阻隔背景輸入，所有預訂及退票只有本機示範效果。</summary>
    pub(super) fn overlays(&mut self, ctx: &Context, t: Palette) {
        if let Some(panel) = self.modal {
            let mut close = false;
            let id = egui::Id::new("鏽磚對話框");
            let modal = egui::Modal::new(id)
                .area(t.modal_area(id))
                .frame(
                    egui::Frame::popup(&ctx.style())
                        .fill(t.paper)
                        .corner_radius(t.cards.corner_radius().min(17))
                        .inner_margin(22),
                )
                .show(ctx, |ui| {
                    ui.set_width((ctx.content_rect().width() - 90.).clamp(230., 410.));
                    ui.style_mut().visuals = t.visuals();
                    ui.spacing_mut().item_spacing = vec2(10., 10.);
                    ui.spacing_mut().interact_size.y = 30.;
                    let title = match panel {
                        Panel::Commands => "快速命令",
                        Panel::Summary => "行程摘要",
                        Panel::Columns => "欄位顯隱",
                        Panel::Confirm => "確認鎖定價格",
                        Panel::Refund => "退票申請",
                        Panel::Trip(i) => trip::PLAN[i].1,
                        Panel::Destination(i) => PLACES[i].0,
                    };
                    rust_ui_bricks::modal_access(ui, title);
                    ui.heading(title);
                    ui.separator();
                    match panel {
                        Panel::Commands => {
                            close = self.commands(ui);
                            return;
                        }
                        Panel::Summary | Panel::Confirm | Panel::Refund => {
                            ui.label(self.summary());
                            ui.label("本機示範，不會聯絡航空公司或扣款。");
                            if panel != Panel::Summary
                                && ui
                                    .button(if panel == Panel::Confirm {
                                        "確認鎖價"
                                    } else {
                                        "模擬退票"
                                    })
                                    .clicked()
                            {
                                self.notify(
                                    ctx,
                                    if panel == Panel::Confirm {
                                        "示範鎖價完成"
                                    } else {
                                        "示範退票完成"
                                    },
                                );
                                close = true;
                            }
                            if panel == Panel::Summary && ui.button("查看航班").clicked() {
                                self.jump = Some(4);
                                self.navigate(Route::Home);
                                close = true;
                            }
                        }
                        Panel::Columns => self.tools.columns(ui),
                        Panel::Trip(i) => {
                            ui.label(format!("{}　{}", trip::PLAN[i].0, trip::PLAN[i].2));
                            ui.label("拖動行程把手，或以空白鍵和方向鍵調整順序。");
                        }
                        Panel::Destination(i) => {
                            ui.label(PLACES[i].1);
                            if ui.button("套用停留晚數").clicked() {
                                if let Some(start) = self.calendar.selected_start {
                                    self.calendar.selected_end = None;
                                    let _ = self.calendar.select(start.add_days(if i == 4 {
                                        4
                                    } else {
                                        3
                                    }));
                                }
                                close = true;
                            }
                        }
                    }
                    ui.separator();
                    if ui.button("關閉").clicked() {
                        close = true;
                    }
                });
            if close || modal.should_close() {
                if panel == Panel::Commands && self.modal == Some(Panel::Commands) {
                    self.commands.dismiss(ctx, modal.response.layer_id);
                } else {
                    self.commands.close();
                }
                self.modal = None;
                ctx.request_repaint();
            }
        } else {
            self.commands.restore_focus(ctx);
        }
        self.toast.show(ctx, t);
    }
}
