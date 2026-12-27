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

/// <summary>LIST-O、LIST-27。已選且停用的列在密度、縮放、反向版面和高對比色盤中保有焦點框、勾號及完整讀屏資訊。</summary>
#[test]
fn disabled_check_keeps_focus_and_global_position() -> Result<()> {
    use rust_ui_bricks::list::{ListFocus, ListStore};
    use rust_ui_bricks::tokens::CollectionId;
    let mut store = ListStore::<u32, 3>::new(CollectionId::try_from(1).map_err(|e| e.code)?);
    store
        .publish_collection(&[(2, true), (5, true), (7, true)])
        .map_err(|e| e.code)?;
    store.publish_order(&[7, 2, 5]).map_err(|e| e.code)?;
    assert!(store.toggle_row(2, false));
    store
        .publish_collection(&[(2, false), (5, true), (7, true)])
        .map_err(|e| e.code)?;
    store.publish_order(&[7, 2, 5]).map_err(|e| e.code)?;
    store.set_focus(ListFocus::Row(2)).map_err(|e| e.code)?;
    let before = (
        store.selection_revision(),
        store.condition_revision(),
        store.prepare_action_ticket(&[2]),
    );
    let state = store.row_semantics(2).ok_or("缺少列語義")?;
    assert!(state.selected && state.disabled && state.focused);
    let ctx = egui::Context::default();
    skin::fonts(&ctx);
    ctx.enable_accesskit();
    for pass in 0..6 {
        let rtl = pass >= 3;
        let mut palette = skin::Palette::new(if pass == 0 { 0 } else { 2 });
        if pass >= 4 {
            palette.dim = egui::Color32::WHITE;
            palette.neutral = egui::Color32::BLACK;
            palette.blue = egui::Color32::YELLOW;
            palette.chosen = egui::Color32::BLACK;
        }
        if pass == 2 {
            ctx.set_pixels_per_point(1.75);
        }
        let mut semantic = state;
        if pass == 5 {
            semantic.mixed = true;
            semantic.incomplete = true;
            semantic.error = true;
            semantic.loading = true;
        }
        let draw = || {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(420., 160.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if pass >= 1 {
                            ui.spacing_mut().interact_size.y = 46.;
                        }
                        let layout = if rtl {
                            egui::Layout::right_to_left(egui::Align::Min)
                        } else {
                            egui::Layout::left_to_right(egui::Align::Min)
                        };
                        ui.with_layout(layout, |ui| {
                            let (check, open) = ListRow::new("國際交運紀錄 · ביקורת", false)
                                .caption("範圍外選取仍會保留，不得自動送出")
                                .semantics(semantic)
                                .show(ui, egui::Id::new("record"), palette);
                            assert!(!check.enabled() && open.enabled());
                            assert_eq!(open.rect.left() < check.rect.left(), rtl);
                            assert!(!check.rect.intersects(open.rect));
                        });
                    });
                },
            )
        };
        draw();
        let output = draw();
        let nodes = output
            .platform_output
            .accesskit_update
            .ok_or("缺輔助樹")?
            .nodes;
        let (_, node) = nodes
            .iter()
            .find(|(_, n)| n.role() == Role::CheckBox)
            .ok_or("缺核取")?;
        assert!(node.is_disabled());
        assert_eq!(
            (node.position_in_set(), node.size_of_set()),
            (Some(2), Some(3))
        );
        assert!(
            node.label()
                .is_some_and(|s| s.contains("ביקורת") && s.ends_with("自動送出"))
        );
        assert!(node.description().is_some_and(|s| s.contains("導覽焦點")));
        assert_eq!(node.is_busy(), semantic.loading);
        assert_eq!(
            node.toggled(),
            Some(if pass == 5 {
                egui::accesskit::Toggled::Mixed
            } else {
                egui::accesskit::Toggled::True
            })
        );
        if pass == 5 {
            assert!(
                node.description()
                    .is_some_and(|d| d.contains("未完整") && d.contains("載入失敗"))
            );
        }
        assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Rect(r) if r.stroke.color==palette.blue && r.rect.width()>120.)));
        assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Path(p) if p.points.len()==if semantic.mixed{2}else{3})));
        assert_eq!(
            (
                store.selection_revision(),
                store.condition_revision(),
                store.prepare_action_ticket(&[2])
            ),
            before
        );
    }
    Ok(())
}
