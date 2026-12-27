//! 同一組規格支援兩種框架。混合、重名、末段不足一步和多位元組文字均有明確驗收值。
use super::{
    Styles,
    bricks::{
        CheckboxSpec, Checked, Control, EditError, PasswordSpec, PasswordText, RadioGroupSpec,
        SelectOptions, SelectSpec, SliderSpec, TextFieldSpec, TextareaSpec,
        tokens::{IdAllocator, MountId},
    },
};

#[derive(Clone, Copy)]
pub(super) struct Form {
    pub check: CheckboxSpec<'static>,
    pub radio: RadioGroupSpec<'static>,
    pub select: SelectOptions<'static>,
    pub slider: SliderSpec<'static>,
    pub slider_mount: MountId,
    pub field: TextFieldSpec<'static>,
    pub notes: TextareaSpec<'static>,
    pub password: PasswordSpec<'static>,
}

/// <summary>先用受控值模擬一次交付、回填和重播，隨後將原始規格交給各框架。</summary>
pub(super) fn check(
    _styles: Styles<'_>,
    ids: &mut IdAllocator,
) -> Result<(), Box<dyn std::error::Error>> {
    let form = Form {
        check: CheckboxSpec::new(ids.next_id()?, "Select all", Checked::Mixed),
        radio: RadioGroupSpec {
            mount: ids.next_id()?,
            legend: "Mode",
            options: &["Safe", "Fast"],
            selected_index: 0,
        },
        select: SelectSpec {
            mount: ids.next_id()?,
            label: "Region",
            selected_label: Some("West"),
            placeholder: "Choose",
            open: false,
            disabled: false,
        }
        .bind(&["West", "West"], Some(0))?,
        slider: SliderSpec {
            label: "Size",
            min: 0,
            max: 10,
            step: 3,
            value: 0,
        },
        slider_mount: ids.next_id()?,
        notes: TextareaSpec {
            mount: ids.next_id()?,
            field: ids.next_id()?,
            label: "Notes",
            value: "",
            rows: 3,
            max_chars: Some(6),
            disabled: false,
        },
        password: PasswordSpec {
            mount: ids.next_id()?,
            field: ids.next_id()?,
            label: "Password",
            value: "test-only-713",
            revealed: false,
            disabled: false,
        },
        field: TextFieldSpec {
            mount: ids.next_id()?,
            field: ids.next_id()?,
            label: "Name",
            value: "",
            placeholder: "Name",
            error: None,
            max_chars: Some(4),
            readonly: false,
            disabled: false,
        },
    };
    assert!(
        form.check.operable()
            && form.radio.accepts_index(1)
            && form.select.accepts_index(1)
            && form.field.accepts_text("繁體")
    );
    let mut size = Control::new(form.slider_mount, form.slider.value)?;
    let pending = size.stamp().propose(10);
    assert_eq!(
        size.commit(pending, |v| form.slider.accepts_value(*v)),
        Ok(())
    );
    assert_eq!(size.replace(0), Ok(()));
    assert_eq!(size.commit(pending, |_| true), Err(EditError::Stale));
    assert!(form.notes.accepts_text("備註\n兩行"));
    assert!(!form.notes.accepts_text("備註\n超出字數"));
    let draft = PasswordText::new(form.password.value);
    assert!(!format!("{:?} {draft:?}", form.password).contains(form.password.value));
    #[cfg(feature = "egui")]
    super::immediate::check_form(_styles, form)?;
    #[cfg(feature = "egui")]
    super::immediate::check_editors(_styles, form)?;
    #[cfg(feature = "iced")]
    super::messages::check_form(_styles, form);
    #[cfg(feature = "iced")]
    super::messages::check_editors(_styles, form);
    super::search::check(_styles, ids)?;
    super::otp::check(_styles, ids)?;
    super::calendar::check(_styles, ids)?;
    super::adjust::check(_styles, ids)?;
    super::scale::check(_styles, ids)?;
    println!("表單十五項及舊版拒收通過");
    Ok(())
}
