use super::*;
const MENU: [&str; 7] = [
    "Bento 展廳",
    "工作台",
    "紀錄瀏覽器",
    "設定中心",
    "元件圖鑑",
    "自定義工坊",
    "範本",
];
const COMMANDS: [&str; 21] = [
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
    "空間預約",
    "旅程偏好",
    "選擇日期",
    "卡片材質",
];
impl Gallery {
    /// <summary>啟動參數和導覽列經過相同切頁處理。未知元件鍵應回報錯誤，避免默默展示預設案例。</summary>
    pub fn start_at(&mut self, page: &str) -> Result<(), &'static str> {
        let index = match page {
            "home" | "bento" | "workspace" => return Ok(()),
            "board" => 1,
            "records" => 2,
            "settings" => 3,
            "catalog" => 4,
            "studio" => 5,
            "dashboard" | "templates" => 17,
            "preferences" => 18,
            "dates" => 19,
            "surfaces" => 20,
            key if key.starts_with("bricks.") => {
                let mut catalog = crate::catalog_ui::Catalog::gallery();
                if !catalog.focus(key) {
                    return Err("找不到元件鍵");
                }
                self.catalog = Some(catalog);
                4
            }
            _ => return Err("找不到指定頁面"),
        };
        self.navigate(index);
        if (index == 2 && self.route != Route::Records)
            || (index == 3 && self.route != Route::Settings)
        {
            return Err("無法載入工作區");
        }
        Ok(())
    }

    /// <summary>同一個導航入口供上方選單和搜尋結果呼叫。</summary>
    pub(super) fn navigate(&mut self, n: usize) {
        self.modal = None;
        if n != 5 {
            self.board.cancel();
            self.sort.cancel();
            self.commands.close();
        }
        if matches!(n,0|6..=9|14..=16) {
            self.route = Route::Home;
        }
        match n {
            0 => self.jump = Some(0),
            1 => {
                self.commands.close();
                self.sort.cancel();
                self.route = Route::Board;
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
                    self.route = Route::Settings;
                } else if let Some(center) = self.settings.as_ref() {
                    // 保留紀錄搜尋、跨頁選取和欄位順序。只在切入時同步已儲存的外觀。
                    let result = if let Some(browser) = self.records.as_mut() {
                        browser.sync_settings(center)
                    } else {
                        rust_ui_bricks::RecordBrowser::from_settings(center).map(|browser| {
                            self.records = Some(Box::new(browser));
                        })
                    };
                    let result = result.and_then(|()| {
                        if !self.workspace_theme
                            && let Some(records) = self.records.as_mut()
                        {
                            records.preview_theme(rust_ui_bricks::Theme::ALL[self.theme])?;
                        }
                        Ok(())
                    });
                    match result {
                        Ok(()) => self.route = Route::Records,
                        Err(error) => {
                            self.toast.push(format!("紀錄讀取失敗 · {}", error.code));
                        }
                    }
                }
            }
            4 => {
                self.commands.close();
                self.sort.cancel();
                self.route = Route::Catalog;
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
            17..=20 => {
                self.route = Route::Templates;
                self.templates
                    .select(["dashboard", "preferences", "dates", "surfaces"][n - 17]);
            }
            21 => self.route = Route::Templates,
            _ => {}
        }
    }
    /// <summary>所有次頁共用一列導覽。先交給目前頁面的編輯器處理組字與確認，再決定是否允許離頁。</summary>
    pub(super) fn subpage(&mut self, ctx: &Context, base: Palette) {
        let route = self.route;
        let mut t = base;
        let mut locked = self.modal.is_some();
        if route == Route::Settings
            && let Some(page) = &self.settings
        {
            locked |= !page.can_leave();
            t = page.preview_palette();
        } else if route == Route::Records
            && let Some(page) = &self.records
        {
            locked |= !page.can_leave();
            t = page.palette();
        }
        if !locked
            && !matches!(route, Route::Records | Route::Settings)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::K))
        {
            self.open(Panel::Commands);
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
                if let Some(center) = self.settings.as_mut() {
                    let was_saved = center.has_saved_settings();
                    let saved = center.saved().clone();
                    let back = center.show(ctx);
                    if center.has_saved_settings() && (!was_saved || *center.saved() != saved) {
                        self.workspace_theme = true;
                    }
                    if back {
                        self.route = Route::Home;
                    }
                }
            }
            Route::Records => {
                if let Some(browser) = self.records.as_mut() {
                    let dark = browser.dark();
                    let back = browser.show(ctx);
                    if dark != browser.dark() {
                        self.workspace_theme = false;
                        self.theme = if browser.dark() {
                            rust_ui_bricks::Theme::Midnight as usize
                        } else {
                            rust_ui_bricks::Theme::Frost as usize
                        };
                    }
                    if back {
                        self.route = Route::Home;
                    }
                }
            }
            Route::Board => rust_ui_bricks::show_section(ctx, "board", base, &mut None, |page| {
                self.workbench(page)
            }),
            Route::Catalog | Route::Templates => {
                use crate::catalog_ui::{Action, Catalog};
                self.catalog_theme =
                    (!self.workspace_theme).then_some(rust_ui_bricks::Theme::ALL[self.theme]);
                let key = if route == Route::Catalog {
                    "catalog"
                } else {
                    "templates"
                };
                rust_ui_bricks::show_section(ctx, key, base, &mut self.catalog_theme, |page| {
                    if route == Route::Templates {
                        self.templates.draw(page);
                    } else if let Some(action) =
                        self.catalog.get_or_insert_with(Catalog::gallery).draw(page)
                    {
                        if let Action::Jump(index) = action {
                            self.jump = Some(index);
                        }
                        self.route = Route::Home;
                    }
                });
                if let Some(theme) = self.catalog_theme {
                    self.theme = theme as usize;
                    self.workspace_theme = false;
                }
            }
            Route::Home => {}
        }
        if route != Route::Board || self.modal.is_some() {
            self.overlays(ctx, t);
        }
        if self.route != route {
            ctx.request_repaint();
        }
    }
    /// <summary>內容換欄時仍共用同一套導覽座標，切換頁面不會讓指標下方的入口跳動。</summary>
    pub(super) fn header_geometry(width: f32) -> (f32, f32, f32) {
        let (zoom, _, _) = Self::layout(width);
        let design = if width < 760. {
            500.
        } else if width < 1000. {
            896.
        } else {
            1180.
        };
        (zoom, design, (width - design * zoom) / 2.)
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
            Icon::Ticket,
        ];
        let items: [NavItem; 7] = std::array::from_fn(|i| NavItem::new(icons[i], MENU[i]));
        let active = match self.route {
            Route::Home => 0,
            Route::Board => 1,
            Route::Records => 2,
            Route::Settings => 3,
            Route::Catalog => 4,
            Route::Templates => 6,
        };
        let bar = NavBar::new(content::BRAND, &items, active).account(
            self.settings
                .as_ref()
                .map_or("海岸設計室", |center| center.saved().name.as_str()),
        );
        let bar = if matches!(self.route, Route::Records | Route::Settings) {
            bar
        } else {
            bar.commands()
        };
        match s.navigation(w, bar) {
            Some(NavAction::Home) => self.navigate(0),
            Some(NavAction::Section(6)) => self.navigate(21),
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
            "R U S T   U I   B R I C K S    /    B E N T O",
            9.7,
            true,
            t.blue,
        );
        s.text((0, 78), L, content::HEADLINE, 25.0, true, t.text);
        let lines = [
            "從一趟旅行，試用日期、選座、排序和即時報價。",
            "在元件圖鑑搜尋 89 種元件，複製程式碼到自己的專案。",
        ];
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
    /// <summary>只在全部圖層建立成功後切換預覽，錯誤時保留現有圖片與時間位置。</summary>
    pub fn import_vector(
        &mut self,
        ctx: &Context,
        doc: rust_ui_bricks::svg::Document,
    ) -> Result<(), String> {
        if let Some(image) = &mut self.vector {
            image.replace(ctx, doc)?;
        } else {
            self.vector = Some(doc.upload(ctx)?);
        }
        self.vector_error = None;
        ctx.request_repaint();
        Ok(())
    }

    /// <summary>僅接受一次一份本地圖形。記憶體拖曳採用同一條有界解析路徑。</summary>
    pub(super) fn import_dropped(&mut self, ctx: &Context, files: &[egui::DroppedFile]) {
        use rust_ui_bricks::svg::Document;
        let document = match files {
            [file] => match (&file.path, &file.bytes) {
                (Some(path), _) => Document::open(path, 256),
                (_, Some(bytes)) if file.name.to_ascii_lowercase().ends_with(".svg") => {
                    Document::from_bytes(bytes, 256)
                }
                _ => Err("請拖入一份 SVG 圖片".into()),
            },
            _ => Err("每次請只拖入一份 SVG 圖片".into()),
        };
        if let Err(error) = document.and_then(|doc| self.import_vector(ctx, doc)) {
            self.vector_error = Some(error.chars().take(96).collect());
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
                let raw = panel.native();
                raw.horizontal(|ui| {
                    if let Some(image) = &self.vector {
                        self.vector_rect =
                            Some(image.show(ui, vec2(96., 96.), "本地向量圖片").rect);
                        ui.vertical(|ui| {
                            ui.strong(if image.is_animated() {
                                "動態向量圖"
                            } else {
                                "靜態向量圖"
                            });
                            let [_, _, w, h] = image.view_box();
                            ui.label(format!("{w} × {h}  ·  {} 個圖層", image.layer_count()));
                            if ui.button("還原鏽磚標誌").clicked() {
                                self.vector_rect = None;
                            }
                        });
                        if self.vector_rect.is_none() {
                            self.vector = None;
                            self.vector_error = None;
                            ui.ctx().request_repaint();
                        }
                    } else {
                        rust_ui_bricks::brand_mark(t.paper.g() < 128).show(ui, vec2(68., 68.), "");
                        ui.vertical(|ui| {
                            ui.strong("Rust UI Bricks（鏽磚）");
                            ui.label(if rust_ui_bricks::svg::reduced_motion() {
                                "依系統偏好顯示靜態標誌"
                            } else {
                                "向量標誌 · 明暗主題同步"
                            });
                        });
                    }
                });
                if let Some(error) = &self.vector_error {
                    raw.colored_label(t.danger, format!("未載入 · {error}"));
                }
                panel.note("拖入一份 SVG 即可預覽 · 上限 256 KiB · 關閉工坊即釋放");
                // 開合 4.4 秒與掃光 6 秒，兩條軌道每 66 秒重新對齊。
                let cycle = match &self.vector {
                    Some(image) => image.longest_cycle(),
                    None => Some(Duration::from_secs(66)),
                };
                if let Some(length) = cycle {
                    let mut playing = !rust_ui_bricks::svg::paused(panel.native().ctx());
                    if panel.switch(
                        if self.vector.is_some() {
                            "播放向量動畫"
                        } else {
                            "播放標誌動畫"
                        },
                        &mut playing,
                    ) {
                        rust_ui_bricks::svg::set_paused(panel.native().ctx(), !playing);
                    }
                    if !playing {
                        let (base, mut ms, last) = preview_range(
                            rust_ui_bricks::svg::position(panel.native().ctx()),
                            length,
                        );
                        if panel.slider("播放時間（毫秒）", &mut ms, 0..=last, 1) {
                            rust_ui_bricks::svg::seek(
                                panel.native().ctx(),
                                base.saturating_add(Duration::from_millis(ms as u64)),
                            );
                        }
                    }
                }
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
            let modal = egui::Modal::new(egui::Id::new("鏽磚對話框"))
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
                                self.navigate(16);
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
                self.vector = None;
                self.vector_error = None;
                self.vector_rect = None;
                self.modal = None;
                ctx.request_repaint();
            }
        }
        self.toast.show(ctx, t);
    }
}

/// <summary>用最長軌道劃分滑桿範圍，保留目前所在段落的絕對時間，其他軌道不會跳回首段。</summary>
pub(super) fn preview_range(time: Duration, length: Duration) -> (Duration, i32, i32) {
    let span = (length.as_secs_f64() * 1000.)
        .round()
        .clamp(1., i32::MAX as f64) as u128;
    let offset = (time.as_millis() % span) as i32;
    let base = time.saturating_sub(
        Duration::from_millis(offset as u64)
            + Duration::from_nanos(u64::from(time.subsec_nanos() % 1_000_000)),
    );
    (base, offset, span as i32 - 1)
}
