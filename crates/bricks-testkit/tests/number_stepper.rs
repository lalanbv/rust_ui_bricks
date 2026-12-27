//! 以逐一列舉可達值驗證整數步進，涵蓋跨零、端點、不可整除和無效掛載。
use bricks_components::{NumberStep::*, NumberStepperSpec};
use bricks_tokens::{BricksError, MountId};

/// <summary>遍歷小範圍的所有合法值，對照相鄰格點、指定輸入、兩端、停用及過期操作。</summary>
#[test]
fn stepper_matches_enumerated_grid() -> Result<(), BricksError> {
    let mount = MountId::try_from(1)?;
    for min in -8..=8 {
        for step in 1..=6 {
            for length in 1..=8 {
                let max = min + step * length;
                let values: Vec<i32> = (min..=max).step_by(step as usize).collect();
                for (i, &value) in values.iter().enumerate() {
                    let spec = NumberStepperSpec {
                        mount,
                        label: "數量",
                        value,
                        min,
                        max,
                        step,
                        disabled: false,
                    };
                    assert_eq!(
                        spec.change(Increment).map(|e| e.value),
                        values.get(i + 1).copied()
                    );
                    assert_eq!(
                        spec.change(Decrement).map(|e| e.value),
                        i.checked_sub(1).map(|j| values[j])
                    );
                    assert_eq!(
                        spec.change(Minimum).map(|e| e.value),
                        (i != 0).then_some(min)
                    );
                    assert_eq!(
                        spec.change(Maximum).map(|e| e.value),
                        (i + 1 < values.len()).then_some(max)
                    );
                    for target in min - 1..=max + 1 {
                        let change = spec.change(Set(target));
                        let expected = values.contains(&target) && target != value;
                        assert_eq!(change.is_some(), expected);
                        if let Some(e) = change {
                            assert!(spec.accepts(e));
                            assert!(
                                !NumberStepperSpec {
                                    value: target,
                                    ..spec
                                }
                                .accepts(e)
                            );
                            assert!(
                                !NumberStepperSpec {
                                    disabled: true,
                                    ..spec
                                }
                                .accepts(e)
                            );
                            assert!(
                                !NumberStepperSpec {
                                    mount: MountId::try_from(2)?,
                                    ..spec
                                }
                                .accepts(e)
                            );
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// <summary>完整整數範圍和超過有號差值的格點仍能進退。拒絕錯誤規格，避免回繞。</summary>
#[test]
fn extremes_and_invalid_specs() -> Result<(), BricksError> {
    let spec = NumberStepperSpec {
        mount: MountId::try_from(77)?,
        label: "偏移",
        value: i32::MIN,
        min: i32::MIN,
        max: i32::MAX,
        step: 1,
        disabled: false,
    };
    assert!(spec.change(Decrement).is_none());
    let last = NumberStepperSpec {
        value: i32::MAX,
        ..spec
    };
    assert!(last.change(Increment).is_none());
    assert_eq!(spec.change(Maximum).map(|e| e.value), Some(i32::MAX));
    assert_eq!(last.change(Minimum).map(|e| e.value), Some(i32::MIN));
    let large = NumberStepperSpec {
        step: i32::MAX,
        max: i32::MAX - 1,
        value: -1,
        ..spec
    };
    assert_eq!(large.change(Increment).map(|e| e.value), Some(i32::MAX - 1));
    assert_eq!(large.change(Decrement).map(|e| e.value), Some(i32::MIN));
    for bad in [
        NumberStepperSpec { label: " ", ..spec },
        NumberStepperSpec {
            mount: MountId::INVALID,
            ..spec
        },
        NumberStepperSpec { step: 0, ..spec },
        NumberStepperSpec { step: -1, ..spec },
        NumberStepperSpec { step: 2, ..spec },
        NumberStepperSpec {
            min: 1,
            max: 0,
            ..spec
        },
        NumberStepperSpec { value: 0, ..large },
        NumberStepperSpec { min: 0, ..spec },
        NumberStepperSpec {
            max: spec.min,
            ..spec
        },
    ] {
        for step in [Increment, Decrement, Minimum, Maximum, Set(1)] {
            assert!(bad.change(step).is_none());
        }
    }
    Ok(())
}
