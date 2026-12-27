//! 公開表單元件的原生事件回放，不使用真實密碼、系統剪貼簿或網路。
use rust_ui_bricks::{
    egui::{self, Event, ImeEvent, Key, Modifiers, Pos2, Rect, pos2, vec2},
    prelude::*,
    skin,
};
use std::error::Error;
type Result<T> = std::result::Result<T, Box<dyn Error>>;
struct Demo {
    ctx: egui::Context,
    picker: Picker,
    choices: Vec<ComboboxOption<'static>>,
    accepted: Vec<u64>,
    fixed: Picker,
    tags: TagEditor<2>,
    selected: usize,
    mixed: Checked,
    password: String,
    show_password: bool,
    note: String,
    rating: RateEngine,
    range: RangeSliderEngine,
    time: TimePickerEngine,
    filter: bool,
    files: Documents<1>,
    attach: Option<std::path::PathBuf>,
    requests: usize,
    rejected: usize,
    width: f32,
}
impl Demo {
    /// <summary>建立有重名與停用項目的表單，三種選取模式各自持有狀態。</summary>
    fn new() -> Result<Self> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        skin::fonts(&ctx);
        let mut time = TimePickerEngine::new(23, 55, 58, false).map_err(|e| e.code)?;
        time.show_seconds = true;
        time.minute_step = 5;
        let mut s = Self {
            ctx,
            picker: Picker::new(1),
            fixed: Picker::new(1),
            choices: vec![
                ComboboxOption {
                    id: 1,
                    label: "南站",
                    secondary: "市中心",
                    enabled: true,
                },
                ComboboxOption {
                    id: 2,
                    label: "北站",
                    secondary: "河東",
                    enabled: true,
                },
                ComboboxOption {
                    id: 3,
                    label: "北站",
                    secondary: "山城",
                    enabled: false,
                },
                ComboboxOption {
                    id: 4,
                    label: "北站",
                    secondary: "港區",
                    enabled: true,
                },
            ],
            accepted: Vec::new(),
            tags: TagEditor::default(),
            selected: 0,
            mixed: Checked::Mixed,
            password: String::new(),
            show_password: false,
            note: String::new(),
            rating: RateEngine::new(5, true, true).map_err(|e| e.code)?,
            range: RangeSliderEngine::new(0, 100, 5, 15, 20, 80).map_err(|e| e.code)?,
            time,
            filter: false,
            files: Documents::default(),
            attach: None,
            requests: 0,
            rejected: 0,
            width: 420.,
        };
        s.frame(vec![]);
        s.frame(vec![]);
        Ok(s)
    }
    /// <summary>使用與開發包相同的顯示入口，完整走過組字、命中判定、主題與排版。</summary>
    fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        self.ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.width, 1800.))),
                events,
                ..Default::default()
            },
            |ctx| {
                show(ctx, &mut Theme::Frost, |ui| {
                    if let Some(value) =
                        ui.combobox("station", "取件站", &mut self.picker, &self.choices)
                    {
                        self.accepted.push(value);
                    }
                    ui.select("fixed", "目的地", &mut self.fixed, &self.choices);
                    ui.tag_input("tag", "偏好", &mut self.tags);
                    let items = ["靠窗", "停用", "走道"].map(|s| {
                        OptionTile::new(s, s, ["靠窗", "停用", "走道"][self.selected] == s)
                            .disabled(s == "停用")
                    });
                    if let Some(i) = ui.radio_group("seat", "選座", &items) {
                        self.selected = i;
                    }
                    ui.checkbox("選取全組", &mut self.mixed);
                    ui.filter_chip("直飛", &mut self.filter);
                    ui.password(
                        "code",
                        "通行碼",
                        &mut self.password,
                        &mut self.show_password,
                    );
                    ui.textarea("notes", "備註", &mut self.note, 3, 6);
                    ui.rate("rate", "評價", &mut self.rating);
                    ui.range_slider("range", "票價", &mut self.range);
                    ui.time_picker("time", &mut self.time);
                    let e = ui.upload("新增文件", &mut self.files, || {
                        self.requests += 1;
                        self.attach.take()
                    });
                    self.rejected += e.rejected;
                });
            },
        )
    }
    /// <summary>每次操作前重新從輔助節點找出位置，避免動態換行使舊的座標失效。</summary>
    fn rect(&mut self, name: &str) -> Result<Rect> {
        self.frame(vec![]);
        let f = self.frame(vec![]);
        let tree = f.platform_output.accesskit_update.ok_or("缺少節點")?;
        let b = tree
            .nodes
            .iter()
            .find_map(|(_, n)| {
                if n.label() == Some(name) {
                    n.bounds()
                } else {
                    None
                }
            })
            .ok_or_else(|| format!("找不到 {name}"))?;
        Ok(Rect::from_min_max(
            pos2(b.x0 as f32, b.y0 as f32),
            pos2(b.x1 as f32, b.y1 as f32),
        ))
    }
    /// <summary>完整按下、移動與放開。</summary>
    fn drag(&mut self, start: Pos2, end: Pos2) {
        let event = |pos, pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(start)]);
        self.frame(vec![event(start, true)]);
        self.frame(vec![Event::PointerMoved(end)]);
        self.frame(vec![event(end, false)]);
        self.frame(vec![]);
    }
    /// <summary>點選已排版的控制項中央。</summary>
    fn click(&mut self, label: &str) -> Result<()> {
        let pos = self.rect(label)?.center();
        self.drag(pos, pos);
        Ok(())
    }
    /// <summary>產生單次鍵盤事件以支援與組字合併重播。</summary>
    fn key(key: Key, pressed: bool) -> Event {
        Event::Key {
            key,
            pressed,
            physical_key: None,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }
    /// <summary>按下放開分成不同繪製回合。</summary>
    fn press(&mut self, key: Key) {
        self.frame(vec![Self::key(key, true)]);
        self.frame(vec![Self::key(key, false)]);
    }
}
/// <summary>依次查詢同名資料、跳過停用項及還原。組字確認鍵不會同時提交選項。</summary>
#[test]
fn composition_and_confirm() -> Result<()> {
    let mut s = Demo::new()?;
    s.click("取件站")?;
    assert!(s.picker.is_open());
    s.frame(vec![
        Event::Ime(ImeEvent::Enabled),
        Event::Ime(ImeEvent::Preedit("bei".into())),
    ]);
    assert_eq!(s.picker.query(), "");
    assert!(!s.picker.can_submit(&s.choices));
    s.frame(vec![
        Event::Ime(ImeEvent::Commit("北站".into())),
        Demo::key(Key::Enter, true),
    ]);
    s.frame(vec![Demo::key(Key::Enter, false)]);
    assert_eq!(s.picker.query(), "北站");
    assert!(s.accepted.is_empty());
    s.press(Key::ArrowDown);
    s.press(Key::ArrowDown);
    s.press(Key::Enter);
    assert_eq!(s.accepted, [4]);
    assert!(s.picker.can_submit(&s.choices));
    s.frame(vec![Event::Text("找不到".into())]);
    s.press(Key::Enter);
    assert_eq!(s.accepted, [4]);
    assert!(!s.picker.can_submit(&s.choices));
    s.press(Key::Escape);
    assert_eq!(s.picker.query(), "");
    assert_eq!(s.picker.confirmed(), 4);
    Ok(())
}
/// <summary>候選重排後不能以舊索引確認。失焦保留草稿，清單停用及資料消失不得送出。</summary>
#[test]
fn stale_candidates_and_click() -> Result<()> {
    let mut s = Demo::new()?;
    s.click("取件站")?;
    s.frame(vec![Event::Text("北".into())]);
    s.press(Key::ArrowDown);
    s.choices.swap(1, 3);
    s.press(Key::Enter);
    assert!(s.accepted.is_empty());
    s.click("北站 · 山城")?;
    assert!(s.accepted.is_empty());
    s.click("北站 · 河東")?;
    assert_eq!(s.accepted, [2]);
    s.click("取件站")?;
    s.frame(vec![Event::Text("河".into())]);
    s.click("備註")?;
    assert!(!s.picker.is_open());
    assert!(!s.picker.can_submit(&s.choices));
    s.picker.restore();
    assert!(s.picker.can_submit(&s.choices));
    s.choices[1].id = 3;
    assert!(!s.picker.can_submit(&s.choices));
    s.choices[1].id = 4;
    s.choices[3].enabled = false;
    assert!(!s.picker.can_submit(&s.choices));
    s.choices[3].id = 8;
    assert!(!s.picker.can_submit(&s.choices));
    Ok(())
}
/// <summary>固定與可搜尋選單皆必須在首次上移後立即顯示末端候選，並可直接點選。</summary>
#[test]
fn long_picker_reveals_clickable_row() -> Result<()> {
    for label in ["取件站", "目的地"] {
        let mut s = Demo::new()?;
        s.width = 320.;
        s.choices.extend((5..=256).map(|id| ComboboxOption {
            id,
            label: if id == 255 { "西站" } else { "中轉站" },
            secondary: "長途客運轉乘區",
            enabled: id != 256,
        }));
        s.click(label)?;
        s.press(Key::ArrowUp);
        let anchor = s.rect(label)?;
        let row = s.rect("西站 · 長途客運轉乘區")?;
        assert!(
            row.top() >= anchor.bottom() && row.bottom() <= anchor.bottom() + 228.,
            "{label} {anchor:?} {row:?}"
        );
        s.drag(row.center(), row.center());
        if label == "取件站" {
            assert_eq!(s.accepted, [255]);
        } else {
            assert_eq!(s.fixed.confirmed(), 255);
        }
    }
    Ok(())
}
/// <summary>固定清單保留穩定鍵，選擇停用項無效。單選群組指標和鍵盤結果一致。</summary>
#[test]
fn choices_and_keyboard() -> Result<()> {
    let mut s = Demo::new()?;
    s.click("目的地")?;
    assert!(s.fixed.is_open());
    s.click("北站 · 港區")?;
    assert_eq!(s.fixed.confirmed(), 4);
    s.press(Key::ArrowDown);
    s.press(Key::Enter);
    assert_eq!(s.fixed.confirmed(), 1);
    s.click("選座 · 停用")?;
    assert_eq!(s.selected, 0);
    s.click("選座 · 靠窗")?;
    s.press(Key::ArrowRight);
    assert_eq!(s.selected, 2);
    s.click("選取全組")?;
    assert_eq!(s.mixed, Checked::On);
    s.click("選取全組")?;
    assert_eq!(s.mixed, Checked::Off);
    s.click("直飛")?;
    assert!(s.filter);
    Ok(())
}
/// <summary>驗證標籤去重和容量。輸入有文字時，退格只編輯草稿。</summary>
#[test]
fn tag_commit_and_remove() -> Result<()> {
    let mut s = Demo::new()?;
    s.click("偏好")?;
    s.frame(vec![Event::Text("  VIP  ".into())]);
    s.press(Key::Enter);
    s.frame(vec![
        Event::Ime(ImeEvent::Enabled),
        Event::Ime(ImeEvent::Commit("窗".into())),
        Demo::key(Key::Enter, true),
    ]);
    s.frame(vec![Demo::key(Key::Enter, false)]);
    assert_eq!(s.tags.values(), ["VIP"]);
    s.click("加入標籤")?;
    assert_eq!(s.tags.values(), ["VIP", "窗"]);
    assert!(s.tags.add("第三項").is_err());
    s.frame(vec![Event::Text("字".into())]);
    s.press(Key::Backspace);
    assert_eq!(s.tags.values().len(), 2);
    s.press(Key::Backspace);
    assert_eq!(s.tags.values(), ["VIP"]);
    assert!(s.tags.add("vip").is_err());
    s.click("移除 VIP")?;
    assert!(s.tags.values().is_empty());
    Ok(())
}
/// <summary>隱藏時不可在繪製原文中出現密碼。多行長度依字元計算。</summary>
#[test]
fn password_and_multiline() -> Result<()> {
    let mut s = Demo::new()?;
    s.click("通行碼")?;
    s.frame(vec![Event::Text("local-demo".into())]);
    let rendered = |s: &mut Demo| {
        s.frame(vec![]).shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(t) if t.galley.text().contains("local-demo")))
    };
    assert_eq!(s.password, "local-demo");
    assert!(!rendered(&mut s));
    s.click("顯示密碼")?;
    assert!(rendered(&mut s));
    s.click("隱藏密碼")?;
    assert!(!rendered(&mut s));
    s.click("顯示密碼")?;
    let blurred = s.frame(vec![
        Event::WindowFocused(false),
        Event::WindowFocused(true),
    ]);
    assert!(!s.show_password && !rendered(&mut s));
    let tree = blurred.platform_output.accesskit_update.ok_or("缺少節點")?;
    assert!(!format!("{tree:?}").contains("local-demo"));
    assert_eq!(s.password, "local-demo");
    s.click("備註")?;
    s.frame(vec![Event::Paste("晴天\n散步計畫".into())]);
    assert_eq!(s.note, "晴天\n散步計");
    Ok(())
}
/// <summary>點擊半星清除、唯讀守門、雙端拖曳不交錯及時間步距循環。</summary>
#[test]
fn numeric_controls() -> Result<()> {
    let mut s = Demo::new()?;
    let r = s.rect("評價")?;
    let at = r.left_center() + vec2(r.width() * 0.46, 0.);
    s.drag(at, at);
    assert_eq!(s.rating.value_tenths(), 25);
    s.drag(at, at);
    assert_eq!(s.rating.value_tenths(), 0);
    s.rating.readonly = true;
    s.drag(at, at);
    assert_eq!(s.rating.value_tenths(), 0);
    let lo = s.rect("票價 · 下限")?;
    let hi = s.rect("票價 · 上限")?;
    s.drag(lo.center(), hi.right_center() - vec2(3., 0.));
    assert_eq!(s.range.range(), (65, 80));
    s.press(Key::ArrowLeft);
    assert_eq!(s.range.range(), (60, 80));
    s.press(Key::PageDown);
    assert_eq!(s.range.range(), (40, 80));
    s.press(Key::PageUp);
    assert_eq!(s.range.range(), (60, 80));
    s.click("增加分鐘")?;
    assert_eq!(s.time.minute(), 0);
    s.click("增加小時")?;
    assert_eq!(s.time.hour(), 0);
    s.click("改為下午")?;
    assert_eq!(s.time.hour(), 12);
    Ok(())
}

/// <summary>新舊選檔入口共用格式、容量與移除規則。取消後不應自動再次要求選檔。</summary>
#[test]
fn upload_local_only() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("boarding.pdf");
    let mut s = Demo::new()?;
    assert_eq!(s.requests, 0);
    s.click("新增文件")?;
    assert_eq!(s.requests, 1);
    assert_eq!(s.rejected, 0);
    std::fs::write(&path, b"invalid!")?;
    s.attach = Some(path.clone());
    s.click("新增文件")?;
    assert!(s.files.is_empty());
    assert_eq!(s.rejected, 1);
    std::fs::write(&path, b"%PDF-1.7")?;
    s.attach = Some(path);
    s.click("新增文件")?;
    assert_eq!(s.files.len(), 1);
    s.click("新增文件")?;
    assert_eq!(s.requests, 3);
    s.click("移除 boarding.pdf")?;
    assert!(s.files.is_empty());
    assert_eq!(s.rejected, 1);
    Ok(())
}

/// <summary>重複按鍵只能調整目前把手，閱讀方向改變時數值順序仍然不變。</summary>
#[test]
fn mirrored_controls() -> Result<()> {
    let mut s = Demo::new()?;
    s.rating.rtl = true;
    s.range.rtl = true;
    let r = s.rect("評價")?;
    let at = r.right_center() - vec2(4., 0.);
    s.drag(at, at);
    assert_eq!(s.rating.value_tenths(), 5);
    for _ in 0..3 {
        s.press(Key::ArrowLeft);
    }
    assert_eq!(s.rating.value_tenths(), 20);
    s.press(Key::ArrowDown);
    assert_eq!(s.rating.value_tenths(), 15);
    let lo = s.rect("票價 · 下限")?;
    let hi = s.rect("票價 · 上限")?;
    assert!(lo.left() >= hi.right() - 0.1);
    let a = lo.right_center() - vec2(2., 0.);
    s.drag(a, a);
    for _ in 0..4 {
        s.press(Key::ArrowLeft);
    }
    assert_eq!(s.range.range(), (20, 80));
    s.range.step_active(i32::MIN);
    assert_eq!(s.range.range(), (65, 80));
    Ok(())
}

/// <summary>鍵盤選擇、標籤、完整時間與雙端滑桿同時出現在窄窗，控制項不可掉到右界外。</summary>
#[test]
fn narrow_form() -> Result<()> {
    let mut s = Demo::new()?;
    s.width = 320.;
    s.tags.add("散步與美術館").map_err(|e| e.code)?;
    s.tags.add("晴天").map_err(|e| e.code)?;
    s.click("取件站")?;
    for label in [
        "北站 · 山城",
        "減少小時",
        "增加分鐘",
        "增加秒鐘",
        "選座 · 走道",
        "移除 晴天",
        "票價 · 上限",
    ] {
        let r = s.rect(label)?;
        assert!(r.left() >= 0. && r.right() <= s.width, "{label} {r:?}");
    }
    s.press(Key::Escape);
    assert!(!s.picker.is_open());
    s.click("增加秒鐘")?;
    assert_eq!(s.time.second(), 59);
    Ok(())
}

#[path = "../examples/preferences.rs"]
mod preferences;

/// <summary>直接載入範本。先確認偏好，再切換至單欄和深色，檢查已確認資料與各欄位邊界。</summary>
#[test]
fn template_survives_reflow() -> Result<()> {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    skin::fonts(&ctx);
    let mut draw = preferences::preferences()?;
    let mut frame = |width, events, mut theme| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 2400.))),
                events,
                ..Default::default()
            },
            |ctx| {
                show(ctx, &mut theme, &mut draw);
            },
        )
    };
    frame(1120., vec![], Theme::Frost);
    let out = frame(1120., vec![], Theme::Frost);
    let tree = out.platform_output.accesskit_update.ok_or("無輔助節點")?;
    let button = tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("確認偏好"))
        .and_then(|(_, n)| n.bounds())
        .ok_or("無確認按鈕")?;
    let point = pos2(
        (button.x0 + button.x1) as f32 * 0.5,
        (button.y0 + button.y1) as f32 * 0.5,
    );
    frame(1120., vec![Event::PointerMoved(point)], Theme::Frost);
    for pressed in [true, false] {
        frame(
            1120.,
            vec![Event::PointerButton {
                pos: point,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
            Theme::Frost,
        );
    }
    for w in [1120., 720., 360., 320.] {
        frame(w, vec![], Theme::Midnight);
        let f = frame(w, vec![], Theme::Midnight);
        assert!(f.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.text().contains("南區 → 港區")&&t.galley.text().contains("09:30")&&t.galley.text().contains("山景、近車站"))),"未保留摘要 {w}");
        let tree = f.platform_output.accesskit_update.ok_or("缺少節點")?;
        for (_, n) in tree.nodes {
            if n.label().is_some()
                && let Some(b) = n.bounds()
            {
                assert!(
                    b.x0 >= -0.5 && b.x1 <= f64::from(w) + 0.5,
                    "{w} {:?} {b:?}",
                    n.label()
                );
            }
        }
    }
    Ok(())
}

/// <summary>跨越上限後取消，放開不能補送變更；焦點仍在下限且下一次方向鍵可用。</summary>
#[test]
fn cancel_range_drag() -> Result<()> {
    let mut s = Demo::new()?;
    let start = s.rect("票價 · 下限")?.center();
    let end = s.rect("票價 · 上限")?.right_center() - vec2(3., 0.);
    let press = |pos, pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    s.frame(vec![Event::PointerMoved(start)]);
    s.frame(vec![press(start, true)]);
    s.frame(vec![Event::PointerMoved(end)]);
    assert_eq!(s.range.range(), (20, 80));
    s.press(Key::Escape);
    s.frame(vec![press(end, false)]);
    assert_eq!(s.range.range(), (20, 80));
    s.press(Key::ArrowRight);
    assert_eq!(s.range.range(), (25, 80));
    Ok(())
}

/// <summary>FORM-18。由公開套件傳入多國文字、說明、警告與錯誤，再從同一編輯器移除，逐個核對實際節點。</summary>
#[test]
fn related_messages_only_point_to_current_nodes() -> Result<()> {
    use egui::accesskit::{Live, Role};
    use rust_ui_bricks::FieldFeedback;
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut text = "0".to_owned();
    for show_messages in [true, false, true, false] {
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(360., 780.))),
                ..Default::default()
            },
            |ctx| {
                show(ctx, &mut Theme::Frost, |ui| {
                    let feedback = if show_messages {
                        FieldFeedback {
                            required: true,
                            help: "説明 · مساعدة",
                            warning: "請核對單位",
                            error: "請填入正整數",
                            announce: true,
                        }
                    } else {
                        FieldFeedback::default()
                    };
                    ui.validated_input(
                        egui::Id::new("amount"),
                        "數量",
                        "件數",
                        &mut text,
                        feedback,
                    );
                });
            },
        );
        let tree = out.platform_output.accesskit_update.ok_or("沒有輔助節點")?;
        let n = &tree
            .nodes
            .iter()
            .find(|(_, n)| n.role() == Role::TextInput && n.label() == Some("數量"))
            .ok_or("沒有數量")?
            .1;
        assert_eq!(n.described_by().len(), if show_messages { 3 } else { 0 });
        assert_eq!(n.is_required(), show_messages);
        assert_eq!(n.invalid().is_some(), show_messages);
        for (i, k) in n.described_by().iter().enumerate() {
            let msg = &tree
                .nodes
                .iter()
                .find(|(id, _)| id == k)
                .ok_or("懸空節點")?
                .1;
            match i {
                0 => assert_eq!(msg.value().or(msg.label()), Some("説明 · مساعدة")),
                1 => {
                    assert_eq!((msg.role(), msg.live()), (Role::Status, Some(Live::Polite)));
                    assert_eq!(msg.label(), Some("數量 · 警告 · 請核對單位"));
                }
                _ => {
                    assert_eq!(
                        (msg.role(), msg.live()),
                        (Role::Alert, Some(Live::Assertive))
                    );
                    assert_eq!(msg.label(), Some("數量 · 錯誤 · 請填入正整數"));
                }
            }
        }
    }
    Ok(())
}
