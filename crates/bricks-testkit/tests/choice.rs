//! 受控選擇的狀態表。模型只接納一次實際改變，停用與原生回填不產生選擇。
use bricks_components::{
    CheckboxSpec, Checked, ChoiceKind, ChoiceSpec, RadioGroupSpec, SwitchSpec,
};
use bricks_tokens::{BricksError, IdAllocator, MountId};

/// <summary>雙重旗標正規化為混合狀態，下一次變更指向全選。</summary>
#[test]
fn checkbox_transitions_are_explicit() -> Result<(), BricksError> {
    let mount = IdAllocator::new().next_id()?;
    for checked in [false, true] {
        for indeterminate in [false, true] {
            let input = CheckboxSpec {
                mount,
                label: "全選",
                checked,
                indeterminate,
                disabled: false,
            };
            let spec = ChoiceSpec::from(input);
            let event = spec
                .activate()
                .ok_or_else(|| BricksError::invalid("test.no_event"))?;
            assert_eq!(event.desired, !checked || indeterminate);
            assert_eq!(event.before == Checked::Mixed, indeterminate);
            assert_eq!(event.kind, ChoiceKind::Checkbox);
            assert!(spec.accepts(event));
            let next = CheckboxSpec {
                checked: event.desired,
                indeterminate: false,
                ..input
            };
            assert!(!ChoiceSpec::from(next).accepts(event));
            assert!(
                !ChoiceSpec::from(CheckboxSpec {
                    disabled: true,
                    ..input
                })
                .accepts(event)
            );
        }
    }
    Ok(())
}

/// <summary>開關不能採混合態。相同鍵、不同控制項種類的事件也不可互用。</summary>
#[test]
fn switch_rejects_mixed_or_wrong_source() -> Result<(), BricksError> {
    let mount = IdAllocator::new().next_id()?;
    let spec = ChoiceSpec::from(SwitchSpec {
        mount,
        label: "深色",
        checked: false,
        disabled: false,
    });
    let event = spec
        .activate()
        .ok_or_else(|| BricksError::invalid("test.no_event"))?;
    assert!(event.desired);
    assert!(
        !ChoiceSpec {
            kind: ChoiceKind::Checkbox,
            ..spec
        }
        .accepts(event)
    );
    assert!(
        ChoiceSpec {
            state: Checked::Mixed,
            ..spec
        }
        .activate()
        .is_none()
    );
    assert!(
        ChoiceSpec {
            mount: MountId::INVALID,
            ..spec
        }
        .activate()
        .is_none()
    );
    assert!(
        ChoiceSpec {
            disabled: true,
            ..spec
        }
        .activate()
        .is_none()
    );
    Ok(())
}

/// <summary>單選不能取消自己、跨群組、跨掛載或以越界索引產生選擇。</summary>
#[test]
fn radio_group_owns_exactly_one_value() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let item = ids.next_id()?;
    let group = RadioGroupSpec {
        mount: ids.next_id()?,
        legend: "間距",
        options: &["緊湊", "標準", "寬鬆"],
        selected_index: 1,
    };
    let change = group
        .option(0, item, false)?
        .activate()
        .ok_or_else(|| BricksError::invalid("test.no_event"))?;
    assert!(group.option(1, item, false)?.activate().is_none());
    assert!(group.option(0, item, true)?.activate().is_none());
    assert!(!group.option(2, item, false)?.accepts(change));
    assert!(!group.option(0, ids.next_id()?, false)?.accepts(change));
    assert!(
        !RadioGroupSpec {
            mount: ids.next_id()?,
            ..group
        }
        .option(0, item, false)?
        .accepts(change)
    );
    assert!(group.option(3, item, false).is_err());
    assert!(
        RadioGroupSpec {
            selected_index: 4,
            ..group
        }
        .option(0, item, false)
        .is_err()
    );
    Ok(())
}
