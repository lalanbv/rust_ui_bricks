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
    for d in entries() {
        s.search(d.id)?;
        if d.descriptor.is_some() && evidence(d.id).is_none() {
            return Err(format!("圖鑑缺少實測記錄 {}", d.id).into());
        }
        if s.catalog.selected != d.id {
            return Err(format!("選取錯誤 {}", d.id).into());
        }
        {
            let item = d.example;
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
        }
    }
    verified.sort_unstable();
    verified.dedup();
    if verified.len() != EXAMPLES.len()
        || entries().iter().filter(|e| e.descriptor.is_some()).count() != COMPONENT_REGISTRY.len()
    {
        return Err("範例存在重複或未登錄的元件".into());
    }
    println!(
        "圖鑑 {} 個登錄項目，{} 項複製內容一致",
        COMPONENT_REGISTRY.len(),
        verified.len()
    );
    for width in [360., 700., 1120.] {
        s.width = width;
        s.theme = if width == 360. {
            Theme::Midnight
        } else {
            Theme::Frost
        };
        for d in entries() {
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

/// <summary>OVL-08。以實際圖鑑範例逐層退出、回到建議、修改草稿並從外層提交。</summary>
#[test]
fn nested_dialog_in_catalog() -> Result<()> {
    for (width, theme) in [(360., Theme::Midnight), (1120., Theme::Frost)] {
        let mut s = Session::new();
        s.width = width;
        s.theme = theme;
        s.search("bricks.dialog")?;
        s.click("編輯名稱")?;
        s.click("挑選建議名稱")?;
        let press = |s: &mut Session, key| {
            for pressed in [true, false] {
                s.frame(vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }]);
            }
        };
        s.rect("山谷夜景")?;
        press(&mut s, egui::Key::Escape);
        assert!(s.rect("山谷夜景").is_err());
        s.rect("行程名稱")?;
        press(&mut s, egui::Key::Enter);
        s.click("湖畔散步")?;
        s.rect("行程名稱")?;
        let output = s.frame(vec![]);
        let tree = output
            .platform_output
            .accesskit_update
            .ok_or("沒有對話框節點")?;
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("行程名稱")
                    && node.value() == Some("湖畔散步"))
        );
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.value() == Some("冬日雪山"))
        );
        s.click("套用名稱")?;
        assert!(s.rect("行程名稱").is_err());
        let output = s.frame(vec![]);
        let tree = output
            .platform_output
            .accesskit_update
            .ok_or("沒有名稱節點")?;
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.value() == Some("湖畔散步"))
        );
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.value() == Some("冬日雪山"))
        );
    }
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
    assert!(s.rect("查看快捷鍵").is_err());
    s.click("開啟 排序與快捷鍵")?;
    assert_eq!(s.catalog.current(), Some("bricks.combo.actions"));
    s.click("查看快捷鍵")?;
    s.rect("收起快捷鍵")?;
    s.click("重設範例")?;
    s.rect("查看快捷鍵")?;
    s.click("基礎件")?;
    assert!(s.catalog.matches().iter().all(|d| d.level() == "基礎件"));
    s.search("bUtToN")?;
    s.click("收藏雪山行程")?;
    s.theme = Theme::Midnight;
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
    s.click("場景件")?;
    s.search("bricks.minimap_radar")?;
    if s.catalog.selected != "bricks.minimap_radar" || s.catalog.matches().len() != 1 {
        return Err("遊戲篩選異常".into());
    }
    s.search("沒有這個元件")?;
    if s.rect("複製程式碼").is_ok() {
        return Err("空清單仍可複製".into());
    }
    s.click("清除搜尋")?;
    assert_eq!(s.catalog.mode, 4);
    assert!(s.catalog.query.is_empty());
    assert!(!s.catalog.matches().is_empty());
    s.click("清除全部")?;
    if !s.catalog.query.is_empty() || s.catalog.matches().len() != entries().len() {
        return Err("無法還原清單".into());
    }
    s.search("摺疊手風琴")?;
    s.click("航班偏好")?;
    if s.rect("直飛優先").is_ok() {
        return Err("收合後選項仍顯示".into());
    }
    s.click("航班偏好")?;
    s.rect("直飛優先")?;
    for (width, theme) in [
        (360., Theme::Midnight),
        (700., Theme::Plum),
        (1120., Theme::Frost),
    ] {
        recover_catalog(width, theme)?;
        recover_flights(width, theme)?;
    }
    Ok(())
}

/// <summary>由輔助節點檢查焦點，避免按鈕消失後下一個按鍵意外送到結果或範例。</summary>
#[cfg(test)]
fn focused_search(session: &mut Session, label: &str) -> Result<()> {
    let tree = session
        .frame(vec![])
        .platform_output
        .accesskit_update
        .ok_or("缺少焦點樹")?;
    assert!(
        tree.nodes
            .iter()
            .any(|(id, node)| *id == tree.focus && node.label() == Some(label)),
        "焦點沒有回到{label}"
    );
    Ok(())
}

/// <summary>交叉比對各種放寬方式、預估筆數及復焦。沒有結果時不可顯示舊預覽。</summary>
#[cfg(test)]
fn recover_catalog(width: f32, theme: Theme) -> Result<()> {
    use egui::accesskit::{Action, ActionRequest, Live, Role};
    let mut s = Session::new();
    s.width = width;
    s.theme = theme;
    s.click("基礎件")?;
    s.search("bricks.carousel")?;
    assert!(s.catalog.current().is_none());
    assert!(s.rect("複製程式碼").is_err());
    let label = "移除「基礎件」";
    let rect = s.rect(label)?;
    assert!(
        rect.left() >= 0. && rect.right() <= width && rect.bottom() < s.rect("清除搜尋")?.top()
    );
    let tree = s
        .frame(vec![])
        .platform_output
        .accesskit_update
        .ok_or("缺少空狀態")?;
    assert!(
        tree.nodes
            .iter()
            .any(|(_, node)| node.role() == Role::Status
                && node.live() == Some(Live::Polite)
                && node.label() == Some("沒有相符元件"))
    );
    let (target, node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(label))
        .ok_or("沒有放寬建議")?;
    assert_eq!(node.description(), Some("顯示 1 項結果"));
    // 先以輔助動作聚焦，再以鍵盤啟動，涵蓋無指標路徑。
    s.frame(vec![Event::AccessKitActionRequest(ActionRequest {
        target: *target,
        action: Action::Focus,
        data: None,
    })]);
    for pressed in [true, false] {
        s.frame(vec![Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }
    focused_search(&mut s, "搜尋元件")?;
    assert_eq!(s.catalog.query, "bricks.carousel");
    assert_eq!(s.catalog.current(), Some("bricks.carousel"));
    assert_eq!(s.catalog.matches().len(), 1);
    s.catalog.domain = Some(ComponentCategory::Forms);
    s.click("移除「表單」")?;
    assert!(s.catalog.domain.is_none());
    assert_eq!(s.catalog.query, "bricks.carousel");

    s.catalog.domain = Some(ComponentCategory::Actions);
    s.click("基礎件")?;
    s.click("清除篩選")?;
    assert!(s.catalog.domain.is_none() && s.catalog.mode == 0);
    assert_eq!(s.catalog.query, "bricks.carousel");
    s.catalog.domain = Some(ComponentCategory::DirectManipulation);
    s.click("互動件")?;
    s.click("移除 互動件")?;
    assert_eq!(s.catalog.mode, 0);
    s.click("清除搜尋元件")?;
    focused_search(&mut s, "搜尋元件")?;
    assert_eq!(
        s.catalog.domain,
        Some(ComponentCategory::DirectManipulation)
    );
    assert!(s.catalog.query.is_empty());
    assert!(s.rect("清除搜尋元件").is_err());
    s.click("移除 互動")?;
    assert!(s.catalog.domain.is_none());
    assert_eq!(s.catalog.current(), Some("bricks.carousel"));
    s.catalog.domain = Some(ComponentCategory::Actions);
    s.click("場景件")?;
    s.search("無此元件")?;
    s.click("重設全部")?;
    assert_eq!(s.catalog.matches().len(), entries().len());
    s.search("  輪播　CaRoUsEl  ")?;
    assert_eq!(s.catalog.current(), Some("bricks.carousel"));
    Ok(())
}

/// <summary>圖鑑測試與預覽共用同一段實際操作，逐步回傳當前範例，避免為圖片另造一套航班資料。</summary>
fn flight_steps(
    width: f32,
    theme: Theme,
    mut capture: impl FnMut(&str, &mut Catalog) -> Result<()>,
) -> Result<Session> {
    let mut s = Session::new();
    s.width = width;
    s.theme = theme;
    s.search("航班 標籤")?;
    if s.catalog.current() != Some("bricks.combo.labels") {
        return Err("多詞搜尋沒有定位到航班篩選與標籤".into());
    }
    capture("flights", &mut s.catalog)?;
    s.click("札幌")?;
    s.click("搜尋航班")?;
    s.frame(vec![Event::Text("清邁".into())]);
    if s.rect("札幌").is_ok() {
        return Err("查無航班時不應顯示舊封面".into());
    }
    s.rect("移除 札幌")?;
    s.rect("移除 山景")?;
    capture("blocked", &mut s.catalog)?;
    s.click("移除「只看直飛」")?;
    s.rect("清邁")?;
    s.rect("移除 札幌")?;
    s.rect("移除 山景")?;
    capture("recovered", &mut s.catalog)?;
    Ok(s)
}

/// <summary>以寬窗淺色主題重播航班範例並交由畫布擷取。</summary>
pub(super) fn preview_flights(capture: impl FnMut(&str, &mut Catalog) -> Result<()>) -> Result<()> {
    flight_steps(1120., Theme::Frost, capture)?;
    Ok(())
}

/// <summary>在同一個圖鑑內交錯操作兩個搜尋欄，復原航班時保留外層搜尋、已選目的地及偏好。</summary>
#[cfg(test)]
fn recover_flights(width: f32, theme: Theme) -> Result<()> {
    let mut s = flight_steps(width, theme, |_, _| Ok(()))?;
    focused_search(&mut s, "搜尋航班")?;
    let tree = s
        .frame(vec![])
        .platform_output
        .accesskit_update
        .ok_or("沒有航班節點")?;
    assert!(
        tree.nodes
            .iter()
            .any(|(_, n)| n.label() == Some("清邁") && n.description() == Some("10:00 · 轉機"))
    );
    s.click("清除搜尋航班")?;
    s.rect("移除 札幌")?;
    s.rect("移除 山景")?;
    s.rect("札幌")?;
    assert_eq!(s.catalog.query, "航班 標籤");
    s.click("清除搜尋元件")?;
    assert_eq!(s.catalog.current(), Some("bricks.combo.labels"));
    s.rect("移除 札幌")?;
    s.click("只看直飛")?;
    s.click("白天出發")?;
    s.click("搜尋航班")?;
    s.frame(vec![Event::Text("特羅姆瑟".into())]);
    s.click("清除篩選")?;
    s.rect("特羅姆瑟")?;
    assert!(s.rect("清邁").is_err());
    Ok(())
}

/// <summary>在嵌入頁切換互動與場景分類，外部跳轉須揭示目標。無效鍵不得清空使用者搜尋或展開展廳捷徑。</summary>
#[test]
fn embedded_routes() -> Result<()> {
    let mut s = Session::new();
    s.catalog = Catalog::new(true);
    s.rect("返回上一頁")?;
    assert!(s.rect("展廳快速定位").is_err());
    s.click("場景件")?;
    s.search("雷達")?;
    assert_eq!(s.catalog.current(), Some("bricks.minimap_radar"));
    assert!(!s.catalog.focus("bricks.unknown"));
    assert_eq!(s.catalog.query, "雷達");
    assert_eq!(s.catalog.mode, 4);
    assert!(s.catalog.focus("bricks.carousel"));
    s.frame(vec![]);
    assert!(s.catalog.query.is_empty() && s.catalog.mode == 0);
    assert_eq!(s.catalog.current(), Some("bricks.carousel"));
    s.rect("上一張")?;
    s.click("互動件")?;
    s.search("agenda_card")?;
    assert!(s.catalog.focus("bricks.sortable_list"));
    assert_eq!(s.catalog.mode, 2);
    assert_eq!(s.catalog.query, "agenda_card");
    s.rect("行程卡")?;
    s.search("不匹配")?;
    assert_eq!(s.catalog.current(), None);
    Ok(())
}

/// <summary>從實際搜尋節點重播鍵入、貼上、輔助改值、選字與離開後晚到的確認。兩種欄寬共用相同規則。</summary>
#[test]
fn search_commits_only_confirmed_text() -> Result<()> {
    use egui::ImeEvent::{Commit, Disabled, Enabled, Preedit};
    use egui::accesskit::{Action, ActionData, ActionRequest};
    for width in [360., 1120.] {
        let mut s = Session::new();
        s.width = width;
        let tree = s
            .click("搜尋元件")?
            .platform_output
            .accesskit_update
            .ok_or("缺少搜尋節點")?;
        let (target, node) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("搜尋元件"))
            .ok_or("搜尋欄沒有標題")?;
        assert!(node.supports_action(Action::SetValue));
        let set_value = |text: &str| {
            Event::AccessKitActionRequest(ActionRequest {
                target: *target,
                action: Action::SetValue,
                data: Some(ActionData::Value(text.into())),
            })
        };
        for ch in "vector_preview".chars() {
            s.frame(vec![Event::Text(ch.to_string())]);
        }
        assert_eq!(s.catalog.query, "vector_preview");
        assert_eq!(s.catalog.current(), Some("bricks.vector_preview"));
        s.frame(vec![set_value("向量")]);
        assert_eq!(s.catalog.query, "向量");
        s.frame(vec![Event::Paste("圖片".into())]);
        assert_eq!(s.catalog.query, "向量圖片");
        assert_eq!(s.catalog.matches().len(), 1);
        s.frame(vec![set_value("")]);
        assert!(s.catalog.focus("bricks.vector_preview"));
        let candidate = || Event::Ime(Preedit("anniu".into()));
        s.frame(vec![Event::Ime(Enabled), candidate()]);
        s.frame(vec![set_value("按鈕")]);
        assert!(s.catalog.query.is_empty());
        assert_eq!(s.catalog.current(), Some("bricks.vector_preview"));
        s.catalog.leave();
        s.frame(vec![Event::Ime(Commit("舊".into()))]);
        assert!(s.catalog.query.is_empty());
        s.search("bricks.carousel")?;
        s.frame(vec![Event::Ime(Enabled), candidate()]);
        s.click("清除搜尋元件")?;
        focused_search(&mut s, "搜尋元件")?;
        s.frame(vec![Event::Ime(Commit("遲到".into()))]);
        assert!(s.catalog.query.is_empty());
        s.frame(vec![Event::Ime(Enabled), candidate()]);
        s.frame(vec![Event::Ime(Commit("按".into())), candidate()]);
        assert_eq!(s.catalog.query, "按");
        s.frame(vec![Event::Ime(Commit("鈕".into())), Event::Ime(Disabled)]);
        assert_eq!(s.catalog.query, "按鈕");
        assert_eq!(s.catalog.current(), Some("bricks.button"));
        s.frame(vec![Event::Ime(Enabled), candidate()]);
        s.click("清除全部")?;
        s.click("搜尋元件")?;
        s.frame(vec![Event::Ime(Commit("舊".into()))]);
        assert!(s.catalog.query.is_empty());
    }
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

/// <summary>讓每份單件和組合實際繪製於每種品牌的明暗模式下，核對原生輸入及語義色。</summary>
#[test]
fn every_preview_uses_workspace_colors() -> Result<()> {
    use rust_ui_bricks::tokens::SemanticPalette;
    let ctx = Context::default();
    rust_ui_bricks::skin::fonts(&ctx);
    for e in entries() {
        let mut demo = preview(e.id).ok_or("缺少元件預覽")?;
        for brand in BrandPreset::ALL {
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                let palette = Palette::brand(brand, mode).with_surface(
                    SurfaceStyle::Glass,
                    RadiusScale::Rounded,
                    Density::Normal,
                );
                assert_eq!(palette.semantic(), SemanticPalette::preset(brand, mode));
                let frame = ctx.run(egui::RawInput::default(), |ctx| {
                    show_styled(ctx, palette, &mut None, |page| {
                        assert_eq!(page.palette(), palette);
                        assert_eq!(page.native().visuals().selection.bg_fill, palette.chosen);
                        demo(page);
                        assert_eq!(page.palette(), palette);
                        assert_eq!(page.native().visuals().window_fill, palette.paper);
                    });
                });
                assert!(!frame.shapes.is_empty(), "{} {brand:?} {mode:?}", e.id);
            }
        }
    }
    Ok(())
}

/// <summary>切換設定時同步更新複製結果，保留元件資料。從單件到組合的連結可以原路返回。</summary>
#[test]
fn gallery_source_and_links() -> Result<()> {
    let mut s = Session::new();
    s.catalog = Catalog::gallery();
    s.click("收藏雪山行程")?;
    for theme in [Theme::Frost, Theme::Midnight, Theme::Plum] {
        s.theme = theme;
        s.rect("取消收藏")?;
        let content = program_styled("bricks.button", theme.palette()).ok_or("缺少範例")?;
        assert!(content.contains("run_styled") && content.contains(&theme.palette().preset_code()));
        let frame = s.click("複製程式碼")?;
        assert!(
            frame
                .platform_output
                .commands
                .iter()
                .any(|c| matches!(c,egui::OutputCommand::CopyText(t) if *t==content))
        );
    }
    for item in entries() {
        for link in item.related() {
            assert!(link.related().any(|other| other.id == item.id));
        }
    }
    assert!(s.catalog.focus("bricks.data_table"));
    s.rect("票價")?;
    assert!(s.rect("欄位顯隱").is_err());
    s.click("開啟 可搜尋分頁表格")?;
    s.rect("欄位顯隱")?;
    s.click("下一頁")?;
    assert!(s.catalog.focus("bricks.cover"));
    assert!(entries().iter().any(|e|e.id=="bricks.carousel" && e.related().any(|part|part.id=="bricks.cover")));
    s.search("海岸設計室")?;
    assert_eq!(s.catalog.current(), Some("bricks.account"));
    s.click("海岸設計室")?;
    Ok(())
}

/// <summary>在獨立圖鑑的向量控制項逐幀送入焦點與時間，驗證失焦、恢復和手動暫停的實際繪製。</summary>
#[test]
fn vector_pixels_follow_focus() -> Result<()> {
    use rust_ui_bricks::{Canvas, svg};
    let ctx = Context::default();
    rust_ui_bricks::skin::fonts(&ctx);
    let mut panel = VectorPreview::default();
    let bytes=br#"<svg viewBox="0 0 32 32"><circle cx="16" cy="16" r="12"><animate attributeName="opacity" values="1;0;1" repeatCount="indefinite" dur="1s"/></circle></svg>"#;
    panel.import_vector(&ctx, svg::Document::from_bytes(bytes, 96)?)?;
    let mut canvas = Canvas::default();
    let mut capture = |time: f64, focused: bool| -> Result<Vec<u8>> {
        let mut raw = egui::RawInput {
            time: Some(time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(448., 340.))),
            ..Default::default()
        };
        raw.viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .focused = Some(focused);
        let output = ctx.run(raw, |ctx| {
            show(ctx, &mut Theme::Midnight, |page| panel.show(page));
        });
        canvas.update(&output.textures_delta);
        let area = panel.rect.ok_or("無預覽區")?;
        let width = (448. * output.pixels_per_point).round() as usize;
        let height = (340. * output.pixels_per_point).round() as usize;
        let center = area.center() * output.pixels_per_point;
        let pixels = canvas.paint(&ctx, output, [width, height])?;
        let start = 4 * ((center.y as usize) * width + (center.x as usize));
        Ok(pixels[start..start + 4].to_vec())
    };
    svg::set_paused(&ctx, false);
    let initial = capture(0., true)?;
    let running = capture(0.2, true)?;
    assert_eq!(running, capture(0.4, false)?);
    assert_eq!(running, capture(0.6, true)?);
    let resumed = capture(0.8, true)?;
    if cfg!(target_os = "macos") && svg::reduced_motion() {
        assert_eq!(initial, resumed);
    } else {
        assert_ne!(running, initial);
        assert_ne!(resumed, running);
    }
    svg::set_paused(&ctx, true);
    assert_eq!(resumed, capture(1., true)?);
    assert_eq!(resumed, capture(1.2, true)?);
    Ok(())
}

/// <summary>局部示範複製目前選定的玻璃數值，不改變應用主題。重設後恢復初值。</summary>
#[test]
fn glass_preset_clipboard() -> Result<()> {
    let mut s = Session::new();
    s.search("液態玻璃")?;
    assert_eq!(s.catalog.current(), Some("bricks.glass"));
    s.click("霧面玻璃")?;
    for (style, reset) in [(GlassStyle::FROSTED, false), (GlassStyle::REGULAR, true)] {
        if reset {
            s.click("重設範例")?;
        }
        let code = Theme::Frost.palette().with_glass(style).preset_code();
        let output = s.click("複製玻璃設定")?;
        assert!(output.platform_output.commands.iter().any(|c| {
            matches!(c, egui::OutputCommand::CopyText(text) if *text == format!("let palette = {code};"))
        }));
    }
    Ok(())
}

/// <summary>在圖鑑中完成組字、略過停用站、確認、套用和清空。切換主題後仍保留正式結果。</summary>
#[test]
fn controlled_station_in_catalog() -> Result<()> {
    use egui::{ImeEvent, Key};
    let mut s = Session::new();
    s.catalog = Catalog::gallery();
    s.search("站點快選")?;
    assert_eq!(s.catalog.current(), Some("bricks.combobox"));
    let output = s.frame(vec![]);
    let tree = output.platform_output.accesskit_update.ok_or("缺少欄位")?;
    let b = tree
        .nodes
        .iter()
        .find_map(|(_, node)| {
            if node.role() == egui::accesskit::Role::EditableComboBox
                && node.label() == Some("站點快選")
            {
                node.bounds()
            } else {
                None
            }
        })
        .ok_or("缺少受控站點快選")?;
    let pos = pos2(((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32);
    s.frame(vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        s.frame(vec![Event::PointerButton {
            pos,
            pressed,
            modifiers: Modifiers::NONE,
            button: PointerButton::Primary,
        }]);
    }
    s.frame(vec![
        Event::Ime(ImeEvent::Enabled),
        Event::Ime(ImeEvent::Preedit("ㄅ".into())),
    ]);
    assert!(s.rect("套用站點").is_err());
    s.frame(vec![
        Event::Ime(ImeEvent::Commit("北".into())),
        Event::Ime(ImeEvent::Disabled),
    ]);
    s.rect("北站  河東區")?;
    s.rect("北站  港區")?;
    assert!(s.rect("南站  南區").is_err());
    for key in [Key::ArrowDown, Key::ArrowDown, Key::Enter] {
        let press = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        s.frame(vec![press(true), press(false)]);
    }
    s.click("套用站點")?;
    s.theme = Theme::Midnight;
    s.click("清空草稿")?;
    assert!(s.rect("套用站點").is_err());
    let frame = s.frame(vec![]);
    assert!(frame.shapes.iter().any(|part| matches!(&part.shape,egui::Shape::Text(text) if text.galley.text().contains("已套用　北站 · 港區"))));
    s.click("重設範例")?;
    assert!(s.rect("清空草稿").is_err());
    Ok(())
}
