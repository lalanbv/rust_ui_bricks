//! 表單部位只在各自的子介面套用樣式。傳出的候選值要由應用核對後提交。
#[cfg(feature = "combobox")]
#[path = "combobox.rs"]
mod combobox;
use super::color;
use bricks_components::{self as spec, style::Styles};
#[cfg(any(
    feature = "select",
    feature = "combobox",
    feature = "text_field",
    feature = "textarea",
    feature = "password"
))]
use bricks_components::{Component, Interaction};
#[cfg(feature = "combobox")]
pub use combobox::{
    ComboboxPalette, combobox, combobox_editor, combobox_editor_with_field, combobox_with_palette,
};
use egui::{Response, Ui};

/// <summary>保留宿主原生的命中、鍵盤及無障礙支援，在局部作用域套用選中底色。</summary>
#[cfg(any(feature = "checkbox", feature = "radio_group", feature = "slider"))]
fn control(ui: &mut Ui, styles: Styles<'_>, selected: bool, disabled: bool) {
    let paint = styles.control(selected, disabled || !ui.is_enabled(), false);
    let palette = styles.scope.palette(styles.appearance.mode);
    let visuals = ui.visuals_mut();
    visuals.selection.bg_fill = color(paint.active_fill);
    visuals.selection.stroke.color = color(palette.on_accent);
    visuals.widgets.inactive.bg_fill = color(paint.track_background);
    visuals.widgets.inactive.bg_stroke.color = color(paint.thumb_border);
    visuals.override_text_color = Some(color(if disabled { palette.sub } else { palette.text }));
    ui.spacing_mut().interact_size.y = f32::from(paint.min_tap_px);
}

/// <summary>混合態的第一次啟動要求全選，原生布林暫存不作為正式值。</summary>
#[cfg(feature = "checkbox")]
pub fn checkbox(
    ui: &mut Ui,
    styles: Styles<'_>,
    input: spec::CheckboxSpec<'_>,
) -> (Response, Option<spec::ChoiceChange>) {
    let response = ui
        .push_id(("bricks.checkbox", input.mount), |ui| {
            control(ui, styles, false, !input.operable());
            let mut checked = input.checked;
            ui.add_enabled(
                input.operable(),
                egui::Checkbox::new(&mut checked, input.label).indeterminate(input.indeterminate),
            )
        })
        .inner;
    let change = if response.clicked() {
        spec::ChoiceSpec::from(input).activate()
    } else {
        None
    };
    (response, change)
}

/// <summary>依群組掛載與索引建立子識別。同名選項不會共用焦點或改到錯誤索引。</summary>
#[cfg(feature = "radio_group")]
pub fn radio_group(
    ui: &mut Ui,
    styles: Styles<'_>,
    input: spec::RadioGroupSpec<'_>,
) -> (Response, Option<usize>) {
    let mut change = None;
    let response = ui
        .push_id(("bricks.radio", input.mount), |ui| {
            let enabled = input.operable();
            control(ui, styles, false, !enabled);
            if !enabled {
                ui.disable();
            }
            ui.vertical(|ui| {
                ui.label(input.legend);
                for (index, label) in input.options.iter().enumerate() {
                    let selected = index == input.selected_index;
                    if ui
                        .push_id(index, |ui| ui.radio(selected, *label))
                        .inner
                        .clicked()
                        && !selected
                    {
                        change = Some(index);
                    }
                }
            });
        })
        .response;
    (response, change)
}

/// <summary>滑桿位置使用整數格點。掛載由宿主指定，以免不同標籤或語言改變焦點識別。</summary>
#[cfg(feature = "slider")]
pub fn slider(
    ui: &mut Ui,
    styles: Styles<'_>,
    mount: bricks_tokens::MountId,
    input: spec::SliderSpec<'_>,
) -> (Response, Option<i32>) {
    ui.push_id(("bricks.slider", mount), |ui| {
        let Some((mut tick, end)) = input.ticks().filter(|_| mount.is_valid()) else {
            return (ui.add_enabled(false, egui::Label::new(input.label)), None);
        };
        control(ui, styles, true, false);
        let response = ui.add(
            egui::Slider::new(&mut tick, 0..=end)
                .text(input.label)
                .custom_formatter(move |t, _| {
                    input
                        .value_at(t.round() as u32)
                        .unwrap_or(input.value)
                        .to_string()
                })
                .custom_parser(move |raw| {
                    let value = raw.parse().ok()?;
                    Some(f64::from(spec::SliderSpec { value, ..input }.ticks()?.0))
                }),
        );
        let value = if response.changed() {
            input.value_at(tick).filter(|&v| v != input.value)
        } else {
            None
        };
        (response, value)
    })
    .inner
}

/// <summary>選單只借用本輪的選項。彈出、反白和取消由原生元件管理。</summary>
#[cfg(feature = "select")]
pub fn select(
    ui: &mut Ui,
    styles: Styles<'_>,
    options: spec::SelectOptions<'_>,
) -> (Response, Option<usize>) {
    let input = options.spec();
    let mut change = None;
    let response = ui
        .push_id(("bricks.select", input.mount), |ui| {
            if !options.operable() {
                ui.disable();
            }
            let paint = input.style(
                styles,
                Interaction {
                    disabled: !ui.is_enabled(),
                    ..Default::default()
                },
            );
            let visuals = ui.visuals_mut();
            visuals.widgets.inactive.weak_bg_fill = color(paint.background);
            visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1_f32, color(paint.border));
            visuals.override_text_color = Some(color(paint.foreground));
            ui.spacing_mut().interact_size.y = f32::from(paint.min_height_px);
            egui::ComboBox::from_id_salt(input.mount)
                .selected_text(input.selected_label.unwrap_or(input.placeholder))
                .show_ui(ui, |ui| {
                    for (index, label) in options.labels().iter().enumerate() {
                        if ui
                            .selectable_label(Some(index) == options.selected(), *label)
                            .clicked()
                            && options.accepts_index(index)
                        {
                            change = Some(index);
                        }
                    }
                })
                .response
        })
        .inner;
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, response.enabled(), input.label)
    });
    (response, change)
}

/// <summary>所有文字欄位共用局部底色、邊線與焦點環，避免影響相鄰元件。</summary>
#[cfg(any(
    feature = "text_field",
    feature = "textarea",
    feature = "password",
    feature = "combobox"
))]
pub(super) fn field_paint(ui: &mut Ui, paint: spec::style::AssembledFieldStyle) {
    let visuals = ui.visuals_mut();
    visuals.extreme_bg_color = color(paint.background);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1_f32, color(paint.border));
    visuals.selection.stroke.color = color(paint.focus_ring.unwrap_or(paint.border));
}

/// <summary>掛載及欄位識別固定。捲動區限制可見列數，游標與捲動位置保留在原生記憶體。</summary>
#[cfg(feature = "textarea")]
pub fn textarea(
    ui: &mut Ui,
    styles: Styles<'_>,
    input: spec::TextareaSpec<'_>,
    draft: &mut String,
) -> Response {
    ui.push_id(("bricks.textarea", input.mount, input.field), |ui| {
        let paint = input.style(
            styles,
            Interaction {
                disabled: !ui.is_enabled(),
                focus_visible: true,
                ..Default::default()
            },
        );
        field_paint(ui, paint);
        let label = ui.label(input.label);
        let rows = input.rows.max(1);
        let height = ui.text_style_height(&egui::TextStyle::Body) * f32::from(rows) + 8.;
        egui::ScrollArea::vertical()
            .id_salt(("editor", input.field))
            .max_height(height.max(f32::from(paint.min_height_px)))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_enabled(
                    input.editable(),
                    egui::TextEdit::multiline(draft)
                        .id_salt(input.mount)
                        .desired_width(f32::INFINITY)
                        .desired_rows(usize::from(rows))
                        .text_color(color(paint.foreground)),
                )
                .labelled_by(label.id)
            })
            .inner
    })
    .inner
}

/// <summary>桌面套件與輕量控制項共用視窗狀態。失焦後同一回合的點擊不得再次顯示。</summary>
#[cfg(feature = "password")]
pub fn password_can_reveal(ui: &Ui) -> bool {
    // 同一更新回合可能同時收到失焦與復焦，不能只看回合結束的狀態。
    ui.is_enabled()
        && ui.input(|i| i.focused && !i.raw.events.contains(&egui::Event::WindowFocused(false)))
}

/// <summary>由應用保存顯示旗標，視窗失焦時原地清除。停用父容器也會撤銷顯示。</summary>
#[cfg(feature = "password")]
pub fn password(
    ui: &mut Ui,
    styles: Styles<'_>,
    input: &mut spec::PasswordSpec<'_>,
    draft: &mut spec::PasswordText<String>,
) -> Response {
    input.protect(password_can_reveal(ui));
    ui.push_id(("bricks.password", input.mount, input.field), |ui| {
        let paint = input.style(
            styles,
            Interaction {
                disabled: !ui.is_enabled(),
                focus_visible: true,
                ..Default::default()
            },
        );
        field_paint(ui, paint);
        let label = ui.label(input.label);
        ui.add_enabled(
            input.editable(),
            egui::TextEdit::singleline(draft.expose_mut())
                .password(!input.revealed)
                .id_salt(input.mount)
                .text_color(color(paint.foreground)),
        )
        .labelled_by(label.id)
    })
    .inner
}

/// <summary>借用宿主持續保存的草稿，換色不會覆寫組字。單行提交時再檢查正式值規則。</summary>
#[cfg(feature = "text_field")]
pub fn text_field(
    ui: &mut Ui,
    styles: Styles<'_>,
    input: spec::TextFieldSpec<'_>,
    draft: &mut String,
) -> Response {
    ui.push_id(("bricks.field", input.mount, input.field), |ui| {
        let paint = input.style(
            styles,
            Interaction {
                disabled: !ui.is_enabled(),
                focus_visible: true,
                ..Default::default()
            },
        );
        field_paint(ui, paint);
        let label = ui.label(input.label);
        let response = ui
            .add_enabled(
                input.editable(),
                egui::TextEdit::singleline(draft)
                    .id_salt(input.mount)
                    .hint_text(input.placeholder)
                    .text_color(color(paint.foreground)),
            )
            .labelled_by(label.id);
        if let Some(error) = input.error {
            ui.colored_label(color(paint.border), error);
        }
        response
    })
    .inner
}
