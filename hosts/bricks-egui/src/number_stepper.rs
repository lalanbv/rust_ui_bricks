//! 增減按鈕與可鍵入、拖曳的數字框共用同一份受控規格。
use super::BricksUi;
use bricks_components::{NumberChange, NumberStep, NumberStepperSpec};
use egui::{Button, DragValue, Response, Ui};

impl BricksUi<'_> {
    /// <summary>保留原生數值編輯器的選取、上下鍵和無障礙語義。同一回合最多交付一次有效變更。</summary>
    pub fn number_stepper(
        &self,
        ui: &mut Ui,
        spec: NumberStepperSpec<'_>,
    ) -> (Response, Option<NumberChange>) {
        ui.push_id(self.namespace.with(("number", spec.mount)), |ui| {
            ui.horizontal_wrapped(|ui| {
                if !spec.operable() {
                    ui.disable();
                }
                let label = ui.label(spec.label);
                let minus = spec.change(NumberStep::Decrement);
                let plus = spec.change(NumberStep::Increment);
                let dec = ui.add_enabled(
                    minus.is_some(),
                    Button::new("−").min_size(egui::vec2(34., 32.)),
                );
                ui.ctx()
                    .accesskit_node_builder(dec.id, |n| n.set_label(format!("減少{}", spec.label)));
                let mut value = spec.value;
                let editor = ui
                    .add_sized(
                        [54., 32.],
                        DragValue::new(&mut value)
                            .range(spec.min..=spec.max)
                            .speed(spec.step)
                            .fixed_decimals(0),
                    )
                    .labelled_by(label.id);
                ui.ctx().accesskit_node_builder(editor.id, |n| {
                    n.set_label(spec.label);
                    n.set_min_numeric_value(f64::from(spec.min));
                    n.set_max_numeric_value(f64::from(spec.max));
                    n.set_numeric_value(f64::from(spec.value));
                    n.set_numeric_value_step(f64::from(spec.step));
                });
                let inc = ui.add_enabled(
                    plus.is_some(),
                    Button::new("＋").min_size(egui::vec2(34., 32.)),
                );
                ui.ctx()
                    .accesskit_node_builder(inc.id, |n| n.set_label(format!("增加{}", spec.label)));
                let change = if !ui.is_enabled() {
                    None
                } else if dec.clicked() {
                    minus
                } else if inc.clicked() {
                    plus
                } else if editor.changed() {
                    spec.change(NumberStep::Set(value))
                } else {
                    None
                };
                (editor, change)
            })
            .inner
        })
        .inner
    }
}
