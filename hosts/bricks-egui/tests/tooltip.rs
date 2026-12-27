//! 在不接觸系統指標的情況下，直接把座標輸入框架，核對浮動文字和焦點。
use bricks_components::{TooltipPlan, TooltipSpec, TooltipState};
use bricks_egui::BricksUi;
use bricks_workbench::{Screen, Workbench};
use egui::{Context, Event, Id, RawInput, pos2, vec2};
use std::error::Error;

/// <summary>由按鈕移入提示仍顯示，離開才收起。行內模式不取焦點，也不接走退出鍵。</summary>
#[test]
fn pointer_can_read_without_focus() -> Result<(), Box<dyn Error>> {
    let ctx = Context::default();
    let model = Workbench::at(Screen::Records, std::path::PathBuf::new())?;
    let view = BricksUi::new(model.theme(), Id::new("hint"), None);
    let mut hint = TooltipState::default();
    let mut draw = |events: Vec<Event>, inline: bool| {
        let mut result = (egui::Pos2::ZERO, TooltipPlan::Hidden, false);
        let _ = ctx.run(
            RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(pos2(0., 0.), vec2(340., 400.))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.add_space(90.);
                    let button = ui.button("Copy");
                    let plan = view.tooltip(
                        ui,
                        &button,
                        &mut hint,
                        TooltipSpec::plain("Paste to search"),
                        inline,
                    );
                    result = (button.rect.center(), plan, button.has_focus());
                });
            },
        );
        result
    };
    let center = draw(vec![], false).0;
    let (_, plan, focused) = draw(vec![Event::PointerMoved(center)], false);
    assert!(!focused);
    let TooltipPlan::Floating(rect) = plan else {
        return Err("沒有浮動提示".into());
    };
    let inside = pos2((rect.x + 5) as f32, (rect.y + 5) as f32);
    let (_, over, focused) = draw(vec![Event::PointerMoved(inside)], false);
    assert_eq!(over, plan);
    assert!(!focused);
    assert_eq!(draw(vec![Event::PointerGone], false).1, TooltipPlan::Hidden);
    assert_eq!(
        draw(vec![Event::PointerMoved(inside)], false).1,
        TooltipPlan::Hidden
    );
    assert_eq!(draw(vec![], true).1, TooltipPlan::Inline);
    assert!(!hint.dismiss(false));
    Ok(())
}
