//! 同一份正式畫面逐一切換視窗及品牌模式。只寫入新目錄，完全隔離個人設定與預約。
#[allow(dead_code)]
mod bento;
#[allow(dead_code)]
mod bento_start;
#[allow(dead_code)]
mod board;
#[allow(dead_code)]
#[path = "catalog_ui/booking.rs"]
mod booking;
mod catalog_ui;
#[allow(dead_code)]
mod dates;
#[allow(dead_code)]
#[path = "catalog_ui/embedded.rs"]
mod embedded;
#[path = "review/geometry.rs"]
mod geometry;
#[allow(dead_code)]
mod preferences;
#[allow(dead_code)]
mod quick_start;
#[allow(dead_code)]
mod runtime_svg;
#[allow(dead_code)]
mod surfaces;
#[allow(dead_code)]
mod vector;
#[allow(dead_code)]
mod workspace;
use bricks_workbench::{Action, Screen, Workbench};
use rust_ui_bricks::{
    Canvas, catalog,
    desktop::PreviewDirectory,
    egui::{self, Context, Event, FullOutput, Pos2, Rect, vec2},
    prelude::*,
    skin, write_png,
};
use std::{io::Write, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Page = Box<dyn FnMut(&Context)>;
const PAGES: &[(&str, &str)] = &[
    ("home", "元件展廳"),
    ("catalog", "元件圖鑑"),
    ("board", "行程編排"),
    ("dashboard", "空間預約"),
    ("agenda", "會議準備"),
    ("history", "預約紀錄"),
    ("preferences", "旅程偏好"),
    ("dates", "選擇日期"),
    ("surfaces", "卡片材質"),
    ("remote", "遠端預約"),
    ("settings", "設定中心"),
    ("records", "紀錄列表"),
    ("grid", "紀錄卡片"),
    ("table", "紀錄表格"),
    ("filters", "紀錄篩選"),
    ("seats", "機艙選座"),
    ("flights", "航班比較"),
    ("documents", "行程憑證"),
    ("vector", "向量預覽"),
    ("quick", "精簡預約"),
    ("trip", "我的旅程"),
    ("workspace", "工作區"),
    ("saved-board", "可儲存工作台"),
    ("embedded", "我的收藏"),
    ("orbit", "向量動畫"),
    ("runtime", "本機向量圖片"),
];

const MORE: &[(&str, &str)] = &[
    ("slide0", "雪山"),
    ("slide1", "京都古街"),
    ("slide2", "沖繩海岸"),
    ("slide3", "極光營地"),
    ("summary", "行程摘要"),
    ("commands", "快速命令"),
    ("appearance", "外觀與品牌"),
    ("spacing", "版面設定"),
    ("single-booking", "預約範本"),
    ("single-dates", "日期範本"),
    ("single-preferences", "偏好範本"),
    ("single-surfaces", "材質範本"),
    ("single-remote", "遠端查詢起點"),
    ("single-settings", "獨立設定"),
    ("single-records", "獨立紀錄"),
    ("rows-table", "表格明細長圖"),
    ("rows-grid", "卡片明細長圖"),
    ("rows-list", "列表明細長圖"),
    ("rows-remote", "預約查詢結果長圖"),
    ("rows-surfaces", "十二種卡片長圖"),
    ("short-board", "低視窗工作台"),
];

/// <summary>保留常規寬窄窗以外的字串截斷、工具列重排與對話框邊界。每種尺寸都執行原本的頁面與資料。</summary>
fn checkpoint(key: &str) -> Option<[usize; 2]> {
    match key {
        "board" => Some([999, 940]),
        "trip" => Some([816, 844]),
        "rows-remote" => Some([320, 1160]),
        "rows-table" => Some([320, 1880]),
        "catalog" | "vector" => Some([760, 914]),
        "embedded" => Some([320, 1000]),
        "commands" => Some([600, 420]),
        "short-board" => Some([360, 420]),
        "agenda" => Some([320, 844]),
        _ => None,
    }
}

/// <summary>正式工作台保存指定模式，確保設定、瀏覽器和展廳讀到相同品牌。只操作本次新建的暫存目錄。</summary>
fn fixture(dark: bool) -> Result<PreviewDirectory> {
    let dir = PreviewDirectory::new()?;
    let mut app = Workbench::at(Screen::Settings, dir.path().into())?;
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    for action in [
        Action::Brand(BrandPreset::Frost),
        Action::Surface(SurfaceStyle::Bento),
        Action::Radius(RadiusScale::Soft),
    ] {
        if app.enabled(action) {
            app.dispatch(action);
        }
    }
    if app.settings.draft.mode != mode {
        app.dispatch(Action::Mode);
    }
    if app.enabled(Action::Save) {
        app.dispatch(Action::Save);
    }
    let center = SettingsCenter::at(dir.path())?;
    if center.saved().mode != mode || center.saved().brand != BrandPreset::Frost {
        return Err("示範外觀未套用".into());
    }
    Ok(dir)
}

/// <summary>以獨立原生視窗主題顯示可複製範本。</summary>
fn standalone(mut theme: Theme, mut draw: impl FnMut(&mut View<'_>) + 'static) -> Page {
    Box::new(move |ctx| {
        show(ctx, &mut theme, &mut draw);
    })
}

/// <summary>每個案例重新建立，沒有前一個頁面的焦點、搜尋結果或捲動位置。</summary>
fn mount(
    ctx: &Context,
    dir: &Path,
    key: &'static str,
    title: &'static str,
    dark: bool,
) -> Result<Page> {
    let theme = if dark { Theme::Midnight } else { Theme::Frost };
    skin::fonts(ctx);
    if key.starts_with("bricks.") {
        let mut example = catalog::preview(key).ok_or("無對應的元件程式")?;
        return Ok(standalone(theme, move |ui| {
            ui.card("sample", |card| {
                card.title(title);
                example(card);
            });
        }));
    }
    let center = SettingsCenter::at(dir)?;
    let view = match key {
        "single-booking" => standalone(theme, booking::workspace(false)),
        "single-dates" => standalone(theme, dates::dates()?),
        "single-preferences" => standalone(theme, preferences::preferences()?),
        "single-surfaces" => standalone(theme, surfaces::catalog()),
        "single-remote" => {
            let mut app = rust_ui_bricks::remote::RemoteBooking::default();
            standalone(theme, move |page| {
                app.show(page);
            })
        }
        "single-settings" | "single-records" => {
            let screen = if key == "single-settings" {
                Screen::Settings
            } else {
                Screen::Records
            };
            let mut model = Workbench::at(screen, dir.into())?;
            if screen == Screen::Records {
                model.load_record_style()?;
            }
            let mut app = rust_ui_bricks::desktop::App::new(model, false)?;
            Box::new(move |ctx: &Context| {
                app.draw(ctx);
            }) as Page
        }
        "quick" => standalone(theme, quick_start::content()),
        "trip" => standalone(theme, bento_start::trip_page()?),
        "orbit" => standalone(theme, vector::content()),
        "runtime" => standalone(
            theme,
            runtime_svg::content(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("examples/orbit.svg")
                    .into_os_string(),
            ),
        ),
        "embedded" => standalone(theme, embedded::content()?),
        "workspace" | "saved-board" => {
            let mut draw: Box<dyn FnMut(&mut View<'_>)> = if key == "workspace" {
                Box::new(workspace::content())
            } else {
                Box::new(board::content(&center)?)
            };
            let mut app = Workspace::new(center);
            Box::new(move |ctx: &Context| {
                app.show(ctx, "鏽磚", &mut draw);
            }) as Page
        }
        _ => {
            let mut gallery = bento::Gallery::new(ctx)?;
            gallery.restore(Ok(center));
            let page = match key {
                "summary" | "commands" => "home",
                "appearance" | "spacing" => "settings",
                "agenda" | "history" => "dashboard",
                "grid" | "table" | "filters" | "rows-table" | "rows-grid" | "rows-list" => {
                    "records"
                }
                "rows-remote" => "remote",
                "rows-surfaces" => "surfaces",
                "short-board" => "board",
                other => other,
            };
            gallery.start_at(page)?;
            Box::new(move |ctx: &Context| {
                gallery.draw(ctx, None);
            }) as Page
        }
    };
    Ok(view)
}

struct Review {
    ctx: Context,
    canvas: Canvas,
    draw: Page,
    tick: u32,
}
impl Review {
    /// <summary>用固定幀時鐘推動原生繪製。每輪套用新增字形及封面圖的紋理增量。</summary>
    fn frame(&mut self, [w, h]: [usize; 2], events: Vec<Event>) -> FullOutput {
        self.tick += 1;
        let out = self.ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32))),
                time: Some(f64::from(self.tick) / 60.),
                events,
                ..Default::default()
            },
            &mut self.draw,
        );
        self.canvas.update(&out.textures_delta);
        out
    }
    /// <summary>循真實按鈕進入工作台和紀錄次頁，先在可操作的高度啟動再調成目標視口。</summary>
    fn click(&mut self, label: &str) -> Result<()> {
        let size = [1180, 1450];
        self.frame(size, vec![]);
        let tree = self
            .frame(size, vec![])
            .platform_output
            .accesskit_update
            .ok_or("無輔助樹")?;
        let bounds = tree
            .nodes
            .iter()
            .find_map(|(_, n)| {
                if n.label() == Some(label) && !n.is_disabled() {
                    n.bounds()
                } else {
                    None
                }
            })
            .ok_or_else(|| format!("無法進入 {label}"))?;
        let pos = egui::pos2(
            (bounds.x0 + bounds.x1) as f32 / 2.,
            (bounds.y0 + bounds.y1) as f32 / 2.,
        );
        self.frame(size, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(
                size,
                vec![Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
        self.frame(size, vec![Event::PointerGone]);
        Ok(())
    }
}

/// <summary>掃描視窗邊界外的可互動節點。可捲動內容的上下超界和刻意水平捲動的表格另行判讀。</summary>
fn bounds(out: &FullOutput, width: usize) -> Result<(usize, Vec<String>)> {
    use egui::accesskit::Role;
    let mut issues = Vec::new();
    let mut count = 0;
    let tree = out
        .platform_output
        .accesskit_update
        .as_ref()
        .ok_or("缺少輔助節點")?;
    for (_, n) in &tree.nodes {
        if !matches!(
            n.role(),
            Role::Button
                | Role::CheckBox
                | Role::TextInput
                | Role::Switch
                | Role::RadioButton
                | Role::SpinButton
                | Role::Slider
                | Role::Tab
                | Role::ComboBox
        ) {
            continue;
        }
        if let Some(rect) = n.bounds() {
            count += 1;
            if rect.x0 < -1. || rect.x1 > width as f64 + 1. {
                issues.push(format!(
                    "{} ({:.0}..{:.0})",
                    n.label().unwrap_or("控制項"),
                    rect.x0,
                    rect.x1
                ));
            }
        }
    }
    Ok((count, issues))
}

/// <summary>以同一寬度、主題、日期及資料重放。清單使用圖鑑正式登錄，後續新增元件會自動列入。</summary>
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let dir = std::path::PathBuf::from(args.next().ok_or("請指定新目錄")?);
    let select = args
        .next()
        .unwrap_or_default()
        .into_string()
        .map_err(|_| "無效的案例")?;
    std::fs::create_dir(&dir)?;
    let mut log = std::fs::File::create_new(dir.join("index.tsv"))?;
    writeln!(
        log,
        "key\tlabel\tgroup\ttheme\twidth\theight\tcontrols\toutside\tfindings"
    )?;
    let mut cases = PAGES
        .iter()
        .map(|&(key, title)| (key, title, "完整場景"))
        .collect::<Vec<_>>();
    cases.extend(MORE.iter().map(|&(key, title)| (key, title, "延伸場景")));
    cases.extend(
        catalog::entries()
            .iter()
            .map(|e| (e.id, e.display_name, e.level())),
    );
    let audit = select == "audit";
    let checkpoints = select == "checkpoints";
    if !audit
        && !checkpoints
        && !matches!(select.as_str(), "" | "pages" | "samples" | "more")
        && !cases.iter().any(|&(id, _, _)| id == select)
    {
        return Err("找不到指定畫面".into());
    }
    for dark in [false, true] {
        let tmp = fixture(dark)?;
        let mode = if dark { "dark" } else { "light" };
        for &(key, title, group) in &cases {
            let sample = key.starts_with("bricks.");
            if !(audit
                || (checkpoints && checkpoint(key).is_some())
                || select.is_empty()
                || select == key
                || (select == "pages" && group == "完整場景")
                || (select == "more" && group == "延伸場景")
                || (select == "samples" && sample))
            {
                continue;
            }
            for size in if sample {
                [[660, 500], [390, 650]]
            } else if key == "short-board" {
                [[1180, 420], [390, 420]]
            } else if key.starts_with("rows-") {
                [
                    [1180, 1440],
                    [390, if key == "rows-surfaces" { 3350 } else { 2220 }],
                ]
            } else {
                [[1180, 860], [390, 844]]
            } {
                let size = if checkpoints {
                    checkpoint(key).ok_or("缺少額外視窗尺寸")?
                } else {
                    size
                };
                let ctx = Context::default();
                ctx.enable_accesskit();
                let draw = mount(&ctx, tmp.path(), key, title, dark)?;
                let mut review = Review {
                    ctx,
                    draw,
                    canvas: Canvas::default(),
                    tick: 0,
                };
                match key {
                    "summary" => review.click("行程摘要")?,
                    "commands" => review.click("快速命令")?,
                    "appearance" => review.click("外觀")?,
                    "spacing" => review.click("版面")?,
                    "agenda" => review.click("會議準備")?,
                    "history" => review.click("預約紀錄")?,
                    "grid" | "rows-grid" => review.click("卡片")?,
                    "table" | "rows-table" => review.click("表格")?,
                    "filters" => review.click("展開篩選")?,
                    "remote" | "rows-remote" => {
                        review.click("套用條件")?;
                        review.tick += 60;
                    }
                    _ => {}
                }
                if audit {
                    // 同一個掛載連續跨越臨界寬度。每一步先讓換欄與捲軸穩定，再查核實際節點。
                    for w in [
                        320, 360, 390, 535, 536, 599, 600, 759, 760, 815, 816, 999, 1000, 1180,
                        1920,
                    ] {
                        let h = if w == 600 || w == 1180 { 420 } else { 844 };
                        for _ in 0..2 {
                            review.frame([w, h], vec![]);
                        }
                        let out = review.frame([w, h], vec![]);
                        let (count, issues) = bounds(&out, w)?;
                        geometry::trace(&dir, &format!("{key}-{mode}"), [w, h], &out)?;
                        writeln!(
                            log,
                            "{key}\t{title}\t{group}\t{mode}\t{w}\t{h}\t{count}\t{}\t{}",
                            issues.len(),
                            issues.join("、")
                        )?;
                    }
                    break;
                }
                for _ in 0..4 {
                    review.frame(size, vec![]);
                }
                let out = review.frame(size, vec![]);
                let [w, h] = size;
                let (count, issues) = bounds(&out, w)?;
                geometry::trace(&dir, &format!("{key}-{mode}"), size, &out)?;
                // 排版迭代可略過逐像素光柵化，仍執行相同的五幀和紋理更新。
                if std::env::var_os("BRICKS_LAYOUT_TRACE").as_deref() != Some("only".as_ref()) {
                    let pixels = review.canvas.paint(&review.ctx, out, size)?;
                    write_png(dir.join(format!("{key}-{mode}-{w}.png")), w, h, &pixels)?;
                }
                writeln!(
                    log,
                    "{key}\t{title}\t{group}\t{mode}\t{w}\t{h}\t{count}\t{}\t{}",
                    issues.len(),
                    issues.join("、")
                )?;
                if checkpoints {
                    break;
                }
            }
        }
    }
    Ok(())
}
