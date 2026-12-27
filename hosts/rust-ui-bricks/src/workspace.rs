//! 可反覆進出設定頁的原生工作區。業務畫面由呼叫端持有，切換頁面不會重建資料。
use crate::{
    AppResult, Icon, NavAction, NavBar, NavItem, RecordBrowser, SettingsCenter, Theme, View, skin,
};

/// <summary>每個視窗持有獨立的正式設定、未儲存草稿與暫時主題。</summary>
pub struct Workspace {
    center: SettingsCenter,
    active: Page,
    records: Option<Box<RecordBrowser>>,
    problem: Option<&'static str>,
    preview: Option<Theme>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Records,
    Settings,
}

impl Workspace {
    /// <summary>使用已開啟的設定中心。沒有已存檔時採用展廳的初始外觀。</summary>
    pub fn new(center: SettingsCenter) -> Self {
        Self {
            preview: (!center.has_saved_settings()).then_some(Theme::Frost),
            center,
            active: Page::Home,
            records: None,
            problem: None,
        }
    }

    /// <summary>選配印件紀錄頁。與現有工作區共用正式設定及匯出目錄，不會改動應用持有的主頁資料。</summary>
    pub fn with_records(mut self) -> Result<Self, bricks_tokens::BricksError> {
        if self.records.is_none() {
            self.records = Some(Box::new(RecordBrowser::from_settings(&self.center)?));
        }
        Ok(self)
    }
    /// <summary>讀取已掛載的紀錄頁，未啟用時不建立示範資料。</summary>
    pub fn records(&self) -> Option<&RecordBrowser> {
        self.records.as_deref()
    }

    /// <summary>應用可讀取正式設定或草稿。工作區僅使用正式版本繪製主頁。</summary>
    pub fn settings(&self) -> &SettingsCenter {
        &self.center
    }

    /// <summary>使用既有視窗時每幀呼叫一次。應用初始化時需先安裝字型。</summary>
    pub fn show(&mut self, ctx: &egui::Context, title: &str, draw: impl FnOnce(&mut View<'_>)) {
        if self.active == Page::Records
            && let Some(records) = self.records.as_mut()
        {
            if records.show(ctx) {
                self.active = Page::Home;
                ctx.request_repaint();
            }
            return;
        }
        if self.active == Page::Settings {
            if self.center.show(ctx) {
                self.active = Page::Home;
                self.preview = (!self.center.has_saved_settings()).then_some(Theme::Frost);
                ctx.request_repaint();
            }
            return;
        }
        let t = self
            .preview
            .map_or_else(|| self.center.palette(), Theme::palette);
        let tabs = [
            NavItem::new(Icon::Dashboard, "工作台"),
            NavItem::new(Icon::Settings, "設定中心"),
            NavItem::new(Icon::Records, "紀錄瀏覽器"),
        ];
        let count = if self.records.is_some() { 3 } else { 2 };
        let bar = NavBar::new(title, &tabs[..count], 0).account(&self.center.saved().name);
        crate::page(ctx, &mut self.preview, t, "workspace", |ui| {
            match ui.top_bar(bar) {
                Some(NavAction::Section(1) | NavAction::Account) => {
                    self.active = Page::Settings;
                    ctx.request_repaint();
                }
                Some(NavAction::Section(2)) => {
                    if let Some(records) = self.records.as_mut() {
                        match records.sync_settings(&self.center) {
                            Ok(()) => {
                                self.active = Page::Records;
                                self.problem = None;
                            }
                            Err(err) => self.problem = Some(err.code),
                        }
                    }
                    ctx.request_repaint();
                }
                Some(NavAction::Home | NavAction::Section(0)) => {
                    ui.scroll_to_top();
                }
                _ => {}
            }
            if let Some(reason) = self.problem {
                ui.note(&format!("紀錄頁載入失敗 · {reason}"));
            }
            draw(ui);
        });
    }

    /// <summary>開啟含主頁和完整設定頁的原生視窗。只在按下儲存或對應快捷鍵後寫入設定。</summary>
    pub fn run(self, title: &str, draw: impl FnMut(&mut View<'_>) + 'static) -> AppResult {
        let title_text = title.to_owned();
        eframe::run_native(
            title,
            crate::window_options(),
            Box::new(move |cc| {
                skin::fonts(&cc.egui_ctx);
                Ok(Box::new(Window {
                    workspace: self,
                    title: title_text,
                    draw,
                }))
            }),
        )
    }
}
struct Window<F> {
    workspace: Workspace,
    title: String,
    draw: F,
}
impl<F: FnMut(&mut View<'_>)> eframe::App for Window<F> {
    /// <summary>桌面視窗與自行管理事件迴圈的應用共用同一條更新路徑。</summary>
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.workspace.show(ctx, &self.title, &mut self.draw);
    }
}
