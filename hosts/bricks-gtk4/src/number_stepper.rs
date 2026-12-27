//! 原生整數輸入。先指定取值範圍與初始值，完成後才連接變更訊號。
use bricks_components::{NumberChange, NumberStep, NumberStepperSpec};
use gtk4::{SpinButton, prelude::*};

/// <summary> GTK 以雙精度保存數值，可精確表示所有有號 32 位整數。無效規格不交給原生範圍建構式。</summary>
pub fn number_stepper(
    spec: NumberStepperSpec<'_>,
    send: impl Fn(NumberChange) + 'static,
) -> SpinButton {
    let range = if spec.operable() {
        (spec.min, spec.max, spec.step)
    } else {
        (spec.value, spec.value, 1)
    };
    let spin = SpinButton::with_range(f64::from(range.0), f64::from(range.1), f64::from(range.2));
    spin.set_numeric(true);
    spin.set_update_policy(gtk4::SpinButtonUpdatePolicy::IfValid);
    spin.set_snap_to_ticks(true);
    spin.set_wrap(false);
    spin.set_value(f64::from(spec.value));
    spin.set_sensitive(spec.operable());
    // 由可見的標籤以 set_mnemonic_widget 指向數字框，兼容未啟用 4.10 擴充的建置。
    spin.set_tooltip_text(Some(spec.label));
    let label = spec.label.to_owned();
    spin.connect_value_changed(move |value| {
        let spec = NumberStepperSpec {
            label: &label,
            ..spec
        };
        if let Some(change) = spec.change(NumberStep::Set(value.value_as_int())) {
            send(change);
        }
    });
    spin
}
