//! 將正式值投影成原生欄位。回呼只交付候選值，應用保留最後決定權。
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
pub use combobox::combobox;
use iced::{Theme, widget};

/// <summary>混合態以附加文字明示，點擊目標由共用選擇規則決定。</summary>
#[cfg(feature = "checkbox")]
pub fn checkbox<'a, Message: 'a>(
    styles: Styles<'_>,
    input: spec::CheckboxSpec<'a>,
    send: impl Fn(spec::ChoiceChange) -> Message + 'a,
) -> widget::Checkbox<'a, Message> {
    let choice = spec::ChoiceSpec::from(input);
    let paint = styles.control(choice.checked(), choice.disabled, false);
    let pal = styles.scope.palette(styles.appearance.mode);
    let ink = color(if choice.disabled { pal.sub } else { pal.text });
    let mark = color(pal.on_accent);
    let checkbox = widget::checkbox(choice.checked());
    let checkbox = if input.indeterminate {
        checkbox.label(format!("− {}（部分選取）", input.label))
    } else {
        checkbox.label(input.label)
    };
    checkbox
        .on_toggle_maybe(choice.activate().map(move |change| move |_| send(change)))
        .style(move |theme: &Theme, status| {
            let mut style = widget::checkbox::primary(theme, status);
            style.background = color(paint.track_background).into();
            style.border.color = color(paint.thumb_border);
            style.icon_color = mark;
            style.text_color = Some(ink);
            style
        })
}

/// <summary>同名選項透過索引區分。無效群組降為靜態標題，不會送出任意索引。</summary>
#[cfg(feature = "radio_group")]
pub fn radio_group<'a, Message: Clone + 'a>(
    styles: Styles<'_>,
    input: spec::RadioGroupSpec<'a>,
    send: impl Fn(usize) -> Message + 'a,
) -> iced::Element<'a, Message> {
    let pal = styles.scope.palette(styles.appearance.mode);
    let mut column = widget::Column::new()
        .spacing(6)
        .push(widget::text(input.legend).color(color(pal.text)));
    if input.operable() {
        for (index, label) in input.options.iter().enumerate() {
            let paint = styles.control(index == input.selected_index, false, false);
            let ink = color(pal.text);
            column = column.push(
                widget::radio(*label, index, Some(input.selected_index), &send).style(
                    move |theme: &Theme, status| {
                        let mut style = widget::radio::default(theme, status);
                        style.background = color(paint.thumb_background).into();
                        style.dot_color = color(paint.active_fill);
                        style.border_color = color(paint.thumb_border);
                        style.text_color = Some(ink);
                        style
                    },
                ),
            );
        }
    }
    column.into()
}

/// <summary>從離散序號還原精確值。無效範圍只顯示標籤，避免宿主收到逆序或零長度範圍。</summary>
#[cfg(feature = "slider")]
pub fn slider<'a, Message: Clone + 'a>(
    styles: Styles<'_>,
    input: spec::SliderSpec<'a>,
    send: impl Fn(i32) -> Message + 'a,
) -> iced::Element<'a, Message> {
    let Some((tick, end)) = input.ticks() else {
        return widget::text(input.label).into();
    };
    let paint = styles.control(false, false, false);
    let bar = widget::slider(0..=end, tick, move |position| {
        send(input.value_at(position).unwrap_or(input.value))
    })
    .style(move |theme: &Theme, status| {
        let mut style = widget::slider::default(theme, status);
        style.rail.backgrounds = (
            color(paint.active_fill).into(),
            color(paint.track_background).into(),
        );
        style.handle.background = color(paint.active_fill).into();
        style
    });
    widget::row![
        widget::text(input.label),
        bar,
        widget::text(input.value.to_string())
    ]
    .spacing(8)
    .into()
}

/// <summary>透過索引區別同名項目。借用標籤，只在宿主原生清單建立顯示物件。</summary>
#[cfg(feature = "select")]
#[derive(Clone, Copy, PartialEq, Eq)]
struct MenuItem<'a>(usize, &'a str);

#[cfg(feature = "select")]
impl core::fmt::Display for MenuItem<'_> {
    /// <summary>介面上僅呈現標籤，索引只用於交付。</summary>
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.1)
    }
}

/// <summary>原生選單持有彈出狀態，沒有選項時保留可讀提示。</summary>
#[cfg(feature = "select")]
pub fn select<'a, Message: Clone + 'a>(
    styles: Styles<'_>,
    options: spec::SelectOptions<'a>,
    send: impl Fn(usize) -> Message + 'a,
) -> iced::Element<'a, Message> {
    let input = options.spec();
    let paint = input.style(
        styles,
        Interaction {
            disabled: !options.operable(),
            ..Default::default()
        },
    );
    if !options.operable() {
        return widget::text(input.selected_label.unwrap_or(input.placeholder))
            .color(color(paint.foreground))
            .into();
    }
    let labels: Vec<_> = options
        .labels()
        .iter()
        .enumerate()
        .map(|(i, &text)| MenuItem(i, text))
        .collect();
    let selected = options.selected().and_then(|i| labels.get(i)).copied();
    widget::pick_list(labels, selected, move |item| send(item.0))
        .placeholder(input.placeholder)
        .style(move |theme: &Theme, status| {
            let mut style = widget::pick_list::default(theme, status);
            style.background = color(paint.background).into();
            style.text_color = color(paint.foreground);
            style.border.color = color(paint.border);
            style.border.radius = f32::from(paint.radius_px).into();
            style
        })
        .into()
}

/// <summary>應用持有 Content 並執行編輯動作，重建檢視不會覆寫草稿、選取範圍或捲動位置。</summary>
#[cfg(feature = "textarea")]
pub fn textarea<'a, Message: Clone + 'a>(
    styles: Styles<'_>,
    input: spec::TextareaSpec<'a>,
    draft: &'a widget::text_editor::Content,
    send: impl Fn(widget::text_editor::Action) -> Message + 'a,
) -> widget::TextEditor<'a, iced::advanced::text::highlighter::PlainText, Message> {
    let paint = input.style(
        styles,
        Interaction {
            focus_visible: true,
            ..Default::default()
        },
    );
    let editor = widget::text_editor(draft)
        .id(format!(
            "bricks.textarea.{:?}.{:?}",
            input.mount, input.field
        ))
        .height((f32::from(input.rows) * 20. + 12.).max(f32::from(paint.min_height_px)))
        .style(move |theme: &Theme, status| {
            let mut style = widget::text_editor::default(theme, status);
            style.background = color(paint.background).into();
            style.value = color(paint.foreground);
            style.border.color = color(
                if matches!(status, widget::text_editor::Status::Focused { .. }) {
                    paint.focus_ring.unwrap_or(paint.border)
                } else {
                    paint.border
                },
            );
            style.border.radius = f32::from(paint.radius_px).into();
            style
        });
    if input.editable() {
        editor.on_action(send)
    } else {
        editor
    }
}

/// <summary>在所屬視窗的事件分支呼叫。失焦或關閉會遮蔽原文，復焦不恢復顯示。</summary>
#[cfg(feature = "password")]
pub fn password_window(input: &mut spec::PasswordSpec<'_>, event: &iced::window::Event) {
    use iced::window::Event;
    input.protect(!matches!(
        event,
        Event::Unfocused | Event::Closed | Event::CloseRequested
    ));
}

/// <summary>以原生遮蔽模式顯示草稿。宿主訊息保留遮蔽診斷的文字包裝，視窗事件交給 password_window。</summary>
#[cfg(feature = "password")]
pub fn password<'a, Message: Clone + 'a>(
    styles: Styles<'_>,
    input: spec::PasswordSpec<'a>,
    draft: &spec::PasswordText<String>,
    send: impl Fn(spec::PasswordText<String>) -> Message + 'a,
) -> widget::TextInput<'a, Message> {
    let paint = input.style(
        styles,
        Interaction {
            focus_visible: true,
            ..Default::default()
        },
    );
    widget::text_input(input.label, draft.expose())
        .id(format!(
            "bricks.password.{:?}.{:?}",
            input.mount, input.field
        ))
        .secure(!input.revealed || !input.editable())
        .on_input_maybe(
            input
                .editable()
                .then_some(move |value| send(spec::PasswordText::new(value))),
        )
        .style(input_style(paint))
}

/// <summary>編輯器傳出草稿。由應用在提交邊界檢查長度，唯讀與停用時不安裝回呼。</summary>
#[cfg(feature = "text_field")]
pub fn text_field<'a, Message: Clone + 'a>(
    styles: Styles<'_>,
    input: spec::TextFieldSpec<'a>,
    draft: &str,
    send: impl Fn(String) -> Message + 'a,
) -> widget::TextInput<'a, Message> {
    let paint = input.style(
        styles,
        Interaction {
            focus_visible: true,
            ..Default::default()
        },
    );
    widget::text_input(input.placeholder, draft)
        .id(format!("bricks.field.{:?}.{:?}", input.mount, input.field))
        .on_input_maybe(input.editable().then_some(send))
        .style(input_style(paint))
}

/// <summary>單行與密碼欄位共用邊框、錯誤和焦點狀態。</summary>
#[cfg(any(feature = "text_field", feature = "password", feature = "combobox"))]
pub(super) fn input_style(
    paint: spec::style::AssembledFieldStyle,
) -> impl Fn(&Theme, widget::text_input::Status) -> widget::text_input::Style {
    move |theme: &Theme, status| {
        let mut style = widget::text_input::default(theme, status);
        style.background = color(paint.background).into();
        style.value = color(paint.foreground);
        style.border.color = color(
            if matches!(status, widget::text_input::Status::Focused { .. })
                && paint.error_inner_border.is_none()
            {
                paint.focus_ring.unwrap_or(paint.border)
            } else {
                paint.border
            },
        );
        style.border.radius = f32::from(paint.radius_px).into();
        style
    }
}
