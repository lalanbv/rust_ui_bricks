//! 使用公開圖鑑的真實輸入和繪製回合，不建立本機檔案或修改系統剪貼簿。
use crate::catalog_ui::*;
use egui::{Context, Event, FullOutput, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Session {
    ctx: Context,
    catalog: Catalog,
    theme: Theme,
    width: f32,
}
impl Session {
    /// <summary>安裝與獨立圖鑑相同的字型，並以原生輔助節點定位控制項。</summary>
    fn new() -> Self {
        let ctx = Context::default();
        rust_ui_bricks::skin::fonts(&ctx);
        ctx.enable_accesskit();
        Self {
            ctx,
            catalog: Catalog::new(false),
            theme: Theme::Frost,
            width: 1120.,
        }
    }
    /// <summary>檢查可操作按鈕的位置，允許程式碼在自身的雙向捲動區內超出可見範圍。</summary>
    fn frame(&mut self, events: Vec<Event>) -> FullOutput {
        self.ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.width, 2100.))),
                events,
                ..Default::default()
            },
            |ctx| {
                show(ctx, &mut self.theme, |page| {
                    self.catalog.draw(page);
                });
            },
        )
    }
    /// <summary>按顯示全名尋找單一可操作的控制項。</summary>
    fn rect(&mut self, label: &str) -> Result<Rect> {
        self.frame(vec![]);
        let frame = self.frame(vec![]);
        let tree = frame.platform_output.accesskit_update.ok_or("沒有節點")?;
        let bounds = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.label() == Some(label) && !n.is_disabled())
            .filter_map(|(_, n)| n.bounds())
            .collect::<Vec<_>>();
        if bounds.len() != 1 {
            return Err(format!("{} 個 {label} 節點", bounds.len()).into());
        }
        let b = bounds[0];
        Ok(Rect::from_min_max(
            pos2(b.x0 as f32, b.y0 as f32),
            pos2(b.x1 as f32, b.y1 as f32),
        ))
    }
    /// <summary>先指向，再分別按下、放開。回傳啟動動作的輸出。</summary>
    fn click(&mut self, label: &str) -> Result<FullOutput> {
        let pos = self.rect(label)?.center();
        self.frame(vec![Event::PointerMoved(pos)]);
        let event = |pressed| Event::PointerButton {
            pos,
            pressed,
            modifiers: Modifiers::NONE,
            button: PointerButton::Primary,
        };
        self.frame(vec![event(true)]);
        Ok(self.frame(vec![event(false)]))
    }
    /// <summary>從搜尋框選取全文，再輸入下一個識別。多個同名方法也要由完整登錄鍵定位。</summary>
    fn search(&mut self, query: &str) -> Result<()> {
        self.click("搜尋元件")?;
        let key = |pressed| Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        self.frame(vec![key(true), key(false), Event::Text(query.to_owned())]);
        if self.catalog.query != query {
            return Err(format!("查詢未更新 {} 預期 {query}", self.catalog.query).into());
        }
        Ok(())
    }
}
/// <summary>逐項核對原始碼交付、無範例狀態，以及視窗變窄後的主要操作。</summary>
pub fn verify() -> Result<()> {
    let mut s = Session::new();
    let mut verified = Vec::new();
    for d in COMPONENT_REGISTRY {
        s.search(d.id)?;
        if evidence(d.id).is_none() {
            return Err(format!("圖鑑缺少實測記錄 {}", d.id).into());
        }
        if s.catalog.selected != d.kind {
            return Err(format!("選取錯誤 {}", d.id).into());
        }
        if let Some(item) = sample(d.kind) {
            let out = s.click("複製程式碼")?;
            let text = out
                .platform_output
                .commands
                .iter()
                .filter_map(|c| {
                    if let egui::OutputCommand::CopyText(s) = c {
                        Some(s)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            if text != [&item.program()] {
                return Err(format!("複製不完整 {}", d.id).into());
            }
            verified.push(d.id);
        } else if s.catalog.preview.is_some() || s.rect("複製程式碼").is_ok() {
            return Err(format!("規格誤顯示範例 {}", d.id).into());
        }
    }
    let registered = EXAMPLES.iter().map(|s| s.kinds.len()).sum::<usize>();
    if registered != COMPONENT_REGISTRY.len() || verified.len() != registered {
        return Err("範例存在重複或未登錄的元件".into());
    }
    println!(
        "圖鑑 {} 個登錄項目，{} 項複製內容一致",
        COMPONENT_REGISTRY.len(),
        registered
    );
    for width in [360., 700., 1120.] {
        s.width = width;
        s.theme = if width == 360. {
            Theme::Midnight
        } else {
            Theme::Frost
        };
        for sample in EXAMPLES {
            let d = COMPONENT_REGISTRY
                .iter()
                .find(|d| d.kind == sample.kinds[0])
                .ok_or("無元件")?;
            s.search(d.id)?;
            let frame = s.frame(vec![]);
            let tree = frame.platform_output.accesskit_update.ok_or("沒有節點")?;
            for (_, node) in &tree.nodes {
                if let Some(r) = node.bounds()
                    && matches!(
                        node.role(),
                        egui::accesskit::Role::Button
                            | egui::accesskit::Role::TextInput
                            | egui::accesskit::Role::MultilineTextInput
                            | egui::accesskit::Role::PasswordInput
                            | egui::accesskit::Role::CheckBox
                            | egui::accesskit::Role::RadioButton
                            | egui::accesskit::Role::ComboBox
                            | egui::accesskit::Role::EditableComboBox
                            | egui::accesskit::Role::Link
                            | egui::accesskit::Role::TreeItem
                            | egui::accesskit::Role::SpinButton
                            | egui::accesskit::Role::RadioGroup
                            | egui::accesskit::Role::Slider
                    )
                    && (r.x0 < -0.5 || r.x1 > f64::from(width) + 0.5)
                {
                    return Err(
                        format!("{} 寬度 {width} 溢出 {:?} {r:?}", d.id, node.label()).into(),
                    );
                }
            }
            if s.rect("複製程式碼")?.top() <= s.rect("重設範例")?.bottom() {
                return Err("程式碼與預覽重疊".into());
            }
        }
    }
    println!("圖鑑排版 {} 份原生範例，360、700、1120 點", EXAMPLES.len());
    Ok(())
}

/// <summary>透過公開操作改變範例資料，切換主題保留選項，重設只影響當前卡片。</summary>
#[cfg(test)]
pub fn interactions() -> Result<()> {
    let mut s = Session::new();
    if s.catalog.focus("bricks.missing") || !s.catalog.focus("bricks.button_group") {
        return Err("依識別定位失敗".into());
    }
    s.click("依評價")?;
    s.click("查看快捷鍵")?;
    s.rect("收起快捷鍵")?;
    s.click("重設範例")?;
    s.rect("查看快捷鍵")?;
    s.click("應用")?;
    if s.catalog.matches().len()
        != COMPONENT_REGISTRY
            .iter()
            .filter(|d| d.category != ComponentCategory::StylizedGame)
            .count()
    {
        return Err("應用清單長度異常".into());
    }
    s.search("bUtToN")?;
    s.click("按鈕")?;
    s.click("收藏雪山行程")?;
    s.click("深空冰川")?;
    if s.theme != Theme::Midnight {
        return Err("主題未切換".into());
    }
    s.rect("取消收藏")?;
    s.click("元件規格")?;
    if !s.catalog.meta {
        return Err("未展開規格".into());
    }
    s.click("重設範例")?;
    s.rect("收藏雪山行程")?;
    if s.catalog.meta || s.catalog.mode != 1 || s.catalog.query != "bUtToN" {
        return Err("重設範圍不正確".into());
    }
    s.click("遊戲")?;
    s.search("bricks.minimap_radar")?;
    if s.catalog.selected != ComponentKind::MinimapRadar || s.catalog.matches().len() != 1 {
        return Err("遊戲篩選異常".into());
    }
    s.search("沒有這個元件")?;
    if s.rect("複製程式碼").is_ok() {
        return Err("空清單仍可複製".into());
    }
    s.click("清除篩選")?;
    if !s.catalog.query.is_empty() || s.catalog.matches().len() != COMPONENT_REGISTRY.len() {
        return Err("無法還原清單".into());
    }
    s.search("摺疊手風琴")?;
    s.click("航班偏好")?;
    if s.rect("直飛優先").is_ok() {
        return Err("收合後選項仍顯示".into());
    }
    s.click("航班偏好")?;
    s.rect("直飛優先")?;
    Ok(())
}

/// <summary>在嵌入頁切換應用與遊戲分類，外部跳轉須揭示目標。無效鍵不得清空使用者搜尋或展開展廳捷徑。</summary>
#[test]
fn embedded_routes() -> Result<()> {
    let mut s = Session::new();
    s.catalog = Catalog::new(true);
    s.rect("返回上一頁")?;
    assert!(s.rect("展廳快速定位").is_err());
    s.click("遊戲")?;
    s.search("雷達")?;
    assert_eq!(s.catalog.current(), Some("bricks.minimap_radar"));
    assert!(!s.catalog.focus("bricks.unknown"));
    assert_eq!(s.catalog.query, "雷達");
    assert_eq!(s.catalog.mode, 2);
    assert!(s.catalog.focus("bricks.carousel"));
    s.frame(vec![]);
    assert!(s.catalog.query.is_empty() && s.catalog.mode == 0);
    assert_eq!(s.catalog.current(), Some("bricks.carousel"));
    s.rect("上一張")?;
    s.click("應用")?;
    s.search("agenda_card")?;
    assert!(s.catalog.focus("bricks.sortable_list"));
    assert_eq!(s.catalog.mode, 1);
    assert_eq!(s.catalog.query, "agenda_card");
    s.rect("行程卡")?;
    s.search("不匹配")?;
    assert_eq!(s.catalog.current(), None);
    Ok(())
}

/// <summary>內嵌應用取得的程式與命令列匯出完全相同。每次建立預覽都應該擁有獨立狀態。</summary>
#[test]
fn embedded_programs() -> Result<()> {
    assert!(program("bricks.invalid").is_none());
    assert!(preview("bricks.invalid").is_none());
    for entry in COMPONENT_REGISTRY {
        assert_eq!(program(entry.id), sample(entry.kind).map(Sample::program));
        assert!(preview(entry.id).is_some());
    }
    let mut s = Session::new();
    s.search("bricks.button")?;
    s.click("收藏雪山行程")?;
    assert!(s.catalog.focus("bricks.button"));
    s.rect("取消收藏")?;
    let mut draw = preview("bricks.button").ok_or("缺少按鈕")?;
    let frame = s.ctx.run(egui::RawInput::default(), |ctx| {
        show(ctx, &mut s.theme, |page| draw(page))
    });
    let tree = frame
        .platform_output
        .accesskit_update
        .ok_or("沒有範例節點")?;
    assert!(
        tree.nodes
            .iter()
            .any(|(_, n)| n.label() == Some("收藏雪山行程"))
    );
    Ok(())
}
