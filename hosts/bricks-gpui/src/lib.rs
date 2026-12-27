//! GPUI 元件。欄位實體獨立於每幀建立的元素，合成中的文字不寫入應用草稿。
mod number_stepper;
pub use number_stepper::number_stepper;
mod tooltip;
use bricks_adapters::gpui::{GpuiAdapter, TextShapeRoute};
use bricks_components::ButtonSpec;
use bricks_resolve::{AssembledFieldStyle, PublishedTheme, StyleQuery};
use bricks_tokens::Color;
use gpui::{
    App, Bounds, Context, ElementInputHandler, EntityInputHandler, FocusHandle, MouseButton,
    Pixels, Point, ShapedLine, TextRun, UTF16Selection, Window, canvas, div, fill, point,
    prelude::*, px, rgba,
};
use std::ops::Range;
pub use tooltip::{TooltipHandle, tooltip};
use unicode_segmentation::UnicodeSegmentation;

/// <summary>按 RGBA 位元組順序轉為宿主色。</summary>
pub fn color(c: Color) -> gpui::Rgba {
    rgba(u32::from_be_bytes([c.r, c.g, c.b, c.a]))
}

/// <summary>只為可用掛載綁定指標回呼，動作交給視窗的共同仲裁入口。</summary>
pub fn button(
    theme: &PublishedTheme,
    spec: ButtonSpec<'_>,
    click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    focused_button(theme, spec, false, click)
}

/// <summary>使用鍵盤導覽時顯示目前掛載的焦點框。</summary>
pub fn focused_button(
    theme: &PublishedTheme,
    spec: ButtonSpec<'_>,
    focused: bool,
    click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    button_shape(theme, spec, focused, false, click)
}

/// <summary>篩選按鈕與其他按鈕共用樣式查詢及焦點框，提供可辨識的膠囊輪廓。</summary>
pub fn filter_chip(
    theme: &PublishedTheme,
    spec: ButtonSpec<'_>,
    focused: bool,
    click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    button_shape(theme, spec, focused, true, click)
}

/// <summary>變體和互動狀態只來自同一個發布，停用時不安裝點擊事件。</summary>
fn button_shape(
    theme: &PublishedTheme,
    spec: ButtonSpec<'_>,
    focused: bool,
    pill: bool,
    click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let query = StyleQuery {
        focus_visible: focused,
        scope: spec.scope,
        disabled: spec.disabled,
        busy: spec.busy,
        ..StyleQuery::button(spec.variant)
    };
    let style = theme.query_button(query);
    let hover = theme.query_button(StyleQuery {
        hovered: true,
        ..query
    });
    div()
        .id(("bricks-action", spec.mount.raw()))
        .px_3()
        .py_2()
        .min_h(px(style.min_height_px as f32))
        .rounded(px(if pill { 20. } else { style.radius_px as f32 }))
        .bg(color(style.background))
        .text_color(color(style.foreground))
        .border_1()
        .border_color(color(
            style
                .focus_ring
                .or(style.border)
                .unwrap_or(style.background),
        ))
        .when(!spec.disabled && !spec.busy, |b| {
            b.cursor_pointer()
                .hover(move |h| {
                    h.bg(color(hover.background))
                        .text_color(color(hover.foreground))
                })
                .on_click(click)
        })
        .child(spec.label.to_owned())
}

/// <summary>輸入事件，只有正式文字變動才交付應用。</summary>
pub struct Edit(pub String);

/// <summary>將宿主 UTF-16 位置夾回合法的 UTF-8 邊界。代理對內部位置落在該字之前。</summary>
fn byte_at(text: &str, offset: usize) -> usize {
    let mut units = 0;
    for (index, ch) in text.char_indices() {
        units += ch.len_utf16();
        if units > offset {
            return index;
        }
    }
    text.len()
}

/// <summary>原生單行編輯器，使用位元組索引保存選取，跨輸入法邊界才轉換。</summary>
pub struct Editor {
    value: String,
    selected: Range<usize>,
    marked: Option<Range<usize>>,
    focus: FocusHandle,
    layout: Option<(Bounds<Pixels>, ShapedLine)>,
    pub style: AssembledFieldStyle,
}

impl gpui::EventEmitter<Edit> for Editor {}

impl Editor {
    /// <summary>從已確認的文字初始化本機編輯狀態。</summary>
    pub fn new(value: &str, style: AssembledFieldStyle, cx: &mut Context<Self>) -> Self {
        let mut editor = Self {
            value: String::new(),
            selected: 0..0,
            marked: None,
            focus: cx.focus_handle(),
            layout: None,
            style,
        };
        editor.reset(value);
        editor
    }

    /// <summary>讓父容器將鍵盤焦點移交持久化的編輯器。</summary>
    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// <summary>只在明確放棄草稿時回填，換色不呼叫此方法。</summary>
    pub fn reset(&mut self, value: &str) {
        self.value = value.replace(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'], " ");
        self.selected = self.value.len()..self.value.len();
        self.marked = None;
        self.layout = None;
    }

    /// <summary>組字期間停用提交。</summary>
    pub fn composing(&self) -> bool {
        self.marked.is_some()
    }

    /// <summary>位元組區間夾回遞增順序。</summary>
    fn bytes(&self, r: Range<usize>) -> Range<usize> {
        byte_at(&self.value, r.start)..byte_at(&self.value, r.end.max(r.start))
    }

    /// <summary>回報宿主使用的 UTF-16 座標。</summary>
    fn units(&self, r: &Range<usize>) -> Range<usize> {
        self.value[..r.start].encode_utf16().count()..self.value[..r.end].encode_utf16().count()
    }

    /// <summary>拒絕多行輸入及超長貼上。只有正式確認才發出編輯。</summary>
    fn replace(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        preedit: bool,
        cursor: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = range
            .map(|r| self.bytes(r))
            .or(self.marked.clone())
            .unwrap_or(self.selected.clone());
        if !matches!(
            GpuiAdapter::route_text_shaping(text, true),
            Ok(TextShapeRoute::SingleLine)
        ) || self.value.len() - target.len() + text.len() > 4096
        {
            return;
        }
        let start = target.start;
        self.value.replace_range(target, text);
        let end = start + text.len();
        self.selected = cursor.map_or(end..end, |r| {
            start + byte_at(text, r.start)..start + byte_at(text, r.end.max(r.start))
        });
        self.marked = (preedit && !text.is_empty()).then_some(start..end);
        self.layout = None;
        if !preedit {
            cx.emit(Edit(self.value.clone()));
        }
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    /// <summary>移動與退格都以完整字素為單位，組字期間保留系統鍵盤處理。</summary>
    fn key(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.composing() {
            return;
        }
        let at = self.selected.start;
        let prev = self.value[..at]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i);
        let next = self.value[at..]
            .graphemes(true)
            .next()
            .map_or(at, |g| at + g.len());
        let mods = event.keystroke.modifiers;
        match event.keystroke.key.as_str() {
            "a" if mods.platform || mods.control => {
                self.selected = 0..self.value.len();
            }
            "c" | "x" if mods.platform || mods.control => {
                if !self.selected.is_empty() {
                    let value = self.value[self.selected.clone()].to_owned();
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                    if event.keystroke.key == "x" {
                        self.replace(None, "", false, None, window, cx);
                    }
                }
            }
            "v" if mods.platform || mods.control => {
                if let Some(value) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.replace(None, &value, false, None, window, cx);
                }
            }
            "left" => {
                let left = if self.selected.is_empty() { prev } else { at };
                self.selected = left..left;
            }
            "right" => {
                let end = self.selected.end.max(next);
                self.selected = end..end;
            }
            // 空輸入交還上層處理命令子頁返回，不傳送無效的文字編輯。
            "backspace" if self.value.is_empty() => {
                return;
            }
            "backspace" | "delete" => {
                if self.selected.is_empty() {
                    self.selected = if event.keystroke.key == "backspace" {
                        prev..at
                    } else {
                        at..next
                    };
                }
                self.replace(None, "", false, None, window, cx);
            }
            _ => {
                return;
            }
        }
        window.notify_text_selection_changed(&self.focus);
        cx.stop_propagation();
        cx.notify();
    }
}

impl EntityInputHandler for Editor {
    /// <summary>回傳文字及實際讀取範圍。</summary>
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.bytes(r);
        *actual = Some(self.units(&range));
        Some(self.value[range].to_owned())
    }
    /// <summary>讀取目前選取。</summary>
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.units(&self.selected),
            reversed: false,
        })
    }
    /// <summary>接收輸入法選取。</summary>
    fn set_selected_text_range(&mut self, r: Range<usize>, w: &mut Window, cx: &mut Context<Self>) {
        self.selected = self.bytes(r);
        w.notify_text_selection_changed(&self.focus);
        cx.notify();
    }
    /// <summary>讀取 UTF-16 長度。</summary>
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.value.encode_utf16().count())
    }
    /// <summary>讀取合成區間。</summary>
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| self.units(r))
    }
    /// <summary>合成結束時同步正式值。</summary>
    fn unmark_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.marked.take().is_some() {
            cx.emit(Edit(self.value.clone()));
        }
        w.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    /// <summary>提交正式輸入。</summary>
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(r, s, false, None, w, cx);
    }
    /// <summary>更新預編輯文字與相對選取。</summary>
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        selection: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(r, s, true, selection, w, cx);
    }
    /// <summary>將候選窗定位在最近一次文字量測座標。</summary>
    fn bounds_for_range(
        &mut self,
        r: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (b, line) = self.layout.as_ref()?;
        let span = self.bytes(r);
        Some(Bounds::from_corners(
            point(b.left() + line.x_for_index(span.start), b.top()),
            point(b.left() + line.x_for_index(span.end), b.bottom()),
        ))
    }
    /// <summary>取得選取的單行邊界。</summary>
    fn selection_bounds_for_range(
        &mut self,
        r: Range<usize>,
        b: Bounds<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(r, b, w, cx).into_iter().collect()
    }
    /// <summary>點擊座標轉為字元位置。</summary>
    fn character_index_for_point(
        &mut self,
        p: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let (b, line) = self.layout.as_ref()?;
        let i = line.closest_index_for_x(p.x - b.left());
        Some(self.value.get(..i)?.encode_utf16().count())
    }
}

impl Render for Editor {
    /// <summary>每輪重新塑形，保留編輯器實體並把輸入法掛到實際繪製區。</summary>
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let focus = self.focus.clone();
        let text = self.value.clone();
        let selected = self.selected.clone();
        let f = self.style;
        let border = if focus.is_focused(window) {
            f.focus_ring.unwrap_or(f.border)
        } else {
            f.border
        };
        div()
            .track_focus(&focus)
            .flex_shrink_0()
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseDownEvent, w, cx| {
                    this.focus.focus(w, cx);
                    if let Some(index) = this.character_index_for_point(event.position, w, cx) {
                        this.set_selected_text_range(index..index, w, cx);
                    }
                }),
            )
            .bg(color(f.background))
            .text_color(color(f.foreground))
            .border_1()
            .border_color(color(border))
            .rounded(px(f.radius_px as f32))
            .p_2()
            .overflow_hidden()
            .w_full()
            .child(
                canvas(
                    move |_, w, _| {
                        let style = w.text_style();
                        let run = TextRun {
                            len: text.len(),
                            font: style.font(),
                            color: style.color,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        w.text_system()
                            .shape_line(text.into(), px(16.), &[run], None)
                    },
                    move |mut bounds, line, w, cx| {
                        w.handle_input(
                            &focus,
                            ElementInputHandler::new(bounds, entity.clone()),
                            cx,
                        );
                        let end = line.x_for_index(selected.end);
                        bounds.origin.x -= (end - bounds.size.width + px(2.)).max(px(0.));
                        if focus.is_focused(w) {
                            let left = bounds.left() + line.x_for_index(selected.start);
                            let right = bounds.left() + end + px(1.);
                            w.paint_quad(fill(
                                Bounds::from_corners(
                                    point(left, bounds.top()),
                                    point(right, bounds.bottom()),
                                ),
                                rgba(0x4785ed90),
                            ));
                        }
                        if line
                            .paint(
                                bounds.origin,
                                w.line_height(),
                                gpui::TextAlign::Left,
                                None,
                                w,
                                cx,
                            )
                            .is_ok()
                        {
                            entity.update(cx, |editor, _| {
                                editor.layout = Some((bounds, line));
                            });
                        }
                    },
                )
                .w_full()
                .h(px(24.)),
            )
    }
}

/// <summary>持久視窗的受控選擇。勾號、橫線、單選圓點和開關位置提供不依賴顏色的辨識。</summary>
pub fn choice(
    theme: &PublishedTheme,
    spec: bricks_components::ChoiceSpec<'_>,
    focused: bool,
    click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    use bricks_components::{Checked, ChoiceKind};
    let surface = theme.query_surface(None);
    let control = theme.query_control(None, spec.checked(), spec.disabled, focused);
    let selected = spec.state != Checked::Off;
    let foreground = if spec.disabled {
        surface.subtext
    } else {
        surface.text
    };
    let edge = if selected {
        control.active_fill
    } else {
        surface.subtext
    };
    let track = div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .h(px(20.))
        .w(px(20.))
        .border_1()
        .border_color(color(edge))
        .justify_center();
    let mark = match spec.kind {
        ChoiceKind::Switch => track
            .w(px(36.))
            .rounded(px(10.))
            .px(px(3.))
            .when(selected, |d| d.justify_end().bg(color(edge)))
            .when(!selected, |d| d.justify_start())
            .child(div().size(px(14.)).rounded(px(7.)).bg(color(if selected {
                surface.surface_background
            } else {
                edge
            }))),
        ChoiceKind::Checkbox => {
            track
                .rounded(px(4.))
                .text_color(color(foreground))
                .child(match spec.state {
                    Checked::Off => "",
                    Checked::On => "✓",
                    Checked::Mixed => "−",
                })
        }
        ChoiceKind::Radio { .. } => track.rounded(px(10.)).when(selected, |d| {
            d.child(div().size(px(10.)).rounded(px(5.)).bg(color(edge)))
        }),
    };
    div()
        .id(("bricks-choice", spec.mount.raw()))
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_2()
        .min_h(px(36.))
        .rounded_md()
        .border_1()
        .border_color(color(if focused {
            control.active_fill
        } else {
            surface.surface_background
        }))
        .text_color(color(foreground))
        .child(mark)
        .child(spec.label.to_owned())
        .when(spec.activate().is_some(), |d| {
            d.cursor_pointer().on_click(click)
        })
}

/// <summary>以當前發布的語義色繪製頁內進度，比例用父容器相對寬度表示，零筆時移除進度條。</summary>
pub fn record_summary(
    tokens: &bricks_adapters::UniversalFrameTokens,
    summary: bricks_components::RecordSummary,
) -> impl IntoElement {
    let badge = tokens.badge(summary.badge.tone);
    let mut block = div().flex().flex_col().gap_2().flex_shrink_0().child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                div()
                    .rounded(px(10.))
                    .px_2()
                    .py_1()
                    .bg(color(badge.background))
                    .text_color(color(badge.foreground))
                    .child(summary.badge_text()),
            )
            .child(summary.page_text()),
    );
    if let Some(p) = summary.progress {
        let bar = tokens.badge(p.tone);
        block = block.child(
            div()
                .w_full()
                .h(px(7.))
                .rounded(px(4.))
                .bg(color(bar.background))
                .child(
                    div()
                        .h_full()
                        .rounded(px(4.))
                        .bg(color(bar.foreground))
                        .w(gpui::relative(f32::from(p.percent) / 100.)),
                ),
        );
    }
    if let Some(empty) = summary.empty {
        block = block
            .child(div().text_lg().child(empty.title))
            .child(empty.description);
    }
    block
}

/// <summary>顯示單一指標與比較基準，文字與背景均使用目前發布的語義色。</summary>
pub fn stat_card(
    tokens: &bricks_adapters::UniversalFrameTokens,
    spec: bricks_components::StatCardSpec<'_>,
) -> gpui::Div {
    let t = tokens.badge(spec.tone);
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .w(px(154.))
        .rounded(px(10.))
        .bg(color(t.background))
        .text_color(color(t.foreground))
        .child(spec.label.to_owned())
        .child(div().text_xl().child(spec.value.to_owned()))
        .child(div().text_sm().child(spec.trend.to_owned()))
}

/// <summary>條件外的選取警示獨立呈現，面板收合仍然可讀。</summary>
pub fn filter_details(
    tokens: &bricks_adapters::UniversalFrameTokens,
    counts: bricks_components::RecordScope,
    expanded: bool,
) -> gpui::Div {
    let mut block = div().flex().flex_col().gap_2().flex_shrink_0();
    if expanded {
        let mut line = div().flex().flex_wrap().gap_2();
        for card in counts.cards() {
            line = line.child(stat_card(tokens, card.spec()));
        }
        block = block.child(line);
    }
    if let Some(warning) = counts.warning() {
        let t = tokens.badge(warning.tone);
        block = block.child(
            div()
                .flex()
                .flex_col()
                .p_2()
                .rounded(px(8.))
                .bg(color(t.background))
                .text_color(color(t.foreground))
                .child(counts.warning_title(warning.title))
                .child(div().text_sm().child(warning.body)),
        );
    }
    block
}

#[cfg(test)]
mod tests {
    /// <summary>合成字與代理對的邊界不會切斷 UTF-8。</summary>
    #[test]
    fn utf16_offsets() {
        let text = "字🧱A";
        assert_eq!(
            (0..=5)
                .map(|i| { super::byte_at(text, i) })
                .collect::<Vec<_>>(),
            [0, 3, 3, 7, 8, 8]
        );
    }
}
