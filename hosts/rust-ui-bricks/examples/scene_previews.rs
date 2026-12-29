//! 在隔離工作區重播原生輸入。預覽與互動測試使用相同按鈕、字型、排版和資料服務。
#[path = "review/geometry.rs"]
mod geometry;
use rust_ui_bricks::{
    Canvas, RecordBrowser, SettingsCenter, Theme,
    desktop::PreviewDirectory,
    egui::{self, Context, Event, FullOutput, Modifiers, PointerButton, Pos2, Rect, pos2, vec2},
    remote::RemoteBooking,
    show, skin, write_png,
};
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Session<F> {
    draw: F,
    ctx: Context,
    canvas: Canvas,
    size: [usize; 2],
    clock: f64,
}

impl<F: FnMut(&Context)> Session<F> {
    /// <summary>一個場景使用一個獨立視窗，保留每輪真實的焦點與紋理增量。</summary>
    fn new(size: [usize; 2], draw: F) -> Self {
        let ctx = Context::default();
        skin::fonts(&ctx);
        ctx.enable_accesskit();
        Self {
            draw,
            ctx,
            size,
            canvas: Canvas::default(),
            clock: 0.,
        }
    }
    /// <summary>時鐘跟隨回合推進，無需計時器或背景工作。</summary>
    fn frame(&mut self, events: Vec<Event>) -> FullOutput {
        self.clock += 1. / 60.;
        let [w, h] = self.size;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32))),
            events,
            time: Some(self.clock),
            ..Default::default()
        };
        let frame = self.ctx.run(input, &mut self.draw);
        self.canvas.update(&frame.textures_delta);
        frame
    }
    /// <summary>優先依輔助名稱定位。紀錄頁首欄採標題關聯，因此用第一個文字欄位定位。</summary>
    fn click(&mut self, label: &str) -> Result<()> {
        self.frame(vec![]);
        let frame = self.frame(vec![]);
        let tree = frame
            .platform_output
            .accesskit_update
            .ok_or("缺少輔助節點")?;
        let bounds = tree
            .nodes
            .iter()
            .find_map(|(_, n)| {
                let hit = if label.is_empty() {
                    n.role() == egui::accesskit::Role::TextInput
                } else {
                    n.label() == Some(label)
                };
                if hit && !n.is_disabled() {
                    n.bounds()
                } else {
                    None
                }
            })
            .ok_or_else(|| {
                format!(
                    "無法點擊「{label}」 現有控制項 {:?}",
                    tree.nodes
                        .iter()
                        .filter_map(|(_, n)| n.label())
                        .take(48)
                        .collect::<Vec<_>>()
                )
            })?;
        let pos = pos2(
            (bounds.x0 + bounds.x1) as f32 * 0.5,
            (bounds.y0 + bounds.y1) as f32 * 0.5,
        );
        if pos.y > self.size[1] as f32 {
            return Err(format!("「{label}」在視窗外 {pos:?}").into());
        }
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                pressed,
                modifiers: Modifiers::NONE,
                button: PointerButton::Primary,
            }]);
        }
        Ok(())
    }
    /// <summary>檢查真正交付繪製的文字，避免把錯誤頁或時序尚未穩定的頁面當成完成。</summary>
    fn capture(
        &mut self,
        dir: Option<&Path>,
        name: &str,
        height: usize,
        expected: &[&str],
    ) -> Result<()> {
        let old = self.size[1];
        self.size[1] = height;
        self.frame(vec![Event::PointerGone]);
        self.clock += 0.18;
        self.frame(vec![]);
        let output = self.frame(vec![]);
        if matches!(name, "remote-wait" | "remote-retry" | "remote-receipt") {
            let tree = output
                .platform_output
                .accesskit_update
                .as_ref()
                .ok_or("沒有預約輔助節點")?;
            if !tree.nodes.iter().any(|(_, n)| {
                n.role() == egui::accesskit::Role::Status
                    && n.label()
                        .is_some_and(|text| expected.iter().any(|part| text.contains(part)))
            }) {
                return Err(format!("{name} 缺少狀態通知").into());
            }
            if tree.nodes.iter().any(|(_, n)| {
                n.label()
                    .is_some_and(|s| s.starts_with("選擇") && s.ends_with("廳"))
                    && !n.is_disabled()
            }) {
                return Err(format!("{name} 仍可預約舊時段").into());
            }
        }
        let mut lines = Vec::new();
        for entry in &output.shapes {
            if let egui::Shape::Text(t) = &entry.shape {
                let r = t.galley.rect.translate(t.pos.to_vec2());
                if r.right() > self.size[0] as f32 + 1. || r.left() < -1. {
                    return Err(format!("{name} 文字越界 {:?} {r:?}", t.galley.text()).into());
                }
                lines.push(t.galley.text());
            }
        }
        for text in expected {
            if !lines.iter().any(|s| s.contains(text)) {
                return Err(format!("{name} 缺少「{text}」 {lines:?}").into());
            }
        }
        if let Some(dir) = dir {
            geometry::trace(dir, name, self.size, &output)?;
            let pixels = self.canvas.paint(&self.ctx, output, self.size)?;
            write_png(
                dir.join(format!("{name}.png")),
                self.size[0],
                height,
                &pixels,
            )?;
        }
        self.size[1] = old;
        Ok(())
    }
}

/// <summary>每個預覽由操作抵達。檢查放寬後仍持有原查詢、草稿和選取，獨立服務會回傳收據。</summary>
fn render(dir: Option<&Path>) -> Result<()> {
    let temp = PreviewDirectory::new()?;
    let mut center = SettingsCenter::at(temp.path())?;
    {
        let mut settings = Session::new([990, 1040], |ctx| {
            center.show(ctx);
        });
        settings.click("外觀與品牌 · 紫韻")?;
        settings.click("工作區")?;
        settings.click("搜尋設定")?;
        settings.frame(vec![Event::Text("玻璃".into())]);
        settings.capture(
            dir,
            "settings-scope",
            482,
            &["沒有相符設定", "搜尋全部設定", "尚未儲存"],
        )?;
        settings.click("搜尋全部設定")?;
        settings.capture(
            dir,
            "settings-result",
            464,
            &["表面材質", "玻璃", "尚未儲存"],
        )?;
    }
    if center.draft().brand == center.saved().brand || temp.path().join("settings.json").exists() {
        return Err("搜尋變更了正式設定或捨棄草稿".into());
    }
    let mut browser = RecordBrowser::from_settings(&center)?;
    {
        let mut records = Session::new([1100, 1400], |ctx| {
            browser.show(ctx);
        });
        records.click("全選本頁")?;
        records.click("展開篩選")?;
        records.click("12/20")?;
        records.click("")?;
        records.frame(vec![Event::Text("PK-2418".into())]);
        records.capture(
            dir,
            "records-scope",
            901,
            &["沒有相符紀錄", "移除「取件日期」", "仍會包含在匯出中"],
        )?;
        records.click("移除「取件日期」")?;
        records.click("待取件")?;
        records.click("收合篩選")?;
        records.capture(dir, "records-result", 825, &["2418", "待取件", "共 1 筆"])?;
    }
    let counts = browser.model().scope_counts();
    if browser.query() != "PK-2418"
        || counts.matched != 1
        || counts.hidden == 0
        || browser.model().filters().pickup.is_none()
    {
        return Err(format!("紀錄查詢或選取遺失 {counts:?}").into());
    }
    let mut remote = RemoteBooking::default();
    let mut theme = Theme::Frost;
    let mut room = Session::new([1090, 1070], |ctx| {
        show(ctx, &mut theme, |ui| remote.show(ui));
    });
    room.click("套用條件")?;
    room.clock += 1.;
    room.capture(dir, "remote-available", 589, &["可預約時段", "選擇海岸廳"])?;
    room.click("選擇雪山廳")?;
    room.capture(dir, "remote-confirm", 591, &["確認預約", "13:00 – 14:00"])?;
    room.click("下午")?;
    room.click("套用條件")?;
    room.capture(dir, "remote-wait", 587, &["正在查詢", "上次查詢結果"])?;
    room.clock += 1.;
    room.click("模擬離線")?;
    room.click("上午")?;
    room.click("套用條件")?;
    room.capture(
        dir,
        "remote-retry",
        590,
        &["查詢未完成", "重試原請求", "上次查詢結果"],
    )?;
    room.click("模擬離線")?;
    room.click("重試原請求")?;
    room.clock += 1.;
    room.click("選擇海岸廳")?;
    room.click("確認預約")?;
    room.clock += 1.;
    room.capture(
        dir,
        "remote-receipt",
        612,
        &["已確認的預約", "RB-0004", "沒有可預約的時段"],
    )?;
    room.click("全天")?;
    room.click("套用條件")?;
    room.clock += 1.;
    room.capture(
        dir,
        "remote-booked",
        652,
        &["已確認的預約", "選擇雪山廳", "選擇極光廳"],
    )?;
    let mut dark = Theme::Midnight;
    let mut compact = Session::new([390, 1250], |ctx| {
        show(ctx, &mut dark, |ui| remote.show(ui));
    });
    compact.capture(dir, "remote-compact", 1157, &["已確認的預約", "選擇極光廳"])?;
    Ok(())
}

/// <summary>只寫入新的輸出資料夾，已有預覽不會被覆蓋。</summary>
fn main() -> Result<()> {
    let folder = std::env::args_os().nth(1).ok_or("請指定新的預覽目錄")?;
    let dir = Path::new(&folder);
    std::fs::create_dir(dir)?;
    render(Some(dir))
}

#[test]
/// <summary>測試重播相同操作但不匯出圖檔。</summary>
fn scenes_are_reachable() -> Result<()> {
    render(None)
}
