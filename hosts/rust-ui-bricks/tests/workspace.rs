//! 以外部應用的公開入口執行設定、切頁、失敗還原與重開流程。
#![cfg(feature = "settings")]
use rust_ui_bricks::{
    egui::{self, Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2},
    prelude::*,
    skin,
    tokens::{BrandPreset, ThemeMode},
};
use std::{error::Error, fs, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
struct App {
    ctx: egui::Context,
    workspace: Workspace,
    page: Option<skin::Palette>,
    count: u32,
}
impl App {
    /// <summary>獨立的圖形上下文與本機資料，只在測試暫存目錄持久化。</summary>
    fn open(dir: &Path) -> Result<Self> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        skin::fonts(&ctx);
        let mut app = Self {
            ctx,
            workspace: Workspace::new(SettingsCenter::at(dir)?),
            page: None,
            count: 0,
        };
        app.frame(vec![]);
        app.frame(vec![]);
        Ok(app)
    }
    /// <summary>工作區負責頁面和標題，應用自身只繪製可驗證的內容。</summary>
    fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        self.page = None;
        self.ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(920., 960.))),
                events,
                ..Default::default()
            },
            |ctx| {
                self.workspace.show(ctx, "鏽磚", |ui| {
                    self.page = Some(ui.palette());
                    ui.themes();
                    ui.card("workspace-card", |card| {
                        if card.button("加入一筆") {
                            self.count += 1;
                        }
                    });
                })
            },
        )
    }
    /// <summary>從輔助節點讀取目前位置，操作實際按鈕，無需依賴固定寬高。</summary>
    fn click(&mut self, label: &str) -> Result<()> {
        self.frame(vec![]);
        let tree = self
            .frame(vec![])
            .platform_output
            .accesskit_update
            .ok_or("沒有節點")?;
        let b = tree
            .nodes
            .iter()
            .find_map(|(_, n)| {
                // 確認對話框可能與底下已停用的操作列同名，只點目前可用的節點。
                if n.label() == Some(label) && !n.is_disabled() {
                    n.bounds()
                } else {
                    None
                }
            })
            .ok_or_else(|| format!("找不到 {label}"))?;
        let pos = pos2((b.x0 + b.x1) as f32 / 2., (b.y0 + b.y1) as f32 / 2.);
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.frame(vec![]);
        Ok(())
    }
}
/// <summary>正式外觀跟隨儲存、重新建窗與返回，暫時外觀和草稿不會寫回。</summary>
#[test]
fn saved_style_and_app_state_survive_navigation() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::open(dir.path())?;
    assert!(!app.workspace.settings().has_saved_settings());
    assert_eq!(app.page.ok_or("主頁")?.cards, CardStyle::default());
    app.click("加入一筆")?;
    app.click("設定中心")?;
    assert!(app.page.is_none());
    for label in [
        "深色模式",
        "外觀與品牌 · 紫韻",
        "表面材質 · 裝甲",
        "直角",
        "緊湊",
    ] {
        app.click(label)?;
    }
    assert!(!dir.path().join("settings.json").exists());
    app.click("儲存設定")?;
    assert!(app.workspace.settings().has_saved_settings());
    app.click("表面材質 · 像素")?;
    app.click("返回上一頁")?;
    assert_eq!(app.count, 1);
    assert_eq!(
        app.workspace.settings().draft().surface,
        SurfaceStyle::Pixel
    );
    let saved = app.workspace.settings().saved();
    assert_eq!(saved.brand, BrandPreset::Plum);
    assert_eq!(saved.mode, ThemeMode::Dark);
    let t = app.page.ok_or("返回")?;
    assert_eq!(
        t.cards,
        CardStyle {
            material: SurfaceStyle::Hud,
            radius: RadiusScale::Sharp,
            density: Density::Compact
        }
    );
    app.click("冰川清透")?;
    assert_eq!(app.page.ok_or("切換")?.cards, CardStyle::default());
    drop(app);
    let mut reopened = App::open(dir.path())?;
    let visible = reopened.page.ok_or("已重新開啟")?;
    assert_eq!(visible.cards, t.cards);
    assert_eq!(visible.blue, t.blue);
    assert_eq!(
        visible,
        Palette::brand(BrandPreset::Plum, ThemeMode::Dark).with_surface(
            SurfaceStyle::Hud,
            RadiusScale::Sharp,
            Density::Compact
        )
    );
    reopened.click("加入一筆")?;
    assert_eq!(reopened.count, 1);
    Ok(())
}

/// <summary>玻璃只預覽草稿，儲存後主頁與紀錄重開一致。舊檔缺欄可讀，超出範圍則拒絕讀寫。</summary>
#[test]
fn glass_settings_round_trip() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("settings.json");
    let mut app = App::open(dir.path())?;
    app.click("設定中心")?;
    app.click("搜尋設定")?;
    app.frame(vec![Event::Text("玻璃".into())]);
    app.click("表面材質 · 玻璃")?;
    app.click("儲存設定")?;
    let old = fs::read_to_string(&file)?;
    assert!(!old.contains("\"glass\":"));
    assert_eq!(
        SettingsCenter::at(dir.path())?.saved().glass,
        GlassStyle::REGULAR
    );
    app.click("清透玻璃")?;
    app.click("減少透明度")?;
    let custom = GlassStyle {
        reduce_transparency: true,
        ..GlassStyle::CLEAR
    };
    assert_eq!(app.workspace.settings().preview_palette().glass, custom);
    assert_eq!(
        app.workspace.settings().palette().glass,
        GlassStyle::REGULAR
    );
    assert_eq!(fs::read_to_string(&file)?, old);
    app.click("儲存設定")?;
    app.click("霧面玻璃")?;
    assert_ne!(app.workspace.settings().draft().glass, custom);
    app.click("放棄變更")?;
    assert!(!app.workspace.settings().can_leave());
    app.click("放棄變更")?;
    assert!(app.workspace.settings().can_leave());
    assert_eq!(app.workspace.settings().draft().glass, custom);
    app.click("返回上一頁")?;
    assert_eq!(app.page.ok_or("主頁")?.glass, custom);
    assert_eq!(SettingsCenter::at(dir.path())?.saved().glass, custom);
    assert_eq!(RecordBrowser::at(dir.path())?.palette().glass, custom);
    let saved = fs::read_to_string(&file)?;
    let broken = saved.replace("\"opacity\":20", "\"opacity\":101");
    assert_ne!(broken, saved);
    fs::write(&file, &broken)?;
    assert!(SettingsCenter::at(dir.path()).is_err());
    assert_eq!(fs::read_to_string(&file)?, broken);
    Ok(())
}

/// <summary>儲存期間其他視窗先寫入時，失敗視窗的草稿不能污染已存外觀，更不能覆蓋另一份設定。</summary>
#[test]
fn conflicting_save_retains_draft_only() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut first = App::open(dir.path())?;
    let mut second = App::open(dir.path())?;
    first.click("設定中心")?;
    second.click("設定中心")?;
    first.click("表面材質 · 玻璃")?;
    second.click("外觀與品牌 · 霓虹")?;
    second.click("表面材質 · 霓虹")?;
    assert_eq!(
        second.workspace.settings().draft().brand,
        BrandPreset::Cyberpunk
    );
    assert_eq!(
        second.workspace.settings().draft().surface,
        SurfaceStyle::Neon
    );
    second.click("外觀與品牌 · 漫畫")?;
    second.click("表面材質 · 漫畫")?;
    assert_eq!(
        second.workspace.settings().draft().brand,
        BrandPreset::Manga
    );
    assert_eq!(
        second.workspace.settings().draft().surface,
        SurfaceStyle::Comic
    );
    first.click("儲存設定")?;
    let file = dir.path().join("settings.json");
    let previous = fs::read(&file)?;
    second.click("儲存設定")?;
    second.click("返回上一頁")?;
    assert_eq!(fs::read(&file)?, previous);
    assert_eq!(
        second.workspace.settings().draft().surface,
        SurfaceStyle::Comic
    );
    assert!(!second.workspace.settings().has_saved_settings());
    assert_eq!(second.page.ok_or("主頁")?.cards, CardStyle::default());
    assert_eq!(
        SettingsCenter::at(dir.path())?.saved().surface,
        SurfaceStyle::Glass
    );
    Ok(())
}

/// <summary>舊格式明確存過簡潔材質時不回退成展廳主題。損壞的檔案回報錯誤並保留原內容。</summary>
#[test]
fn persisted_defaults_are_distinct_from_missing_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("settings.json");
    let mut app = App::open(dir.path())?;
    app.click("設定中心")?;
    assert_eq!(
        app.workspace.settings().draft().surface,
        SurfaceStyle::Bento
    );
    // 明確選回舊版預設值，重新開啟時不得以新版缺檔的預設外觀取代。
    app.click("外觀與品牌 · 靛藍")?;
    app.click("表面材質 · 簡潔")?;
    app.click("圓角")?;
    app.click("北站 · 港區")?;
    app.click("儲存設定")?;
    assert_eq!(
        app.workspace.settings().palette().cards.material,
        SurfaceStyle::Clean
    );
    let mut other = App::open(dir.path())?;
    other.click("設定中心")?;
    other.click("南站 · 南區")?;
    other.click("儲存設定")?;
    let defaults = SettingsCenter::at(dir.path())?;
    assert!(defaults.has_saved_settings());
    assert_eq!(defaults.saved(), &Default::default());
    assert_eq!(defaults.palette().cards.material, SurfaceStyle::Clean);
    fs::write(&file, b"{")?;
    assert!(SettingsCenter::at(dir.path()).is_err());
    assert_eq!(fs::read(&file)?, b"{");
    Ok(())
}

/// <summary>復用相同視窗切換紀錄、設定與主頁，保留查詢、已選印件和未儲存外觀。</summary>
#[test]
fn workspace_record_selection_survives_theme_change() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::open(dir.path())?;
    assert!(app.workspace.records().is_none());
    app.workspace = app.workspace.with_records()?;
    app.click("紀錄瀏覽器")?;
    assert!(app.page.is_none());
    app.click("全選本頁")?;
    let records = app.workspace.records().ok_or("紀錄未掛載")?;
    assert_eq!(records.model().store.selected_count(), 5);
    for pressed in [true, false] {
        app.frame(vec![Event::Key {
            key: egui::Key::Slash,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }
    app.frame(vec![Event::Text("PK-2417".into())]);
    let records = app.workspace.records().ok_or("紀錄未掛載")?;
    assert_eq!(records.query(), "PK-2417");
    assert_eq!(records.model().current_page_keys()[0], 2417);
    app.click("返回上一頁")?;
    app.click("設定中心")?;
    let center = app.workspace.settings();
    assert_eq!(center.draft().name, "海岸設計室");
    app.click("外觀與品牌 · 紫韻")?;
    app.click("表面材質 · 玻璃")?;
    app.click("深色模式")?;
    app.click("緊湊")?;
    app.click("儲存設定")?;
    app.click("表面材質 · 像素")?;
    app.click("返回上一頁")?;
    let t = app.page.ok_or("主頁未恢復")?;
    assert_eq!(t.cards.material, SurfaceStyle::Glass);
    app.click("紀錄瀏覽器")?;
    let records = app.workspace.records().ok_or("紀錄未掛載")?;
    assert_eq!(records.query(), "PK-2417");
    assert_eq!(records.model().store.selected_count(), 5);
    assert_eq!(records.palette().cards, t.cards);
    assert_eq!(records.palette().blue, t.blue);
    assert_eq!(records.palette().bg, t.bg);
    let second = RecordBrowser::at(dir.path())?;
    assert_eq!(second.palette().cards, t.cards);
    assert_eq!(second.palette().blue, t.blue);
    assert_eq!(second.query(), "");
    app.click("深色模式")?;
    app.click("返回上一頁")?;
    assert_eq!(app.page.ok_or("主頁未恢復")?.bg, t.bg);
    app.click("紀錄瀏覽器")?;
    assert_ne!(
        app.workspace.records().ok_or("紀錄未掛載")?.palette().bg,
        t.bg
    );
    app.click("返回上一頁")?;
    app.click("設定中心")?;
    assert_eq!(
        app.workspace.settings().draft().surface,
        SurfaceStyle::Pixel
    );
    let mut files = fs::read_dir(dir.path())?
        .map(|entry| entry.map(|f| f.file_name()))
        .collect::<std::io::Result<Vec<_>>>()?;
    files.sort();
    assert_eq!(files, ["settings.json", "settings.lock"]);
    Ok(())
}

/// <summary>不同資料目錄不可意外共用匯出位置。讀取失敗保持原檔。</summary>
#[test]
fn record_browser_rejects_foreign_directory_and_bad_file() -> Result<()> {
    let a = tempfile::tempdir()?;
    let b = tempfile::tempdir()?;
    let mut browser = RecordBrowser::at(a.path())?;
    assert!(
        browser
            .sync_settings(&SettingsCenter::at(b.path())?)
            .is_err()
    );
    let file = a.path().join("settings.json");
    fs::write(&file, b"{")?;
    assert!(RecordBrowser::at(a.path()).is_err());
    assert_eq!(fs::read(file)?, b"{");
    assert_eq!(fs::read_dir(b.path())?.count(), 0);
    Ok(())
}

/// <summary>點擊返回會讓搜尋欄失焦。未確認的候選字不可落入下次進入的查詢值或鎖住同步。</summary>
#[test]
fn leave_record_search_during_composition() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::open(dir.path())?;
    app.workspace = app.workspace.with_records()?;
    app.click("紀錄瀏覽器")?;
    for pressed in [true, false] {
        app.frame(vec![Event::Key {
            key: egui::Key::Slash,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }
    app.frame(vec![Event::Text("PK".into())]);
    let output = app.frame(vec![
        Event::Ime(egui::ImeEvent::Enabled),
        Event::Ime(egui::ImeEvent::Preedit("bei".into())),
    ]);
    assert!(output.shapes.iter().any(
        |entry| matches!(&entry.shape,egui::Shape::Text(text) if text.galley.text().contains("bei"))
    ));
    app.click("返回上一頁")?;
    assert!(app.page.is_some());
    app.click("紀錄瀏覽器")?;
    assert!(app.page.is_none());
    assert_eq!(app.workspace.records().ok_or("紀錄未掛載")?.query(), "PK");
    Ok(())
}

/// <summary>用工作區實際按鈕確認設定同步，選取兩頁後驗證唯一匯出，也確認第二次取消不會留下新檔。</summary>
#[test]
fn record_export_from_workspace() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::open(dir.path())?;
    app.workspace = app.workspace.with_records()?;
    for label in [
        "設定中心",
        "深色模式",
        "外觀與品牌 · 紫韻",
        "表面材質 · 裝甲",
        "直角",
        "緊湊",
        "儲存設定",
        "返回上一頁",
        "紀錄瀏覽器",
        "全選本頁",
        "下一頁",
    ] {
        app.click(label)?;
    }
    assert!(dir.path().join("settings.json").is_file());
    let records = app.workspace.records().ok_or("紀錄未掛載")?;
    let palette = app.workspace.settings().palette();
    let current = records.palette();
    assert_eq!(
        (palette.bg, palette.blue, palette.cards),
        (current.bg, current.blue, current.cards)
    );
    assert_eq!(records.model().store.selected_count(), 5);
    let tree = app
        .frame(vec![])
        .platform_output
        .accesskit_update
        .ok_or("沒有節點")?;
    let row = tree
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label())
        .find(|s| s.contains(" · PK-2412 · "))
        .ok_or("缺少第二頁選項")?;
    app.click(row)?;
    assert_eq!(
        app.workspace
            .records()
            .ok_or("紀錄未掛載")?
            .model()
            .store
            .selected_count(),
        6
    );
    assert_eq!(app.workspace.settings().saved().brand, BrandPreset::Plum);
    for label in ["匯出 CSV", "匯出檔案", "匯出 CSV", "取消"] {
        app.click(label)?;
    }
    let mut csv = Vec::new();
    for f in fs::read_dir(dir.path())? {
        let path = f?.path();
        if path.extension().is_some_and(|e| e == "csv") {
            csv.push(path);
        }
    }
    assert_eq!(csv.len(), 1);
    let contents = fs::read_to_string(&csv[0])?;
    let mut rows = Vec::new();
    // 固定的印件編號在首欄，狀態與日期位於末兩欄，中間的印件名稱和站名不參與判斷。
    for line in contents.lines().skip(1) {
        let mut fields = line.split(',');
        let id = fields
            .next()
            .ok_or("無編號")?
            .trim_matches('"')
            .parse::<u32>()?;
        let mut tail = fields.rev();
        let status = tail.next().ok_or("無狀態")?.trim_matches('"');
        let time = tail.next().ok_or("無預約")?.trim_matches('"');
        rows.push((id, time, status));
    }
    rows.sort();
    assert_eq!(
        rows,
        [
            (2412, "12/22 17:20", "待取件"),
            (2413, "12/23 11:10", "已取件"),
            (2415, "12/23 18:00", "已取件"),
            (2416, "12/24 10:20", "待取件"),
            (2417, "12/24 14:15", "已取件"),
            (2418, "12/24 16:30", "待取件")
        ]
    );
    app.click("返回上一頁")?;
    let again = App::open(dir.path())?;
    assert_eq!(again.workspace.settings().saved().mode, ThemeMode::Dark);

    Ok(())
}
