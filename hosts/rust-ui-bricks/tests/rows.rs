//! 單獨使用原生資料列。完全不依賴印件樣本和設定工作台。
use rust_ui_bricks::{
    egui::{self, Event, Modifiers, PointerButton, Rect, accesskit::Role, vec2},
    prelude::*,
    skin,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
struct List {
    ctx: egui::Context,
    width: f32,
    reverse: bool,
    actions: Vec<(u32, ListEvent)>,
}
impl List {
    /// <summary>輸入兩個文字相同的項目，僅以應用提供的鍵區分。</summary>
    fn new() -> Self {
        let ctx = egui::Context::default();
        skin::fonts(&ctx);
        ctx.enable_accesskit();
        Self {
            ctx,
            width: 800.,
            reverse: false,
            actions: Vec::new(),
        }
    }
    /// <summary>顯示相同一組可變資料，換欄時不更換根卡片識別。</summary>
    fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        self.ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(self.width, 400.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                show(ctx, &mut Theme::Frost, |ui| {
                    ui.compact_card("schedule", |card| {
                        for id in if self.reverse { [8, 7] } else { [7, 8] } {
                            let row = ListRow::new(
                                "年度作品發表會 · 以相同的名稱核對不同的業務鍵",
                                false,
                            )
                            .caption("攝影與紀錄 · 台中")
                            .action("查看")
                            .status("待確認")
                            .selectable(id != 8);
                            if let Some(event) = card.list_row(id, row) {
                                self.actions.push((id, event));
                            }
                        }
                    });
                });
            },
        )
    }
    /// <summary>由原生節點辨識兩個不交疊的點擊區，窄窗仍保留完整讀屏名稱。</summary>
    fn rects(&mut self) -> Result<Vec<(Rect, Rect)>> {
        self.frame(vec![]);
        let frame = self.frame(vec![]);
        let tree = frame.platform_output.accesskit_update.ok_or("無節點")?;
        let mut checks = Vec::new();
        let mut buttons = Vec::new();
        for (_, n) in tree.nodes {
            if !n
                .label()
                .is_some_and(|s| s.contains("業務鍵") && s.contains("台中") && s.contains("待確認"))
            {
                continue;
            }
            let r = n.bounds().ok_or("無範圍")?;
            let rect = Rect::from_min_max(
                egui::pos2(r.x0 as f32, r.y0 as f32),
                egui::pos2(r.x1 as f32, r.y1 as f32),
            );
            assert!(rect.is_positive() && rect.left() >= 0. && rect.right() <= self.width);
            match n.role() {
                Role::Button => buttons.push(rect),
                Role::CheckBox => checks.push((rect, n.is_disabled())),
                _ => {}
            }
        }
        assert_eq!((checks.len(), buttons.len()), (2, 2));
        // 輔助節點更新順序並非畫面順序，按上下位置取列，另驗證停用狀態確實隨資料移動。
        checks.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()));
        buttons.sort_by(|a, b| a.top().total_cmp(&b.top()));
        assert_eq!([checks[0].1, checks[1].1], [self.reverse, !self.reverse]);
        let pairs = checks
            .into_iter()
            .map(|(r, _)| r)
            .zip(buttons)
            .collect::<Vec<_>>();
        for (check, button) in &pairs {
            assert!(check.right() < button.left());
            assert_eq!(button.right(), pairs[0].1.right());
        }
        Ok(pairs)
    }
    /// <summary>按下和抬起分幀，能在中途插入重排。</summary>
    fn pointer(&mut self, target: Rect, pressed: bool) {
        let pos = target.center();
        self.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                pressed,
                modifiers: Modifiers::NONE,
                button: PointerButton::Primary,
            },
        ]);
    }
}
/// <summary>核取、停用及查看三種操作獨立。改變順序後按原位置釋放不會查閱另一列。</summary>
#[test]
fn actions_follow_stable_keys() -> Result<()> {
    let mut list = List::new();
    let rects = list.rects()?;
    for rect in [rects[0].0, rects[1].0, rects[1].1] {
        list.pointer(rect, true);
        list.pointer(rect, false);
    }
    assert_eq!(
        list.actions,
        [(7, ListEvent::Toggle(true)), (8, ListEvent::Open)]
    );
    list.pointer(rects[0].1, true);
    list.reverse = true;
    let rects = list.rects()?;
    list.pointer(rects[0].1, false);
    assert_eq!(list.actions.len(), 2, "{:?}", list.actions);
    list.pointer(rects[0].1, true);
    list.pointer(rects[0].1, false);
    assert_eq!(list.actions.last(), Some(&(8, ListEvent::Open)));
    Ok(())
}
/// <summary>長中文與同名操作在窄欄轉成雙行，寬窗還原，點擊區對齊。</summary>
#[test]
fn list_layout_fits_and_recovers() -> Result<()> {
    let mut list = List::new();
    for w in [780., 480., 348., 270., 920.] {
        list.width = w;
        let rects = list.rects()?;
        let h = rects[0].0.height();
        if w > 600. {
            assert_eq!(h, 34.);
        } else if w < 350. {
            assert_eq!(h, 54.);
        }
        assert!(rects[1].0.top() > rects[0].0.bottom());
    }
    Ok(())
}
