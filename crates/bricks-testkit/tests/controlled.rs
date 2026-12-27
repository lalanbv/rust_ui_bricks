//! 外部應用只透過公開介面交付。回填、版次與實際數值相等分開測試。
use bricks_components::{
    CheckboxSpec, Checked, ChoiceSpec, Control, EditError, RadioGroupSpec, SelectSpec, SliderSpec,
    TextFieldSpec,
};
use bricks_tokens::{BricksError, IdAllocator, MountId};

/// <summary>舊訊息在狀態往返、同值回填或權限往返之後都無效。錯誤不呼叫業務驗證器。</summary>
#[test]
fn expired_messages_never_revive() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut control = Control::new(ids.next_id()?, false)?;
    let before = control.stamp();
    let on = before.propose(true);
    assert_eq!(control.commit(on, |_| false), Err(EditError::Invalid));
    assert_eq!(control.stamp(), before);
    assert_eq!(control.commit(on, |_| true), Ok(()));
    assert_eq!(
        control.commit(control.stamp().propose(false), |_| true),
        Ok(())
    );
    assert_eq!(
        control.commit(on, |_| unreachable!()),
        Err(EditError::Stale)
    );
    let same = control.stamp().propose(false);
    assert_eq!(control.commit(same, |_| true), Err(EditError::Unchanged));
    assert_eq!(control.replace(false), Ok(()));
    assert_eq!(control.commit(same, |_| true), Err(EditError::Stale));
    let switch = control.stamp().propose(true);
    assert_eq!(control.set_enabled(false), Ok(()));
    assert_eq!(
        control.commit(control.stamp().propose(true), |_| unreachable!()),
        Err(EditError::Disabled)
    );
    assert_eq!(control.set_enabled(true), Ok(()));
    assert_eq!(control.commit(switch, |_| true), Err(EditError::Stale));
    let foreign = Control::new(ids.next_id()?, false)?;
    assert_eq!(
        control.commit(foreign.stamp().propose(true), |_| unreachable!()),
        Err(EditError::ForeignMount)
    );
    assert!(!control.value());
    assert!(Control::new(MountId::SENTINEL, false).is_err());
    Ok(())
}

/// <summary>窮舉負值、末段、單一跨步及完整有號邊界，確保格點值和序號雙向一致。</summary>
#[test]
fn slider_is_bijective_on_ticks() {
    for min in -8..5 {
        for max in min + 1..=17 {
            for step in 1..=29 {
                let base = SliderSpec {
                    label: "量",
                    min,
                    max,
                    step,
                    value: min,
                };
                let end = (max - min + step - 1) / step;
                assert_eq!(base.ticks(), Some((0, end as u32)));
                for index in 0..=end {
                    let value = (min + index * step).min(max);
                    assert_eq!(base.value_at(index as u32), Some(value));
                    assert_eq!(
                        SliderSpec { value, ..base }.ticks(),
                        Some((index as u32, end as u32))
                    );
                }
                assert_eq!(base.value_at((end + 1) as u32), None);
            }
        }
    }
    let extreme = SliderSpec {
        label: "量",
        min: i32::MIN,
        max: i32::MAX,
        step: 1,
        value: 0,
    };
    assert_eq!(extreme.value_at(u32::MAX), Some(i32::MAX));
    assert_eq!(extreme.ticks(), Some((1 << 31, u32::MAX)));
    assert!(SliderSpec { step: 0, ..extreme }.ticks().is_none());
    assert!(
        SliderSpec {
            min: 10,
            max: -10,
            ..extreme
        }
        .ticks()
        .is_none()
    );
}

/// <summary>相同標籤以索引區別，清單重排使舊索引失效。空清單、錯誤標籤與無效選項均無效。</summary>
#[test]
fn reordering_and_duplicate_labels() -> Result<(), BricksError> {
    let mount = IdAllocator::new().next_id()?;
    let spec = SelectSpec {
        mount,
        label: "城市",
        selected_label: Some("西區"),
        placeholder: "",
        open: false,
        disabled: false,
    };
    let menu = spec.bind(&["西區", "西區"], Some(0))?;
    assert!(menu.accepts_index(1) && !menu.accepts_index(0) && !menu.accepts_index(2));
    assert!(spec.bind(&["東區"], Some(0)).is_err());
    assert!(spec.bind(&["西區"], Some(usize::MAX)).is_err());
    assert!(
        !SelectSpec {
            selected_label: None,
            ..spec
        }
        .bind(&[], None)?
        .operable()
    );
    let mut active = Control::new(mount, 0usize)?;
    let queued = active.stamp().propose(1);
    assert_eq!(active.invalidate(), Ok(()));
    assert_eq!(active.commit(queued, |_| true), Err(EditError::Stale));
    let group = RadioGroupSpec {
        mount,
        legend: "選擇",
        options: &["甲", "乙"],
        selected_index: 1,
    };
    assert!(group.accepts_index(0) && !group.accepts_index(1));
    assert!(
        !RadioGroupSpec {
            options: &["", "乙"],
            ..group
        }
        .operable()
    );
    let mut mixed = CheckboxSpec::new(mount, "全選", Checked::Mixed);
    let event = ChoiceSpec::from(mixed)
        .activate()
        .ok_or_else(|| BricksError::invalid("missing"))?;
    assert!(mixed.apply(event) && mixed.checked && !mixed.indeterminate && !mixed.apply(event));
    assert!(
        ChoiceSpec::from(CheckboxSpec {
            label: " ",
            ..mixed
        })
        .activate()
        .is_none()
    );
    Ok(())
}

/// <summary>拒絕不完整或多行提交。診斷不得載入文字內容。</summary>
#[test]
fn text_boundaries_and_privacy() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let field = TextFieldSpec {
        mount: ids.next_id()?,
        field: ids.next_id()?,
        label: "姓名",
        value: "舊",
        placeholder: "",
        max_chars: Some(2),
        disabled: false,
        readonly: false,
        error: None,
    };
    for accepted in ["", "漢字", "🧱文", "e\u{301}"] {
        assert!(field.accepts_text(accepted));
    }
    for rejected in ["舊", "漢字三", "\n", "\r", "\0", "e\u{301}文"] {
        assert!(!field.accepts_text(rejected));
    }
    assert!(
        !TextFieldSpec {
            readonly: true,
            ..field
        }
        .accepts_text("改")
    );
    assert!(
        !TextFieldSpec {
            disabled: true,
            ..field
        }
        .accepts_text("改")
    );
    let control = Control::new(field.mount, "私密內容")?;
    let proposal = control.stamp().propose("機密資料");
    let log = format!("{control:?} {proposal:?}");
    assert!(!log.contains("私密") && !log.contains("機密"));
    Ok(())
}
