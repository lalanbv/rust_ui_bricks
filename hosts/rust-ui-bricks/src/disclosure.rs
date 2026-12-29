//! 開發文件、偏好設定和一般資料頁可共用的展開、複製和原始碼檢視元件。
use crate::{Icon, View, skin::sized};
use egui::{Frame, RichText, ScrollArea, Stroke, UiBuilder, vec2};
use std::hash::Hash;

impl View<'_> {
    /// <summary>依實際可用寬度折行。閉包中的按鈕、徽章與文字保留同一份主題。</summary>
    pub fn toolbar<R>(&mut self, body: impl FnOnce(&mut View<'_>) -> R) -> R {
        let t = self.t;
        let theme = &mut *self.theme;
        self.ui
            .horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8., 8.);
                body(&mut View { ui, t, theme })
            })
            .inner
    }

    /// <summary>使用目前色盤的低對比分隔線，橫向填滿所在欄位。</summary>
    pub fn divider(&mut self) {
        let (rect, _) = self
            .ui
            .allocate_exact_size(vec2(self.ui.available_width(), 1.), egui::Sense::hover());
        self.ui.painter().hline(
            rect.x_range(),
            rect.center().y,
            Stroke::new(1_f32, self.t.line),
        );
    }

    /// <summary>共用可捲動容器。資料批次變更時可更換鍵，其他互動不會清掉捲動位置。</summary>
    pub fn scroll_area<R>(
        &mut self,
        key: impl Hash,
        max_height: f32,
        body: impl FnOnce(&mut View<'_>) -> R,
    ) -> R {
        let t = self.t;
        let theme = &mut *self.theme;
        ScrollArea::vertical()
            .id_salt(key)
            .max_height(max_height.max(1.))
            .auto_shrink([false, true])
            .show(self.ui, |ui| body(&mut View { ui, theme, t }))
            .inner
    }

    /// <summary>受控展開列。只在展開時建立內容。呼叫端可自行決定多個區塊是否互斥。</summary>
    pub fn accordion<R>(
        &mut self,
        key: impl Hash,
        title: &str,
        expanded: &mut bool,
        body: impl FnOnce(&mut View<'_>) -> R,
    ) -> Option<R> {
        let t = self.t;
        let theme = &mut *self.theme;
        let id = self.ui.make_persistent_id(("accordion", key));
        self.ui
            .scope_builder(UiBuilder::new().id(id), |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().button_padding.x = 12.;
                let font = sized(ui, 13.5, true);
                let response = ui.add(
                    egui::Button::new(RichText::new(title).color(t.text).font(font))
                        .min_size(vec2(ui.available_width(), 36.))
                        .wrap()
                        .corner_radius(t.cards.control_radius(10))
                        .fill(t.faint)
                        .stroke(Stroke::new(1_f32, t.border)),
                );
                if response.clicked() {
                    *expanded = !*expanded;
                }
                ui.ctx().accesskit_node_builder(response.id, |node| {
                    node.set_label(title);
                    node.set_expanded(*expanded);
                });
                let r = response.rect;
                let mid = r.right_center() - vec2(16., 0.);
                // 短標題左右有留白才放箭頭，窄窗優先保留標題文字與讀屏狀態。
                if ui
                    .painter()
                    .layout_no_wrap(title.into(), sized(ui, 13.5, true), t.text)
                    .size()
                    .x
                    + 52.
                    <= r.width()
                {
                    let arrow = if *expanded {
                        [(-4., -2.), (0., 2.), (4., -2.)]
                    } else {
                        [(-2., -4.), (2., 0.), (-2., 4.)]
                    };
                    ui.painter().add(egui::Shape::line(
                        arrow.into_iter().map(|(x, y)| mid + vec2(x, y)).collect(),
                        Stroke::new(1.5_f32, t.blue),
                    ));
                }
                if response.has_focus() {
                    ui.painter().rect_stroke(
                        r.expand(2.),
                        t.cards.control_radius(11),
                        Stroke::new(1.5_f32, t.blue),
                        egui::StrokeKind::Outside,
                    );
                }
                expanded.then(|| body(&mut View { ui, theme, t }))
            })
            .inner
    }

    /// <summary>只在使用者啟動時交付完整原文。真值代表已交給宿主，系統剪貼簿可能另有存取限制。</summary>
    pub fn copy_button(&mut self, label: &str, text: &str) -> bool {
        let clicked = self
            .toolbar_button(label, 88., true, !text.is_empty())
            .clicked();
        if clicked {
            self.ui.ctx().copy_text(text.to_owned());
        }
        clicked
    }

    /// <summary>以等寬字顯示可選取的多行程式。容器內獨立捲動，複製不受可見範圍影響。</summary>
    pub fn source_code(
        &mut self,
        key: impl Hash,
        filename: &str,
        source: &str,
        max_height: f32,
    ) -> bool {
        let t = self.t;
        let id = self.ui.make_persistent_id(("source", key));
        let copied = self.toolbar(|bar| {
            let copied = bar.copy_button("複製程式碼", source);
            bar.note(filename);
            copied
        });
        Frame::NONE
            .fill(t.faint)
            .stroke(Stroke::new(1_f32, t.line))
            .corner_radius(t.cards.control_radius(12))
            .inner_margin(12)
            .show(self.ui, |ui| {
                ui.set_min_width(ui.available_width());
                // 只對畫面中的字形折行。剪貼簿仍使用原始字串，窄窗讀註解也不必橫向捲動。
                ScrollArea::vertical()
                    .id_salt(id)
                    .max_height(max_height.max(1.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(formatted(source, filename.ends_with(".rs"), t))
                                .wrap()
                                .selectable(true),
                        );
                    });
            });
        copied
    }

    /// <summary>無結果時保留當前篩選條件，啟動操作後才請應用還原。</summary>
    pub fn empty_state(&mut self, title: &str, hint: &str, action: &str) -> bool {
        self.section(Icon::Search, title);
        self.note(hint);
        !action.is_empty() && self.toolbar_button(action, 100., false, true).clicked()
    }
}

/// <summary>給範例中的關鍵字、一般字串與行註解著色。僅做閱讀提示，保留每個字元，不參與編譯或複製。</summary>
fn formatted(source: &str, rust: bool, palette: crate::skin::Palette) -> egui::text::LayoutJob {
    use egui::{FontId, TextFormat, text::LayoutJob};
    let mut job = LayoutJob::default();
    let mut tail = source;
    // 以 UTF-8 字元邊界前進。相鄰的普通文字合併，避免逐字產生排版段落。
    let mut plain = 0;
    let mut append = |text: &str, color| {
        if !text.is_empty() {
            job.append(
                text,
                0.,
                TextFormat {
                    font_id: FontId::monospace(13.),
                    color,
                    ..Default::default()
                },
            );
        }
    };
    while rust && plain < tail.len() {
        let rest = &tail[plain..];
        let Some(first) = rest.chars().next() else {
            break;
        };
        let (size, color) = if rest.starts_with("//") {
            (rest.find('\n').unwrap_or(rest.len()), palette.dim)
        } else if first == '"' {
            let mut escaped = false;
            let mut end = rest.len();
            for (i, ch) in rest.char_indices().skip(1) {
                if ch == '"' && !escaped {
                    end = i + 1;
                    break;
                }
                escaped = ch == '\\' && !escaped;
            }
            (end, palette.ok)
        } else if first.is_alphanumeric() || first == '_' {
            let end = rest
                .find(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
                .unwrap_or(rest.len());
            if !matches!(
                &rest[..end],
                "use"
                    | "fn"
                    | "let"
                    | "mut"
                    | "if"
                    | "else"
                    | "pub"
                    | "match"
                    | "impl"
                    | "true"
                    | "false"
                    | "move"
                    | "for"
                    | "in"
                    | "crate"
                    | "return"
            ) {
                plain += end;
                continue;
            }
            (end, palette.marked)
        } else {
            plain += first.len_utf8();
            continue;
        };
        append(&tail[..plain], palette.text);
        append(&rest[..size], color);
        tail = &rest[size..];
        plain = 0;
    }
    append(tail, palette.text);
    job
}

/// <summary>語法提示僅改變色彩。選取、複製和純文字內容逐位元組一致。</summary>
#[test]
fn coloring_preserves_unicode_and_escapes() {
    let palette = crate::Theme::Midnight.palette();
    for source in [
        "",
        "//雪山\nlet yes=true;",
        "let 值 = \"雪\\\"山//\"; // 🏔️\n",
        "fn 字() { \"未結束",
    ] {
        for rust in [true, false] {
            let job = formatted(source, rust, palette);
            assert_eq!(job.text, source);
            assert_eq!(
                job.sections
                    .iter()
                    .map(|s| s.byte_range.len())
                    .sum::<usize>(),
                source.len()
            );
        }
    }
}
