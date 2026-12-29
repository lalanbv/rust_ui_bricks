//! 使用視窗實際的基準點投遞輸入，不直接呼叫按鈕的處理函式。
use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2};
use std::error::Error;
struct Fixture {
    ctx: Context,
    app: Gallery,
    viewport: egui::Vec2,
    scale: f32,
}
impl Fixture {
    /// <summary>先完成字型載入與佈局回合，讓命中測試使用穩定的視窗座標。</summary>
    fn new() -> Result<Self, Box<dyn Error>> {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let app = Gallery::new(&ctx)?;
        let mut f = Self {
            ctx,
            app,
            viewport: vec2(1180., 1910.),
            scale: 2.,
        };
        f.frame(vec![]);
        f.frame(vec![]);
        Ok(f)
    }
    /// <summary>每一回合從原生事件走完整應用程式的繪製與控制項判斷。</summary>
    fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        self.window_frame(true, events)
    }
    /// <summary>視窗中斷及返回時，原始輸入與視口須回報同一焦點狀態。</summary>
    fn window_frame(&mut self, focused: bool, events: Vec<Event>) -> egui::FullOutput {
        let mut input = RawInput {
            focused,
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.viewport)),
            ..Default::default()
        };
        let viewport = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        viewport.focused = Some(focused);
        viewport.native_pixels_per_point = Some(self.scale);
        self.ctx.run(input, |ctx| {
            self.app.draw(ctx, None);
        })
    }
    /// <summary>依序送出移動、按下、拖曳和放開。按下點與放開點相同即為普通點擊。</summary>
    fn drag(&mut self, start: Pos2, end: Pos2) {
        let mouse = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(start)]);
        self.frame(vec![mouse(start, true)]);
        if start != end {
            self.frame(vec![Event::PointerMoved(start.lerp(end, 0.2))]);
            self.frame(vec![Event::PointerMoved(end)]);
        }
        self.frame(vec![mouse(end, false)]);
        self.frame(vec![]);
    }
    /// <summary>以參考畫面邏輯點觸發按鈕。</summary>
    fn click(&mut self, x: f32, y: f32) {
        self.drag(pos2(x, y), pos2(x, y));
    }
    /// <summary>以輔助節點的邏輯座標定位，按鈕尺寸和選單位置可隨主題改變。</summary>
    fn click_label(&mut self, label: &str) -> Result<(), Box<dyn Error>> {
        self.frame(vec![]);
        let tree = self
            .frame(vec![])
            .platform_output
            .accesskit_update
            .ok_or("沒有節點")?;
        let b = tree
            .nodes
            .iter()
            .find_map(|(_, n)| (n.label() == Some(label)).then(|| n.bounds()).flatten())
            .ok_or_else(|| format!("找不到 {label}"))?;
        self.click((b.x0 + b.x1) as f32 / 2., (b.y0 + b.y1) as f32 / 2.);
        Ok(())
    }
    /// <summary>完整按下與放開，防止測試殘留重複按鍵。</summary>
    fn press(&mut self, key: Key) {
        self.chord(key, Modifiers::NONE);
    }
    /// <summary>送入含修飾鍵的實際方向與命令，鍵盤焦點由元件決定。</summary>
    fn chord(&mut self, key: Key, modifiers: Modifiers) {
        let _ = self.chord_output(key, modifiers);
    }
    /// <summary>保留按下當幀的宿主輸出，避免放開或下一次重繪才修正的組字位置通過檢查。</summary>
    fn chord_output(&mut self, key: Key, modifiers: Modifiers) -> egui::PlatformOutput {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        let output = self.frame(vec![event(true)]).platform_output;
        self.frame(vec![event(false)]);
        output
    }
    /// <summary>逐次核對整個應用的輔助焦點，不能只比對可見文字。</summary>
    fn focus_is(&mut self, expected: &str) {
        let tree = self.frame(vec![]).platform_output.accesskit_update;
        let label = tree.as_ref().and_then(|tree| {
            tree.nodes
                .iter()
                .find(|(id, _)| *id == tree.focus)
                .and_then(|(_, n)| n.label())
        });
        assert_eq!(label, Some(expected));
    }
}
/// <summary>OVL-08、OVL-13。失焦返回後反向切換仍在當前層，逐層關閉只還原各自入口。</summary>
#[test]
fn nested_window_focus_return() -> Result<(), Box<dyn Error>> {
    for (width, scale) in [(450., 1.), (760., 1.5), (1180., 2.)] {
        modal_from_access_click(width, scale, false)?;
        modal_from_access_click(width, scale, true)?;
        let mut f = Fixture::new()?;
        f.viewport = vec2(width, 952.);
        f.scale = scale;
        f.app.start_at("bricks.dialog")?;
        f.click_label("編輯名稱")?;
        f.press(Key::Tab);
        f.focus_is("行程名稱");
        f.press(Key::Tab);
        f.focus_is("挑選建議名稱");
        for close_before_return in [false, true] {
            f.press(Key::Enter);
            f.press(Key::Tab);
            f.press(Key::Tab);
            f.focus_is("湖畔散步");
            if close_before_return {
                f.press(Key::Escape);
                f.focus_is("挑選建議名稱");
            }
            f.window_frame(false, vec![Event::WindowFocused(false), Event::PointerGone]);
            f.window_frame(false, vec![]);
            f.window_frame(true, vec![Event::WindowFocused(true)]);
            if close_before_return {
                f.focus_is("挑選建議名稱");
                f.press(Key::Enter);
                f.focus_is("關閉");
            } else {
                f.focus_is("湖畔散步");
                f.chord(Key::Tab, Modifiers::SHIFT);
                f.focus_is("雪山日出");
                f.chord(Key::Tab, Modifiers::SHIFT);
                f.focus_is("關閉");
            }
            f.chord(Key::Tab, Modifiers::SHIFT);
            f.focus_is("山谷夜景");
            f.press(Key::Escape);
            f.focus_is("挑選建議名稱");
        }
        f.press(Key::Escape);
        f.focus_is("編輯名稱");
    }
    Ok(())
}
/// <summary>輔助工具可以直接點擊，未必先要求按鈕聚焦。從空閒或編輯狀態進入都要立即交接。</summary>
fn modal_from_access_click(width: f32, scale: f32, editing: bool) -> Result<(), Box<dyn Error>> {
    use egui::accesskit::{Action, ActionRequest};
    let mut f = Fixture::new()?;
    f.viewport = vec2(width, 952.);
    f.scale = scale;
    if editing {
        f.app.start_at("catalog")?;
        f.frame(vec![]);
        f.click_label("搜尋元件")?;
        f.frame(vec![Event::Paste("模態對話框".into())]);
        f.focus_is("搜尋元件");
        assert!(f.frame(vec![]).platform_output.ime.is_some());
    } else {
        f.app.start_at("bricks.dialog")?;
    }
    for label in ["編輯名稱", "挑選建議名稱"] {
        f.frame(vec![]);
        let tree = f
            .frame(vec![])
            .platform_output
            .accesskit_update
            .ok_or("缺少視窗節點")?;
        let target = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(label) && !n.is_hidden())
            .ok_or("缺少模態入口")?
            .0;
        let opened = f.frame(vec![Event::AccessKitActionRequest(ActionRequest {
            target,
            action: Action::Click,
            data: None,
        })]);
        assert!(
            opened.platform_output.ime.is_none(),
            "打開 {label} 時殘留輸入法"
        );
        f.focus_is("關閉");
    }
    for (mods, next) in [(Modifiers::NONE, "雪山日出"), (Modifiers::SHIFT, "關閉")] {
        assert!(f.chord_output(Key::Tab, mods).ime.is_none());
        f.focus_is(next);
    }
    f.press(Key::Escape);
    f.focus_is("挑選建議名稱");
    f.press(Key::Escape);
    f.focus_is("編輯名稱");
    // 真正進入文字欄位後，新的編輯器仍可使用輸入法。
    f.press(Key::Enter);
    f.press(Key::Tab);
    f.focus_is("行程名稱");
    assert!(f.frame(vec![]).platform_output.ime.is_some());
    Ok(())
}
/// <summary>OVL-08。子層與父層皆不可讓全域快速命令覆蓋，全部收起後才可使用。</summary>
#[test]
fn nested_window_shortcuts() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    f.app.start_at("bricks.dialog")?;
    f.click_label("編輯名稱")?;
    f.click_label("挑選建議名稱")?;
    for target in ["挑選建議名稱", "編輯名稱"] {
        f.chord(Key::K, Modifiers::COMMAND);
        assert!(f.app.modal.is_none(), "快速命令遮住了元件對話框");
        f.press(Key::Escape);
        f.focus_is(target);
    }
    f.chord(Key::K, Modifiers::COMMAND);
    assert!(f.app.modal == Some(Panel::Commands));
    f.press(Key::Escape);
    f.focus_is("編輯名稱");
    f.press(Key::Enter);
    f.focus_is("關閉");
    f.press(Key::Escape);
    f.focus_is("編輯名稱");
    f.chord(Key::K, Modifiers::COMMAND);
    f.frame(vec![Event::Text("元件展廳".into())]);
    f.press(Key::Enter);
    assert_eq!(f.app.route, Route::Home);
    assert!(f.app.modal.is_none());
    f.frame(vec![]);
    assert!(f.ctx.memory(|m| m.focused().is_none()));
    Ok(())
}
/// <summary>OVL-08。命令面板只在搜尋、目前結果與關閉間循環，長清單的捲軸不應成為無名稱焦點。</summary>
#[test]
fn command_palette_named_focus_cycle() -> Result<(), Box<dyn Error>> {
    for (width, scale) in [(450., 1.), (760., 1.5), (1180., 2.)] {
        let mut f = Fixture::new()?;
        f.viewport = vec2(width, 620.);
        f.scale = scale;
        f.app.start_at("catalog")?;
        f.frame(vec![]);
        f.chord(Key::K, Modifiers::COMMAND);
        // 直接重播背景搜尋欄的輔助請求。窄窗、寬窗及不同倍率必須經過同一份模態隔離。
        use egui::accesskit::{Action, ActionData, ActionRequest, Role};
        let tree = f
            .frame(vec![])
            .platform_output
            .accesskit_update
            .ok_or("缺少命令面板節點")?;
        let (search, field) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("搜尋元件"))
            .ok_or("圖鑑搜尋")?;
        assert!(field.is_hidden());
        assert!(tree.nodes.iter().any(|(_, n)| n.role() == Role::Dialog
            && n.label() == Some("快速命令")
            && n.is_modal()
            && !n.is_hidden()
            && !n.children().is_empty()));
        let denied = f.frame(vec![Event::AccessKitActionRequest(ActionRequest {
            action: Action::SetValue,
            target: *search,
            data: Some(ActionData::Value("不應寫入背景".into())),
        })]);
        let current = denied
            .platform_output
            .accesskit_update
            .ok_or("缺少圖鑑節點")?;
        assert_ne!(current.focus, *search);
        assert!(
            current
                .nodes
                .iter()
                .any(|(id, n)| id == search && n.is_hidden() && n.value() == field.value())
        );
        f.press(Key::ArrowDown);
        assert!(f.frame(vec![]).platform_output.ime.is_some());
        let leave = f.chord_output(Key::Tab, Modifiers::NONE);
        assert!(leave.ime.is_none(), "焦點交給結果時仍留有搜尋欄的輸入位置");
        f.focus_is("元件展廳");
        let back = f.chord_output(Key::Tab, Modifiers::SHIFT);
        assert!(back.ime.is_some(), "反向返回搜尋欄時未提供組字位置");
        f.focus_is("搜尋目的地、元件或頁面");
        f.press(Key::Tab);
        f.press(Key::ArrowDown);
        f.focus_is("範例工作台");
        f.press(Key::Tab);
        f.focus_is("關閉");
        assert!(f.chord_output(Key::Tab, Modifiers::NONE).ime.is_some());
        f.focus_is("搜尋目的地、元件或頁面");
        for expected in ["關閉", "範例工作台", "搜尋目的地、元件或頁面"] {
            let out = f.chord_output(Key::Tab, Modifiers::SHIFT);
            assert_eq!(out.ime.is_some(), expected == "搜尋目的地、元件或頁面");
            f.focus_is(expected);
        }
        f.frame(vec![Event::Text("找不到這個目的地".into())]);
        assert!(f.chord_output(Key::Tab, Modifiers::NONE).ime.is_none());
        f.focus_is("關閉");
        assert!(f.chord_output(Key::Tab, Modifiers::SHIFT).ime.is_some());
        f.focus_is("搜尋目的地、元件或頁面");
        assert!(f.chord_output(Key::Escape, Modifiers::NONE).ime.is_none());
        assert!(f.app.modal.is_none());
        assert_eq!(f.app.route, Route::Catalog);
        f.chord(Key::K, Modifiers::COMMAND);
        f.press(Key::ArrowDown);
        assert!(f.frame(vec![]).platform_output.ime.is_some());
        assert!(f.chord_output(Key::Enter, Modifiers::NONE).ime.is_none());
        assert!(f.app.modal.is_none());
        assert_eq!(f.app.route, Route::Home);
    }
    Ok(())
}
/// <summary>視窗失焦、重複按鍵與不同快捷鍵均不能打開命令，回到前景後仍可正常開啟。</summary>
#[test]
fn command_shortcut_only_on_fresh_input() -> Result<(), Box<dyn Error>> {
    for route in ["home", "catalog", "templates"] {
        let mut f = Fixture::new()?;
        f.app.start_at(route)?;
        let event = |pressed, repeat| Event::Key {
            key: Key::K,
            physical_key: Some(Key::K),
            pressed,
            repeat,
            modifiers: Modifiers::COMMAND,
        };
        f.window_frame(false, vec![Event::WindowFocused(false), event(true, false)]);
        assert!(f.app.modal.is_none());
        f.window_frame(true, vec![Event::WindowFocused(true), event(false, false)]);
        f.chord(Key::K, Modifiers::COMMAND | Modifiers::SHIFT);
        assert!(f.app.modal.is_none());
        f.frame(vec![event(true, false)]);
        assert!(f.app.modal == Some(Panel::Commands));
        f.press(Key::Escape);
        f.frame(vec![event(true, true)]);
        assert!(f.app.modal.is_none());
        f.frame(vec![event(false, false)]);
        f.chord(Key::K, Modifiers::COMMAND);
        assert!(f.app.modal == Some(Panel::Commands));
    }
    Ok(())
}
/// <summary>圖一的初值與價格計算。已佔座位不可選，日期區間要求兩個端點。</summary>
#[test]
fn quote_and_seat() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    assert_eq!(f.app.total(), 1924);
    assert_eq!(f.app.calendar.selected_nights(), Some(4));
    f.click(798., 609.);
    assert_eq!(f.app.selected, (4, 5));
    f.click(798., 567.);
    assert_eq!(f.app.selected, (0, 0));
    assert_eq!(f.app.total(), 1954);
    f.click(1130., 391.);
    assert_eq!(f.app.total(), 3908);
    f.click(245., 416.);
    assert_eq!(f.app.total(), 3508);
    f.click(155., 371.);
    assert_eq!(f.app.total(), 2300);
    f.click(794., 375.);
    assert_eq!(f.app.calendar.selected_nights(), None);
    f.click(886., 375.);
    assert_eq!(f.app.calendar.selected_nights(), Some(3));
    assert_eq!(f.app.total(), 1770);
    f.click(946., 260.);
    assert_eq!(
        (f.app.calendar.view_month, f.app.calendar.view_year),
        (1, 2027)
    );
    f.click(915., 260.);
    assert_eq!(f.app.calendar.view_month, 12);
    f.click(1040., 455.);
    assert!(f.app.modal == Some(Panel::Confirm));
    f.press(Key::Escape);
    assert!(f.app.modal.is_none());
    Ok(())
}
/// <summary>驗證欄完整貼上、預算拖動、摘要與命令搜尋。</summary>
#[test]
fn controls_and_commands() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    f.click(108., 270.);
    f.frame(vec![Event::Paste(" 12-345".into())]);
    let mut digits = [0; 5];
    assert_eq!(f.app.otp.write_filled(&mut digits), 5);
    assert_eq!(digits, *b"12345");
    f.press(Key::Backspace);
    assert!(!f.app.otp.is_complete());
    f.drag(pos2(119., 481.), pos2(263., 481.));
    assert_eq!(f.app.budget, 12000);
    f.click(155., 748.);
    assert!(f.app.currency.swapped);
    f.click_label("行程摘要")?;
    assert!(f.app.modal == Some(Panel::Summary));
    f.press(Key::Escape);
    f.click(389., 253.);
    assert!(f.app.modal == Some(Panel::Commands));
    f.frame(vec![Event::Text("沖繩".into())]);
    assert_eq!(f.app.commands.query(), "沖繩");
    f.press(Key::Enter);
    assert_eq!(f.app.carousel, 2);
    assert!(f.app.modal.is_none());
    Ok(())
}
/// <summary>輪播支援按鈕、橫向手勢與循環。行程拖動要改變提交順序。</summary>
#[test]
fn carousel_and_itinerary() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    f.click(344., 413.);
    assert_eq!(f.app.carousel, 3);
    f.click(678., 413.);
    assert_eq!(f.app.carousel, 0);
    f.drag(pos2(587., 399.), pos2(392., 406.));
    assert_eq!(f.app.carousel, 1);
    f.drag(pos2(669., 673.), pos2(669., 824.));
    assert_eq!(f.app.sort.committed_slice(), [2, 3, 1, 4]);
    f.click(669., 673.);
    f.press(Key::ArrowDown);
    assert_eq!(f.app.sort.preview_slice(), [3, 2, 1, 4]);
    f.press(Key::Escape);
    assert_eq!(f.app.sort.committed_slice(), [2, 3, 1, 4]);
    Ok(())
}
/// <summary>長頁實際捲動後，表頭、分頁、憑證及定位都使用捲動後的點擊位置。</summary>
#[test]
fn scroll_and_footer() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    f.viewport = vec2(1180., 920.);
    f.frame(vec![]);
    f.frame(vec![]);
    f.frame(vec![
        Event::PointerMoved(pos2(502., 460.)),
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., -2200.),
            modifiers: Modifiers::NONE,
        },
    ]);
    for _ in 0..50 {
        f.frame(vec![]);
    }
    let y = 990.;
    assert_eq!(f.app.tools.rows()[0].0, "NH-824");
    f.click(594., 1339. - y);
    assert_eq!(f.app.tools.rows()[0].0, "BR-116");
    f.click(637., 1560. - y);
    assert_eq!(f.app.tools.table.pagination().page_index, 1);
    f.click(128., 1237. - y);
    f.frame(vec![Event::Text("大阪".into())]);
    assert_eq!(f.app.tools.rows().len(), 2);
    assert_eq!(f.app.tools.table.pagination().page_index, 0);
    f.click(930., 1272. - y);
    assert_eq!(f.app.tools.files.len(), 2);
    f.click(1105., 1420. - y);
    assert_eq!(f.app.tools.files.len(), 1);
    f.click(874., 1710. - y);
    assert_eq!(f.app.tools.side, 2);
    f.click(895., 1755. - y);
    assert_eq!(f.app.toast.len(), 3);
    Ok(())
}
/// <summary>縮放和分欄切換時，顯示名稱不可穿過右邊界。由畫面上的標題驗證每個區塊都曾繪製。</summary>
#[test]
fn wrap_and_scale() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    for width in [
        320., 360., 390., 450., 560., 759., 760., 895., 999., 1000., 1180., 1540.,
    ] {
        for scale in [1., 1.25, 2.] {
            f.scale = scale;
            f.viewport = vec2(width, 6800.);
            f.frame(vec![]);
            let frame = f.frame(vec![]);
            let mut titles = 0;
            for shape in frame.shapes {
                if let egui::Shape::Text(text) = shape.shape {
                    let label = text.galley.text();
                    let right = text.pos.x + text.galley.size().x;
                    assert!(
                        text.pos.x >= -1. && right <= width + 1.,
                        "{width} {scale} {label} {:?}..{right}",
                        text.pos
                    );
                    if [
                        content::HEADLINE,
                        "往返總價",
                        "第 2 天",
                        "預算上限",
                        "TanStack Table ·",
                        "React Dropzone ·",
                        "Floating UI 箭頭",
                    ]
                    .iter()
                    .any(|s| label.starts_with(s))
                    {
                        titles += 1;
                    }
                }
            }
            assert_eq!(titles, 7, "{width} {scale}");
        }
    }
    Ok(())
}

/// <summary>以原稿位置核對共用卡片，應用持有選取索引、換算方向與退票確認。</summary>
#[test]
fn shared_card_positions_and_actions() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let before = f.app.toast.len();
    f.click(125., 630.);
    assert_eq!(f.app.toast.len(), before + 1);
    f.click(155., 748.);
    assert_eq!(f.app.currency.sides()[0], ("日元", "10,000"));
    f.click(351., 1084.);
    assert_eq!(f.app.fare_day, 0);
    f.press(Key::ArrowRight);
    assert_eq!(f.app.fare_day, 1);
    f.press(Key::End);
    assert_eq!(f.app.fare_day, 6);
    f.click(91., 982.);
    assert!(f.app.modal == Some(Panel::Refund));
    f.press(Key::Escape);
    assert!(f.app.modal.is_none());
    Ok(())
}

/// <summary>從原生節點找點擊位置，檢查切頁、檔案、換色與返回展廳。只在隔離目錄寫入。</summary>
#[test]
fn settings_round_trip() -> Result<(), Box<dyn Error>> {
    use rust_ui_bricks::{
        SettingsCenter,
        tokens::{BrandPreset, SurfaceStyle, ThemeMode},
    };
    let dir = rust_ui_bricks::desktop::PreviewDirectory::new()?;
    let saved = dir.path().join("settings.json");
    let mut f = Fixture::new()?;
    f.app.settings = Some(Box::new(SettingsCenter::at(dir.path())?));
    f.click(1129., 390.);
    let quote = f.app.total();
    f.click_label("設定中心")?;
    assert!(f.app.route == Route::Settings);
    f.viewport = vec2(760., 785.);
    f.frame(vec![]);
    let press = |f: &mut Fixture, label: &str| -> Result<(), Box<dyn Error>> {
        let tree = f
            .frame(vec![])
            .platform_output
            .accesskit_update
            .ok_or("未建立輔助節點")?;
        let bounds = tree
            .nodes
            .iter()
            .find_map(|(_, n)| {
                if n.label() == Some(label) {
                    n.bounds()
                } else {
                    None
                }
            })
            .ok_or_else(|| format!("找不到 {label}"))?;
        f.click(
            (bounds.x1 + bounds.x0) as f32 / 2.,
            (bounds.y1 + bounds.y0) as f32 / 2.,
        );
        Ok(())
    };
    press(&mut f, "北站 · 港區")?;
    let id = f.app.settings.as_ref().ok_or("無設定")?.draft().station_id;
    press(&mut f, "北站 · 山城區（暫停服務）")?;
    press(&mut f, "外觀與品牌 · 紫韻")?;
    press(&mut f, "表面材質 · 玻璃")?;
    // 在原本的短視窗中用分類定位頁面下半部的密度選項。
    press(&mut f, "版面")?;
    press(&mut f, "緊湊")?;
    press(&mut f, "全部")?;
    press(&mut f, "深色模式")?;
    let current = f.app.settings.as_ref().ok_or("無設定")?;
    assert_eq!(current.draft().station_id, id);
    assert_eq!(current.draft().brand, BrandPreset::Plum);
    assert_eq!(current.draft().mode, ThemeMode::Dark);
    assert_eq!(current.draft().surface, SurfaceStyle::Glass);
    assert_ne!(current.saved().brand, BrandPreset::Plum);
    assert!(!saved.exists());
    press(&mut f, "儲存設定")?;
    assert!(saved.exists());
    let other = SettingsCenter::at(dir.path())?;
    assert_eq!(other.saved().brand, BrandPreset::Plum);
    assert_eq!(other.saved().mode, ThemeMode::Dark);
    assert_eq!(other.saved().surface, SurfaceStyle::Glass);
    assert_eq!(other.saved().station_id, id);
    press(&mut f, "外觀與品牌 · 松綠")?;
    press(&mut f, "放棄變更")?;
    f.frame(vec![]);
    f.press(Key::Escape);
    f.frame(vec![]);
    assert_eq!(
        f.app.settings.as_ref().ok_or("無設定")?.draft().brand,
        BrandPreset::Sage
    );
    press(&mut f, "返回上一頁")?;
    assert_eq!(f.app.route, Route::Home);
    assert_eq!(f.app.total(), quote);
    assert_eq!(
        f.app.settings.as_ref().ok_or("無設定")?.palette().blue,
        other.palette().blue
    );
    f.viewport = vec2(1180., 920.);
    f.frame(vec![]);
    f.frame(vec![]);
    f.click(866., 190.);
    assert_eq!(
        f.app.settings.as_ref().ok_or("設定")?.palette(),
        other.palette()
    );

    // 新視窗毋須先進設定頁。核對真實繪製位置、玻璃底色與點擊範圍一起移動。
    let mut fresh = Fixture::new()?;
    fresh.app.restore(Ok(other));
    assert_eq!(
        fresh.app.settings.as_ref().ok_or("設定")?.palette(),
        f.app.settings.as_ref().ok_or("設定")?.palette()
    );
    fresh.frame(vec![]);
    let frame = fresh.frame(vec![]);
    let mut cards = vec![];
    for entry in &frame.shapes {
        if let egui::Shape::Vec(parts) = &entry.shape {
            for part in parts {
                if let egui::Shape::Rect(r) = part
                    && r.rect.left() == 20.
                    && r.rect.width() == 270.
                    && r.fill.a() > 100
                    && r.fill.a() < 255
                {
                    cards.push(r.rect);
                }
            }
        }
    }
    assert_eq!(cards.len(), 4);
    assert_eq!(cards[1].top() - cards[0].bottom(), 12.);
    assert_eq!(cards[2].top() - cards[1].bottom(), 12.);
    fresh.click(cards[2].center().x, cards[2].center().y);
    assert!(fresh.app.currency.swapped);
    assert_eq!(fresh.app.passengers, 1);
    Ok(())
}

/// <summary>頂部保留主要入口。舊工坊連結定位向量元件，紀錄應用和獨立航班比較命令仍保留行程。</summary>
#[test]
fn records_and_flights_are_distinct_destinations() -> Result<(), Box<dyn Error>> {
    let dir = rust_ui_bricks::desktop::PreviewDirectory::new()?;
    let mut f = Fixture::new()?;
    f.app
        .restore(rust_ui_bricks::SettingsCenter::at(dir.path()));
    f.click(1129., 390.);
    let quote = f.app.total();
    for page in [
        "home",
        "catalog",
        "board",
        "dashboard",
        "preferences",
        "dates",
        "surfaces",
        "settings",
    ] {
        f.app.start_at(page)?;
        let tree = f
            .frame(vec![])
            .platform_output
            .accesskit_update
            .ok_or("缺少節點")?;
        for (_, node) in tree.nodes {
            assert!(
                !matches!(
                    node.label(),
                    Some(
                        "自定義工坊"
                            | "紀錄瀏覽器"
                            | "海岸設計室"
                            | "深空冰川"
                            | "冰川清透"
                            | "範本"
                    )
                ),
                "{page} {:?}",
                node.label()
            );
        }
    }
    f.app.start_at("records")?;
    f.frame(vec![]);
    assert_eq!(f.app.route, Route::Records);
    assert_eq!(
        f.app
            .records
            .as_ref()
            .ok_or("紀錄未掛載")?
            .model()
            .scope_counts()
            .total,
        14
    );
    f.app.start_at("remote")?;
    f.frame(vec![]);
    assert_eq!(f.app.route, Route::Board);
    assert_eq!(f.app.example, 5);
    for (page, key) in [
        ("studio", "bricks.vector_preview"),
        ("bricks.data_table", "bricks.data_table"),
        ("bricks.account", "bricks.account"),
    ] {
        f.app.start_at(page)?;
        assert_eq!(f.app.catalog.as_ref().and_then(|c| c.current()), Some(key));
    }
    f.click_label("元件展廳")?;
    assert_eq!(f.app.total(), quote);
    f.viewport = vec2(1180., 920.);
    f.frame(vec![]);
    f.frame(vec![]);
    f.click(389., 253.);
    f.frame(vec![Event::Text("航班比較".into())]);
    f.press(Key::Enter);
    // 按鍵放開時已完成捲動。直接核對航班卡標題進入目前視窗。
    let rendered = f.frame(vec![]);
    let y = rendered
        .shapes
        .iter()
        .find_map(|part| match &part.shape {
            egui::Shape::Text(text) if text.galley.text().starts_with("TanStack Table") => {
                Some(text.pos.y)
            }
            _ => None,
        })
        .ok_or("航班標題未進入視窗")?;
    assert!((65.0..220.).contains(&y), "航班標題在 {y}");
    assert_eq!(f.app.route, Route::Home);
    assert_eq!(std::fs::read_dir(dir.path())?.count(), 0);
    Ok(())
}

/// <summary>由導覽列及命令開啟同一個圖鑑。返回保留先前的旅費與選座，切換主題後各頁同步更新。</summary>
#[test]
fn catalog_routes() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    f.click(1129., 390.);
    let initial = (f.app.total(), f.app.selected);
    let dir = rust_ui_bricks::desktop::PreviewDirectory::new()?;
    f.app
        .restore(rust_ui_bricks::SettingsCenter::at(dir.path()));
    f.click_label("元件圖鑑")?;
    assert_eq!(f.app.route, Route::Catalog);
    f.click_label("收藏雪山行程")?;
    f.click_label("設定中心")?;
    f.click_label("外觀與品牌 · 二次元")?;
    f.click_label("深色模式")?;
    f.click_label("表面材質 · 賽璐璐")?;
    f.click_label("儲存設定")?;
    f.click_label("返回上一頁")?;
    assert_eq!(f.app.route, Route::Catalog);
    f.click_label("取消收藏")?;
    let style = f.app.settings.as_ref().ok_or("無設定")?.palette();
    assert_eq!(style.brand, bricks_tokens::BrandPreset::Anime);
    assert_eq!(style.mode, bricks_tokens::ThemeMode::Dark);
    assert_eq!(style.cards.material, bricks_tokens::SurfaceStyle::Cel);
    f.click_label("元件展廳")?;
    assert_eq!((f.app.total(), f.app.selected), initial);
    f.click(389., 253.);
    f.frame(vec![Event::Text("元件圖鑑".into())]);
    f.press(Key::Enter);
    assert_eq!(f.app.route, Route::Catalog);
    f.click_label("展廳快速定位")?;
    f.click_label("輪播、行程與趨勢")?;
    assert_eq!(f.app.route, Route::Home);
    assert_eq!((f.app.total(), f.app.selected), initial);
    Ok(())
}

/// <summary>向量元件接收拖曳與播放，行程頁獨立持有票價動畫偏好。</summary>
#[test]
fn vector_preview_and_motion() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    f.click_label("票價數字平滑過渡")?;
    assert!(!f.app.motion);
    f.app.start_at("vector")?;
    f.frame(vec![]);
    f.frame(vec![]);
    // 直接走整合圖鑑的拖曳預覽，避免只有複製出去的範例顯示區域開關。
    rust_ui_bricks::svg::set_paused(&f.ctx, false);
    f.click_label("此區減少動效")?;
    assert!(!rust_ui_bricks::svg::paused(&f.ctx));
    f.click_label("暫停此視窗的向量動畫以定位")?;
    assert!(rust_ui_bricks::svg::paused(&f.ctx));
    rust_ui_bricks::svg::seek(&f.ctx, Duration::from_millis(420));
    f.click_label("重設範例")?;
    assert_eq!(
        rust_ui_bricks::svg::position(&f.ctx),
        Duration::from_millis(420)
    );
    let playback = if cfg!(target_os = "macos") && rust_ui_bricks::svg::reduced_motion() {
        "暫停此視窗的向量動畫以定位"
    } else {
        "播放標誌動畫"
    };
    f.click_label(playback)?;
    assert!(!rust_ui_bricks::svg::paused(&f.ctx));
    #[cfg(target_os = "macos")]
    {
        f.click_label("標誌原稿 · 深色雙語")?;
        f.frame(vec![]);
        f.frame(vec![]);
        f.click_label("預覽淺色底")?;
        f.frame(vec![]);
        f.click_label("預覽深色底")?;
        let view = &f.app.catalog.as_ref().ok_or("未建立圖鑑")?.vector;
        assert_eq!(
            view.selected_logo(),
            Some(rust_ui_bricks::BrandLogo::BilingualDark)
        );
        let area = view.rect.ok_or("缺少標誌區")?;
        assert!(area.width() >= 300. && (area.aspect_ratio() - 476. / 92.).abs() < 0.02);
    }
    // 使用真的視窗拖曳事件，確定錯誤回復、還原和退場都不損及下方的附件清單。
    let svg = egui::DroppedFile {
        name:"pulse.svg".into(),
        bytes:Some(br#"<svg viewBox="0 0 40 40"><circle cx="20" cy="20" r="15"><animate attributeName="opacity" values="1;0;1" repeatCount="indefinite" dur="1s"/></circle></svg>"#.as_slice().into()),
        ..Default::default()
    };
    let offer = |f: &mut Fixture, file: egui::DroppedFile| {
        let raw = RawInput {
            dropped_files: vec![file],
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, f.viewport)),
            ..Default::default()
        };
        let _ = f.ctx.run(raw, |ctx| {
            f.app.draw(ctx, None);
        });
    };
    let count = f.app.tools.files.len();
    offer(&mut f, svg.clone());
    assert!(
        f.app
            .catalog
            .as_ref()
            .ok_or("未建立圖鑑")?
            .vector
            .selected_logo()
            .is_none()
    );
    let digest = f
        .app
        .catalog
        .as_ref()
        .ok_or("未建立圖鑑")?
        .vector
        .image
        .as_ref()
        .ok_or("向量拖曳未載入")?
        .sha256()
        .to_owned();
    // 搜尋輸入法尚未交付的讀音可能沒有任何結果。取消、確認和失焦都不能誤卸載使用者的動態圖片。
    f.click_label("搜尋元件")?;
    let candidate = || Event::Ime(egui::ImeEvent::Preedit("xiangliang".into()));
    let commit = |text: &str| Event::Ime(egui::ImeEvent::Commit(text.into()));
    let retained = |f: &Fixture| -> Result<(), Box<dyn Error>> {
        let catalog = f.app.catalog.as_ref().ok_or("圖鑑應持續掛載")?;
        assert_eq!(catalog.current(), Some("bricks.vector_preview"));
        assert_eq!(
            catalog
                .vector
                .image
                .as_ref()
                .ok_or("組字期間不得卸載向量圖")?
                .sha256(),
            digest
        );
        Ok(())
    };
    f.frame(vec![Event::Ime(egui::ImeEvent::Enabled), candidate()]);
    retained(&f)?;
    f.frame(vec![]);
    retained(&f)?;
    f.frame(vec![
        Event::Ime(egui::ImeEvent::Preedit(String::new())),
        Event::Ime(egui::ImeEvent::Disabled),
    ]);
    retained(&f)?;
    f.frame(vec![candidate()]);
    f.window_frame(false, vec![]);
    f.window_frame(true, vec![commit("按鈕")]);
    retained(&f)?;
    f.click_label("搜尋元件")?;
    f.frame(vec![Event::Ime(egui::ImeEvent::Enabled), candidate()]);
    f.frame(vec![commit("向量"), candidate()]);
    retained(&f)?;
    f.frame(vec![commit("圖片"), Event::Ime(egui::ImeEvent::Disabled)]);
    retained(&f)?;
    // 放寬搜尋後向量預覽仍在範圍內，應保留已匯入的圖片和原選取。
    f.click_label("清除搜尋元件")?;
    retained(&f)?;
    assert!(
        f.app
            .catalog
            .as_ref()
            .ok_or("未建立圖鑑")?
            .vector
            .rect
            .is_some()
    );
    let period = f
        .app
        .catalog
        .as_ref()
        .ok_or("未建立圖鑑")?
        .vector
        .image
        .as_ref()
        .and_then(|i| i.longest_cycle())
        .ok_or("動畫週期遺失")?;
    assert_eq!(
        rust_ui_bricks::preview_range(Duration::from_micros(69_456_123), period),
        (Duration::from_secs(69), 456, 999)
    );
    assert_eq!(
        rust_ui_bricks::preview_range(Duration::from_millis(4_680), Duration::from_secs(66)),
        (Duration::ZERO, 4_680, 65_999)
    );
    offer(
        &mut f,
        egui::DroppedFile {
            name: "invalid.svg".into(),
            bytes: Some(b"<svg><script/></svg>".as_slice().into()),
            ..Default::default()
        },
    );
    assert!(
        f.app
            .catalog
            .as_ref()
            .ok_or("未建立圖鑑")?
            .vector
            .error
            .is_some()
    );
    assert_eq!(
        f.app
            .catalog
            .as_ref()
            .ok_or("未建立圖鑑")?
            .vector
            .image
            .as_ref()
            .ok_or("錯誤取代已載入圖形")?
            .sha256(),
        digest
    );
    assert_eq!(count, f.app.tools.files.len());
    f.frame(vec![]);
    f.frame(vec![]);
    f.click_label("還原鏽磚標誌")?;
    assert!(
        f.app
            .catalog
            .as_ref()
            .ok_or("未建立圖鑑")?
            .vector
            .image
            .is_none()
            && f.app
                .catalog
                .as_ref()
                .ok_or("未建立圖鑑")?
                .vector
                .error
                .is_none()
    );
    f.frame(vec![]);
    // 未提供系統偏好的平台首幀預設暫停，先明確選擇播放再驗證切換。
    rust_ui_bricks::svg::set_paused(&f.ctx, false);
    f.frame(vec![]);
    f.click_label(playback)?;
    assert!(rust_ui_bricks::svg::paused(&f.ctx));
    rust_ui_bricks::svg::seek(&f.ctx, Duration::from_millis(4680));
    f.frame(vec![]);
    assert_eq!(
        rust_ui_bricks::svg::position(&f.ctx),
        Duration::from_millis(4680)
    );
    f.click_label(playback)?;
    assert!(!rust_ui_bricks::svg::paused(&f.ctx));
    offer(&mut f, svg);
    assert!(
        f.app
            .catalog
            .as_ref()
            .ok_or("未建立圖鑑")?
            .vector
            .image
            .is_some()
    );
    f.click_label("元件展廳")?;
    assert!(f.app.modal.is_none());
    assert!(
        f.app
            .catalog
            .as_ref()
            .ok_or("未建立圖鑑")?
            .vector
            .image
            .is_none()
    );
    assert!(!f.app.motion);
    Ok(())
}

/// <summary>由展廳點進工作台，操作卡片中的表單、版面和復原，核對往返後的選座和總價。</summary>
#[test]
fn workbench_keeps_live_state() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let original = f.app.board.layout();
    let total = f.app.total();
    let selected = f.app.selected;
    f.click_label("範例工作台")?;
    assert!(f.app.route == Route::Board);
    f.click_label("只看直飛")?;
    assert_eq!(f.app.total(), total - 200);
    f.click_label("置頂 往返日期")?;
    let pinned = f.app.board.layout();
    assert_eq!(pinned[0], ("dates", 0, true));
    f.click_label("移動 航班偏好，空白鍵取放，方向鍵定位")?;
    f.press(Key::ArrowRight);
    f.press(Key::Space);
    let moved = f.app.board.layout();
    assert_eq!(moved[1], ("flight", 1, false));
    f.click_label("復原")?;
    assert_eq!(f.app.board.layout(), pinned);
    f.click_label("重做")?;
    assert_eq!(f.app.board.layout(), moved);
    f.click_label("返回展廳")?;
    assert!(f.app.route != Route::Board);
    assert_eq!(f.app.total(), total - 200);
    assert_eq!(f.app.selected, selected);
    f.click_label("範例工作台")?;
    assert_eq!(f.app.board.layout(), moved);
    f.click_label("還原版面")?;
    assert_eq!(f.app.board.layout(), original);
    assert!(!f.app.direct);
    f.click_label("查看航班")?;
    assert!(f.app.route != Route::Board);
    Ok(())
}

/// <summary>從展廳操作儲存與讀回。重開後只還原跨欄排列、置頂狀態，行程和復原歷史保持初值。</summary>
#[test]
fn board_window_round_trip() -> Result<(), Box<dyn Error>> {
    let dir = rust_ui_bricks::desktop::PreviewDirectory::new()?;
    let open = || -> Result<Fixture, Box<dyn Error>> {
        let mut f = Fixture::new()?;
        f.app
            .restore(rust_ui_bricks::SettingsCenter::at(dir.path()));
        f.click_label("範例工作台")?;
        Ok(f)
    };
    let mut f = open()?;
    let original = f.app.board.layout();
    f.click_label("只看直飛")?;
    f.click_label("置頂 往返日期")?;
    f.click_label("移動 航班偏好，空白鍵取放，方向鍵定位")?;
    f.press(Key::ArrowRight);
    f.press(Key::Space);
    let saved = f.app.board.layout();
    let path = dir.path().join("board-journey.json");
    assert!(!path.exists());
    f.click_label("儲存版面")?;
    assert!(path.is_file());
    assert!(!dir.path().join("settings.json").exists());
    assert!(!f.app.direct);
    drop(f);
    let mut f = open()?;
    assert_eq!(f.app.board.layout(), saved);
    assert!(f.app.direct);
    assert!(!f.app.board.can_undo());
    f.click_label("還原版面")?;
    assert_eq!(f.app.board.layout(), original);
    f.click_label("讀回版面")?;
    assert_eq!(f.app.board.layout(), saved);
    f.click_label("復原")?;
    assert_eq!(f.app.board.layout(), original);
    for pressed in [true, false] {
        f.frame(vec![Event::Key {
            key: Key::S,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }]);
    }
    assert_eq!(open()?.app.board.layout(), original);
    Ok(())
}

/// <summary>第二個視窗儲存時不會蓋掉第一個視窗的更新。使用者可讀回，再復原至自己未儲存的排列。</summary>
#[test]
fn board_stale_window() -> Result<(), Box<dyn Error>> {
    let dir = rust_ui_bricks::desktop::PreviewDirectory::new()?;
    let mut a = Fixture::new()?;
    let mut b = Fixture::new()?;
    for f in [&mut a, &mut b] {
        f.app
            .restore(rust_ui_bricks::SettingsCenter::at(dir.path()));
        f.click_label("範例工作台")?;
    }
    a.click_label("置頂 往返日期")?;
    a.click_label("儲存版面")?;
    let path = dir.path().join("board-journey.json");
    let original = std::fs::read(&path)?;
    b.click_label("置頂 航班偏好")?;
    let local = b.app.board.layout();
    assert_ne!(local, a.app.board.layout());
    b.click_label("儲存版面")?;
    assert_eq!(std::fs::read(&path)?, original);
    assert_eq!(b.app.board.layout(), local);
    b.click_label("讀回版面")?;
    assert_eq!(b.app.board.layout(), a.app.board.layout());
    b.click_label("復原")?;
    assert_eq!(b.app.board.layout(), local);
    b.click_label("儲存版面")?;
    a.click_label("讀回版面")?;
    assert_eq!(a.app.board.layout(), local);
    Ok(())
}

/// <summary>用收合導覽跨頁，檢查主題、查詢與行程保留，確認小視窗仍能捲到設定頁底部。</summary>
#[test]
fn unified_narrow_routes() -> Result<(), Box<dyn Error>> {
    let dir = rust_ui_bricks::desktop::PreviewDirectory::new()?;
    let mut f = Fixture::new()?;
    f.app
        .restore(rust_ui_bricks::SettingsCenter::at(dir.path()));
    f.viewport = vec2(450., 580.);
    f.app.start_at("bricks.date_range_picker")?;
    f.frame(vec![]);
    assert_eq!(
        f.app.catalog.as_ref().and_then(|c| c.current()),
        Some("bricks.date_range_picker")
    );
    f.click_label("導覽選單，元件圖鑑")?;
    f.click_label("設定中心")?;
    assert_eq!(f.app.route, Route::Settings);
    for _ in 0..9 {
        f.frame(vec![
            Event::PointerMoved(pos2(212., 452.)),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., -520.),
                modifiers: Modifiers::NONE,
            },
        ]);
    }
    for _ in 0..32 {
        f.frame(vec![]);
    }
    f.click_label("表面材質 · 玻璃")?;
    assert_eq!(
        f.app.settings.as_ref().ok_or("缺少設定")?.draft().surface,
        bricks_tokens::SurfaceStyle::Glass
    );
    f.click_label("放棄變更")?;
    f.click_label("導覽選單，設定中心")?;
    assert_eq!(f.app.route, Route::Settings);
    f.press(Key::Escape);
    f.click_label("導覽選單，設定中心")?;
    f.click_label("範例工作台")?;
    assert_eq!(f.app.route, Route::Board);
    f.click_label("旅程偏好")?;
    f.click_label("導覽選單，範例工作台")?;
    f.click_label("元件圖鑑")?;
    assert_eq!(f.app.route, Route::Catalog);
    assert_eq!(
        f.app.catalog.as_ref().and_then(|c| c.current()),
        Some("bricks.date_range_picker")
    );
    assert!(!dir.path().join("settings.json").exists());
    assert!(f.app.start_at("bricks.void").is_err());
    assert_eq!(f.app.route, Route::Catalog);
    Ok(())
}

/// <summary>直向航班清單的排序和翻頁也要反映到桌面表格。兩種排版沿用同一條查詢。</summary>
#[test]
fn flight_reflow_keeps_query_and_page() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    f.viewport = vec2(390., 844.);
    f.app.start_at("flights")?;
    f.frame(vec![]);
    f.click_label("票價")?;
    assert_eq!(f.app.tools.rows().first().map(|row| row.4), Some(2490));
    f.click_label("下一頁")?;
    assert_eq!(f.app.tools.table.pagination().page_index, 1);
    f.viewport = vec2(1180., 860.);
    f.app.start_at("flights")?;
    f.frame(vec![]);
    f.frame(vec![]);
    assert_eq!(f.app.tools.table.pagination().page_index, 1);
    assert_eq!(f.app.tools.rows().first().map(|row| row.4), Some(2490));
    f.click_label("上一頁")?;
    assert_eq!(f.app.tools.table.pagination().page_index, 0);
    Ok(())
}

/// <summary>工作台切換實際頁面後仍在同一組頁籤，連按方向鍵不會掉到新掛載的輸入框。</summary>
#[test]
fn template_keyboard_after_route_change() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    f.app.start_at("board")?;
    f.viewport = vec2(390., 844.);
    f.click_label("行程編排")?;
    f.press(Key::ArrowRight);
    assert_eq!(f.app.example, 1);
    f.focus_is("空間預約");
    f.press(Key::ArrowDown);
    assert_eq!(f.app.example, 4);
    f.focus_is("卡片材質");
    Ok(())
}

/// <summary>短窗初始狀態應顯示完整命令列，方向鍵仍能抵達原本在下方的命令，背景開關不能收到遮罩上的點擊。</summary>
#[test]
fn short_commands_keep_whole_rows_and_block_background() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    f.viewport = vec2(600., 420.);
    f.scale = 1.;
    f.frame(vec![]);
    f.chord(Key::K, Modifiers::COMMAND);
    for _ in 0..4 {
        f.frame(vec![]);
    }
    assert!(f.app.modal == Some(Panel::Commands));
    let mut visible = 0;
    for entry in f.frame(vec![]).shapes {
        if let egui::Shape::Text(text) = &entry.shape
            && nav::COMMANDS
                .iter()
                .any(|(label, _)| *label == text.galley.text())
            && (100.0..280.).contains(&entry.clip_rect.height())
        {
            let rect = text.galley.rect.translate(text.pos.to_vec2());
            if entry.clip_rect.intersects(rect) {
                assert!(
                    entry.clip_rect.expand(1.).contains_rect(rect),
                    "{}",
                    text.galley.text()
                );
                visible += 1;
            }
        }
    }
    assert_eq!(visible, 5);
    for _ in 0..5 {
        f.press(Key::ArrowDown);
    }
    f.press(Key::Tab);
    f.focus_is(nav::COMMANDS[5].0);
    f.press(Key::Escape);
    f.click_label("行程摘要")?;
    assert!(f.app.modal == Some(Panel::Summary));
    let prior = f.app.motion;
    f.click(49., 193.);
    assert_eq!(f.app.motion, prior);
    assert!(f.app.modal.is_none());
    f.click(49., 193.);
    assert_ne!(f.app.motion, prior);
    Ok(())
}

/// <summary>紀錄工具列重排後，寬窗首屏要包含六筆明細與匯出。窄窗切回時保留卡片檢視。</summary>
#[test]
fn records_first_screen_and_resize() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    f.app.start_at("records")?;
    f.viewport = vec2(1180., 860.);
    for _ in 0..3 {
        f.frame(vec![]);
    }
    let tree = f
        .frame(vec![])
        .platform_output
        .accesskit_update
        .ok_or("缺少節點")?;
    let mut visible = 0;
    for (_, node) in tree.nodes {
        if let Some(label) = node.label()
            && (label.starts_with("查閱 PK-") || label == "匯出 CSV")
        {
            let rect = node.bounds().ok_or("缺少位置")?;
            assert!(rect.y0 >= 58. && rect.y1 <= 860., "{label}");
            visible += 1;
        }
    }
    assert_eq!(visible, 7);
    f.click_label("卡片")?;
    for width in [390., 1180.] {
        f.viewport = vec2(width, 860.);
        f.frame(vec![]);
        let tree = f
            .frame(vec![])
            .platform_output
            .accesskit_update
            .ok_or("缺少節點")?;
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("卡片")
                    && node.toggled() == Some(egui::accesskit::Toggled::True))
        );
    }
    Ok(())
}

/// <summary>輔助樹仍提供捲出清單的項目。點同座標的搜尋欄及導覽列時，實際命中必須受清單裁切限制。</summary>
#[test]
fn clipped_catalog_buttons_do_not_cover_search_or_navigation() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    f.viewport = vec2(390., 844.);
    f.scale = 1.;
    f.app.start_at("vector")?;
    for _ in 0..6 {
        f.frame(vec![]);
    }
    f.click_label("搜尋元件")?;
    f.focus_is("搜尋元件");
    f.click_label("導覽選單，元件圖鑑")?;
    assert_eq!(
        f.app.catalog.as_ref().and_then(|c| c.current()),
        Some("bricks.vector_preview")
    );
    f.click_label("範例工作台")?;
    assert_eq!(f.app.route, Route::Board);
    Ok(())
}

/// <summary>內嵌預約與外層工作台各自處理一次方向鍵，換窗後的焦點和內容仍屬於同一個預約流程。</summary>
#[test]
fn booking_nested_keyboard_after_reflow() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    f.viewport = vec2(390., 844.);
    f.app.start_at("dashboard")?;
    f.click_label("預約表單")?;
    f.press(Key::ArrowRight);
    f.focus_is("會議準備");
    f.viewport = vec2(1180., 860.);
    f.frame(vec![]);
    f.press(Key::ArrowRight);
    f.focus_is("預約紀錄");
    assert_eq!(f.app.example, 1);
    f.press(Key::ArrowLeft);
    f.focus_is("會議準備");
    Ok(())
}
