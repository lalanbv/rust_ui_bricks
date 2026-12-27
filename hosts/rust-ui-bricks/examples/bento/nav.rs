use super::*;
const MENU: [&str; 6] = [
    "Bento 展廳",
    "工作台",
    "紀錄瀏覽器",
    "設定中心",
    "元件圖鑑",
    "自定義工坊",
];
const COMMANDS: [&str; 17] = [
    "Bento 展廳",
    "工作台",
    "紀錄瀏覽器",
    "設定中心",
    "元件圖鑑",
    "自定義工坊",
    PLACES[0].0,
    PLACES[1].0,
    PLACES[2].0,
    PLACES[3].0,
    "冰川清透",
    "北歐原木",
    "深空冰川",
    "紫韻通透",
    "機艙選座",
    "行程憑證上傳",
    "航班比較",
];
impl Gallery {
    /// <summary>同一個導航入口供上方選單和搜尋結果呼叫。</summary>
    fn navigate(&mut self, n: usize) {
        self.modal = None;
        match n {
            0 => self.jump = Some(0),
            1 => {
                self.commands.close();
                self.sort.cancel();
                self.working = true;
            }
            2 | 3 => {
                self.sort.cancel();
                self.commands.close();
                // 一般開窗已讀取正式設定。首次載入失敗時可從這裡重試，擷取不主動載入。
                if self.settings.is_none() {
                    self.restore(content::settings());
                    if self.settings.is_none() {
                        return;
                    }
                }
                if n == 3 {
                    self.editing = true;
                } else if let Some(center) = self.settings.as_ref() {
                    // 保留紀錄搜尋、跨頁選取和欄位順序。只在切入時同步已儲存的外觀。
                    let result = if let Some(browser) = self.records.as_mut() {
                        browser.sync_settings(center)
                    } else {
                        rust_ui_bricks::RecordBrowser::from_settings(center).map(|browser| {
                            self.records = Some(Box::new(browser));
                        })
                    };
                    match result {
                        Ok(()) => self.browsing = true,
                        Err(error) => {
                            self.toast.push(format!("紀錄讀取失敗 · {}", error.code));
                        }
                    }
                }
            }
            4 => {
                self.commands.close();
                self.sort.cancel();
                self.exploring = true;
                self.catalog_theme =
                    (!self.workspace_theme).then_some(rust_ui_bricks::Theme::ALL[self.theme]);
            }
            5 => self.open(Panel::Studio),
            6..=9 => {
                self.choose_slide(n - 6);
                self.jump = Some(2);
            }
            10..=13 => {
                self.workspace_theme = false;
                self.theme = n - 10;
            }
            14 => self.jump = Some(3),
            15 => self.jump = Some(5),
            16 => self.jump = Some(4),
            _ => {}
        }
    }
    /// <summary>固定導覽列。窄視窗保留品牌與命令入口，其他目的地可由命令選取。</summary>
    pub(super) fn nav(&mut self, s: &mut Sheet<'_>, w: i32) {
        let icons = [
            Icon::Dashboard,
            Icon::Dashboard,
            Icon::Records,
            Icon::Settings,
            Icon::Tiles,
            Icon::Layout,
        ];
        let items: [NavItem; 6] = std::array::from_fn(|i| NavItem::new(icons[i], MENU[i]));
        let bar = NavBar::new(content::BRAND, &items, 0).commands().account(
            self.settings
                .as_ref()
                .map_or("海岸設計室", |center| center.saved().name.as_str()),
        );
        match s.navigation(w, bar) {
            Some(NavAction::Home) => self.jump = Some(0),
            Some(NavAction::Section(i)) => self.navigate(i),
            Some(NavAction::Commands) => self.open(Panel::Commands),
            Some(NavAction::Account) => self.open(Panel::Summary),
            None => {}
        }
    }
    /// <summary>標題、品牌色與四種即時外觀。較小畫面將外觀選擇移到標題下。</summary>
    pub(super) fn heading(&mut self, s: &Sheet<'_>, w: i32) {
        let t = s.t;
        let small = w < 700;
        s.text(
            (0, 48),
            L,
            "R U S T  U I  B R I C K S  V 6  ·  1 0  L I B S  ×  B E N T O  C R A F T",
            9.7,
            true,
            t.blue,
        );
        s.text((0, 78), L, content::HEADLINE, 25.0, true, t.text);
        let lines: &[&str] = if small {
            &[
                "融合 Sonner、cmdk、dnd-kit、TanStack Table、input-otp、",
                "number-flow、Embla Carousel、DayPicker、Dropzone 與",
                "Floating UI——全部對應純 Rust 0GC 行為引擎。",
            ]
        } else {
            &[
                "融合 Sonner、cmdk、dnd-kit、TanStack Table、input-otp、number-flow、Embla",
                "Carousel、DayPicker、Dropzone 與 Floating UI——全部對應純 Rust 0GC 行為引擎。",
            ]
        };
        for (i, line) in lines.iter().enumerate() {
            s.text((0, 109 + i as i32 * 22), L, line, 14., false, t.dim);
        }
        let at = if w > 950 {
            (w - 367, 110)
        } else if small {
            (0, 184)
        } else {
            (0, 156)
        };
        let current = (!self.workspace_theme).then_some(rust_ui_bricks::Theme::ALL[self.theme]);
        if let Some(selected) = s.theme_selection(at, 326, current) {
            self.workspace_theme = false;
            self.theme = selected as usize;
            s.ui.ctx().request_repaint();
        }
    }
    /// <summary>搜尋已註冊的目的地和動作，按上下鍵選擇，確認鍵執行。</summary>
    fn commands(&mut self, ui: &mut egui::Ui) {
        if let Some(i) = self.commands.content(ui, "目的地、主題或元件", &COMMANDS) {
            self.navigate(i);
        }
    }
    /// <summary>工坊與主頁編輯同一份行程。暫時預覽和工作區已儲存的外觀分開管理。</summary>
    fn studio(&mut self, ui: &mut egui::Ui, t: Palette) {
        use rust_ui_bricks::{OptionTile, Theme, View};
        let mut theme = Theme::ALL[self.theme];
        let max_height = (ui.ctx().content_rect().height() - 180.).max(96.);
        let saved = self
            .settings
            .as_ref()
            .filter(|s| s.has_saved_settings())
            .map(|s| s.palette());
        View::new(ui, &mut theme).styled(t, |pane| {
            pane.scroll_area("studio", max_height, |panel| {
                panel.section(Icon::Tiles, "展廳外觀");
                let mut items = Theme::ALL
                    .map(|base| {
                        let i = base as usize;
                        OptionTile::new(i, FACES[i], !self.workspace_theme && self.theme == i)
                            .swatch(base.palette().blue)
                    })
                    .to_vec();
                if let Some(base) = saved {
                    items.push(
                        OptionTile::new("workspace", "沿用工作區", self.workspace_theme)
                            .swatch(base.blue),
                    );
                }
                if let Some(i) = panel.option_grid("studio-theme", &items, 2) {
                    self.workspace_theme = i == Theme::ALL.len();
                    if !self.workspace_theme {
                        self.theme = i;
                    }
                    panel.native().ctx().request_repaint();
                }
                panel.divider();
                panel.switch("票價數字平滑過渡", &mut self.motion);
                panel.switch("只看直飛", &mut self.direct);
                panel.slider("預算上限 ¥", &mut self.budget, 1500..=12000, 100);
                panel.note("調整立即套用到展廳，工作區設定保持不變。");
            });
        });
    }
    /// <summary>原生對話框阻隔背景輸入，所有預訂及退票只有本機示範效果。</summary>
    pub(super) fn overlays(&mut self, ctx: &Context, t: Palette) {
        if let Some(panel) = self.modal {
            let mut close = false;
            let modal = egui::Modal::new(egui::Id::new("澄序對話框"))
                .frame(
                    egui::Frame::popup(&ctx.style())
                        .fill(t.paper)
                        .corner_radius(t.cards.corner_radius().min(17))
                        .inner_margin(22),
                )
                .show(ctx, |ui| {
                    ui.set_width((ctx.content_rect().width() - 90.).clamp(230., 410.));
                    ui.style_mut().visuals = if t.paper.g() < 128 {
                        egui::Visuals::dark()
                    } else {
                        egui::Visuals::light()
                    };
                    ui.style_mut().visuals.override_text_color = Some(t.text);
                    ui.spacing_mut().item_spacing = vec2(10., 10.);
                    ui.spacing_mut().interact_size.y = 30.;
                    let summary_title = format!(
                        "{} · 行程工作台",
                        self.settings
                            .as_ref()
                            .map_or("海岸設計室", |s| s.saved().name.as_str())
                    );
                    ui.heading(match panel {
                        Panel::Commands => "快速命令",
                        Panel::Summary => &summary_title,
                        Panel::Studio => "自定義工坊",
                        Panel::Columns => "欄位顯隱",
                        Panel::Confirm => "確認鎖定價格",
                        Panel::Refund => "退票申請",
                        Panel::Trip(i) => trip::PLAN[i].1,
                        Panel::Destination(i) => PLACES[i].0,
                    });
                    ui.separator();
                    match panel {
                        Panel::Commands => self.commands(ui),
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
                                close = true;
                            }
                        }
                        Panel::Studio => {
                            self.studio(ui, t);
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
                self.commands.close();
                self.modal = None;
                ctx.request_repaint();
            }
        }
        self.toast.show(ctx, t);
    }
}
