//! 數字欄的輸入和語義回歸。只使用框架公開的回合、指標與輔助功能樹。
use bricks_components::{NumberStep, NumberStepperSpec};
use bricks_egui::BricksUi;
use bricks_resolve::{ThemePublisher, ThemeSpec};
use bricks_tokens::MountId;
use egui::{Context, Event, Id, Key, Modifiers, PointerButton, RawInput};

/// <summary>非單位的步距須與輔助功能資訊相同。跨零、端點和禁用時檢查按鈕與鍵盤行為。</summary>
#[test]
fn input_and_numeric_semantics() -> Result<(), Box<dyn std::error::Error>> {
    let theme = ThemePublisher::new(&ThemeSpec::default())?;
    let ctx = Context::default();
    ctx.enable_accesskit();
    let base = NumberStepperSpec {
        mount: MountId::try_from(101)?,
        label: "偏移",
        min: -7,
        max: 5,
        step: 3,
        value: -1,
        disabled: false,
    };
    let draw = |events, spec: NumberStepperSpec| {
        let mut drawn = None;
        let output = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let view = BricksUi::new(theme.current(), Id::new("number-test"), None);
                    drawn = Some(view.number_stepper(ui, spec));
                });
            },
        );
        drawn
            .zip(output.platform_output.accesskit_update)
            .ok_or("缺少數字框及語義節點")
    };
    let ((field, change), tree) = draw(vec![], base)?;
    assert!(change.is_none());
    let numeric = tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("偏移") && n.numeric_value().is_some())
        .ok_or("數值節點")?;
    assert_eq!(numeric.1.numeric_value(), Some(-1.));
    assert_eq!(numeric.1.min_numeric_value(), Some(-7.));
    assert_eq!(numeric.1.max_numeric_value(), Some(5.));
    assert_eq!(numeric.1.numeric_value_step(), Some(3.));
    let key = |key| {
        [true, false]
            .map(|pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            })
            .to_vec()
    };
    field.request_focus();
    assert_eq!(
        draw(key(Key::ArrowUp), base)?.0.1,
        base.change(NumberStep::Increment)
    );
    assert_eq!(
        draw(key(Key::ArrowDown), base)?.0.1,
        base.change(NumberStep::Decrement)
    );
    assert!(
        draw(key(Key::ArrowUp), NumberStepperSpec { value: 5, ..base })?
            .0
            .1
            .is_none()
    );
    assert!(
        draw(
            key(Key::ArrowDown),
            NumberStepperSpec {
                disabled: true,
                ..base
            }
        )?
        .0
        .1
        .is_none()
    );
    field.surrender_focus();
    for (spec, name, action) in [
        (base, "增加偏移", NumberStep::Increment),
        (base, "減少偏移", NumberStep::Decrement),
        (
            NumberStepperSpec {
                disabled: true,
                ..base
            },
            "增加偏移",
            NumberStep::Increment,
        ),
        (
            NumberStepperSpec { value: -7, ..base },
            "減少偏移",
            NumberStep::Decrement,
        ),
    ] {
        let tree = draw(vec![], spec)?.1;
        let rect = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(name))
            .and_then(|(_, n)| n.bounds())
            .ok_or("缺少按鈕座標")?;
        let pos = egui::pos2(
            (rect.x0 + rect.x1) as f32 / 2.,
            (rect.y0 + rect.y1) as f32 / 2.,
        );
        let mouse = |pressed| {
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]
        };
        assert!(draw(mouse(true), spec)?.0.1.is_none());
        assert_eq!(draw(mouse(false), spec)?.0.1, spec.change(action));
    }
    Ok(())
}
