//! 區分清除文字、放寬篩選和全部重設。查詢和篩選值由應用持有。
use crate::{
    View,
    components::{SearchAction, SearchCounts},
    controls::Composition,
    skin::{Palette, sized},
};
use egui::{Button, Id, Response, RichText, Sense, Stroke, StrokeKind, Ui, vec2};

impl View<'_> {
    /// <summary>沿用即時搜尋的組字與輔助輸入。只有已有正式文字時才顯示清除鈕，啟動後焦點回到原欄位。</summary>
    pub fn clearable_search(
        &mut self,
        id: Id,
        label: &str,
        hint: &str,
        query: &mut String,
        composition: &mut Composition,
    ) -> Response {
        let t = self.t;
        let clearable = !query.is_empty();
        self.ui
            .horizontal_top(|row| {
                row.spacing_mut().item_spacing.x = 6.;
                let reserve = if clearable { 50. } else { 0. };
                let width = (row.available_width() - reserve).max(1.);
                let mut input = row
                    .allocate_ui_with_layout(
                        vec2(width, 0.),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            View {
                                ui,
                                t,
                                theme: self.theme,
                            }
                            .search_input(id, hint, query, composition)
                        },
                    )
                    .inner;
                row.ctx()
                    .accesskit_node_builder(id, |node| node.set_label(label));
                if clearable {
                    let clear = row
                        .push_id((id, "clear"), |ui| {
                            ui.add(
                                Button::new("")
                                    .min_size(vec2(44., 44.))
                                    .corner_radius(t.cards.control_radius(12))
                                    .fill(t.faint),
                            )
                        })
                        .inner;
                    // 字型的乘號基線不同，依命中區中心畫兩筆，明暗主題均沿用正文顏色。
                    let center = clear.rect.center();
                    for delta in [vec2(5., 5.), vec2(-5., 5.)] {
                        row.painter().line_segment(
                            [center - delta, center + delta],
                            Stroke::new(1.8_f32, t.text),
                        );
                    }
                    if clear.has_focus() || clear.hovered() {
                        row.painter().rect_stroke(
                            clear.rect,
                            t.cards.control_radius(12),
                            Stroke::new(2_f32, t.blue),
                            StrokeKind::Inside,
                        );
                    }
                    row.ctx().accesskit_node_builder(clear.id, |node| {
                        node.set_label(format!("清除{label}"));
                    });
                    if clear.clicked() {
                        composition.cancel();
                        query.clear();
                        input.mark_changed();
                        input.request_focus();
                        row.ctx().request_repaint();
                    }
                }
                input
            })
            .inner
    }

    /// <summary>在結果原位呈現空狀態。傳入與計數器同序的條件名稱，回傳使用者選定的動作，不代替應用修改資料。</summary>
    pub fn search_recovery<const N: usize>(
        &mut self,
        search_id: Id,
        title: &str,
        counts: &SearchCounts<N>,
        filters: [&str; N],
    ) -> Option<SearchAction> {
        self.recovery_labels(search_id, title, counts, "項", |i| {
            format!("移除「{}」", filters[i])
        })
    }

    /// <summary>宿主可為分類擴大範圍提供更精確的動詞，也可使用資料的實際計數單位。</summary>
    pub(crate) fn recovery_labels<const N: usize>(
        &mut self,
        search_id: Id,
        title: &str,
        counts: &SearchCounts<N>,
        unit: &str,
        remove: impl Fn(usize) -> String,
    ) -> Option<SearchAction> {
        if counts.visible() != 0 {
            return None;
        }
        let t = self.t;
        let scale = self.control_appearance().scale;
        self.ui
            .vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 10.;
                let spacious = ui.available_width() >= 420.;
                if spacious {
                    ui.add_space(16.);
                }
                search_symbol(ui, t, spacious);
                let heading = ui.add(
                    egui::Label::new(
                        RichText::new(title)
                            .font(sized(ui, 18. * scale, true))
                            .color(t.text),
                    )
                    .wrap(),
                );
                let hint = match counts.suggestions().next() {
                    Some((SearchAction::RemoveFilter(_), _)) => "移除一項條件，其餘設定會保留。",
                    Some((SearchAction::ClearFilters, _)) => {
                        "其他範圍有符合的結果。清除篩選可保留搜尋內容。"
                    }
                    Some((SearchAction::ClearQuery, _)) => "換個關鍵字，或清除搜尋以查看目前範圍。",
                    Some((SearchAction::Reset, _)) => {
                        "搜尋和篩選都沒有結果。重設後可查看全部資料。"
                    }
                    None => "目前沒有可搜尋的資料。",
                };
                ui.ctx().accesskit_node_builder(heading.id, |node| {
                    node.set_role(egui::accesskit::Role::Status);
                    node.set_live(egui::accesskit::Live::Polite);
                    node.set_label(title);
                    node.set_description(hint);
                });
                ui.add(egui::Label::new(RichText::new(hint).size(13. * scale).color(t.dim)).wrap());
                let mut chosen = None;
                for (position, (action, count)) in counts.suggestions().enumerate() {
                    let label = match action {
                        SearchAction::RemoveFilter(i) => remove(i),
                        SearchAction::ClearFilters => "清除篩選".into(),
                        SearchAction::ClearQuery => "清除搜尋".into(),
                        SearchAction::Reset => "重設全部".into(),
                    };
                    // 按鈕隨條件識別，避免舊焦點落到同一位置的新建議上。
                    let button = ui
                        .push_id((search_id, action, &label), |ui| {
                            let primary = position == 0;
                            let text = RichText::new(format!("{label}   ·   {count} {unit}"))
                                .font(sized(ui, 14. * scale, true))
                                .color(if primary { t.on } else { t.text });
                            ui.add(
                                Button::new(text)
                                    .wrap()
                                    .min_size(vec2(ui.available_width().min(300.), 42.))
                                    .fill(if primary { t.blue } else { t.faint })
                                    .stroke(Stroke::new(
                                        1_f32,
                                        if primary { t.blue } else { t.border },
                                    ))
                                    .corner_radius(t.cards.control_radius(12)),
                            )
                        })
                        .inner;
                    ui.ctx().accesskit_node_builder(button.id, |node| {
                        node.set_label(label.as_str());
                        node.set_description(format!("顯示 {count} {unit}結果"));
                    });
                    if button.hovered() || button.has_focus() {
                        ui.painter().rect_stroke(
                            button.rect.expand(2.),
                            t.cards.control_radius(14),
                            Stroke::new(2_f32, t.blue),
                            StrokeKind::Outside,
                        );
                    }
                    if button.clicked() {
                        chosen = Some(action);
                        ui.ctx()
                            .memory_mut(|memory| memory.request_focus(search_id));
                        ui.ctx().request_repaint();
                    }
                }
                if spacious {
                    ui.add_space(16.);
                }
                chosen
            })
            .inner
    }
}

/// <summary>以當前色盤畫出清單和放大鏡，窄欄只保留放大鏡。圖形不接收輸入，完整含義由標題提供。</summary>
fn search_symbol(ui: &mut Ui, t: Palette, spacious: bool) {
    let height = if spacious { 84. } else { 44. };
    let (rect, _) = ui.allocate_exact_size(vec2(height, height), Sense::hover());
    let p = ui.painter();
    let center = rect.center();
    let mut lens = center - vec2(2., 2.);
    p.circle_filled(center, height / 2., t.chosen);
    if spacious {
        let list = egui::Rect::from_center_size(center - vec2(4., 3.), vec2(60., 49.));
        p.rect(
            list,
            9,
            t.paper,
            Stroke::new(1.5_f32, t.blue),
            StrokeKind::Inside,
        );
        for (row, width) in [27., 20., 13.].into_iter().enumerate() {
            let dot = list.min + vec2(11., 12. + 12. * row as f32);
            p.circle_filled(dot, 2., t.blue);
            p.line_segment(
                [dot + vec2(7., 0.), dot + vec2(7. + width, 0.)],
                Stroke::new(2_f32, t.marked),
            );
        }
        lens = center + vec2(17., 10.);
    }
    let radius = if spacious { 13. } else { 8. };
    let stroke = Stroke::new(2.6_f32, t.marked);
    p.circle(lens, radius, t.paper, stroke);
    p.line_segment(
        [
            lens + vec2(0.7, 0.7) * radius,
            lens + vec2(1.45, 1.45) * radius,
        ],
        stroke,
    );
}

/// <summary>逐一驗算原生搜尋實際使用的前景與底色。原始比值決定通過與否，只有報告才取小數。</summary>
#[test]
fn search_palette_contrast() -> Result<(), Box<dyn std::error::Error>> {
    use crate::tokens::{BrandPreset, Color, ThemeMode};
    let color = |ink: egui::Color32| {
        let [r, g, b, a] = ink.to_srgba_unmultiplied();
        Color { r, g, b, a }
    };
    let mut minimum = [f64::INFINITY; 8];
    for brand in BrandPreset::ALL {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let t = Palette::brand(brand, mode);
            let pairs = [
                ("空狀態標題", t.text, t.paper, 4.5),
                ("空狀態說明", t.dim, t.paper, 4.5),
                ("主要建議", t.on, t.blue, 4.5),
                ("次要建議與清除", t.text, t.faint, 4.5),
                ("已選條件與勾號", t.marked, t.chosen, 4.5),
                ("建議外框", t.blue, t.paper, 3.),
                ("清除鈕焦點", t.blue, t.faint, 3.),
                ("標籤焦點", t.blue, t.chosen, 3.),
            ];
            for ((role, foreground, surface, threshold), min) in pairs.into_iter().zip(&mut minimum)
            {
                let ratio = color(foreground)
                    .contrast_ratio(color(surface))
                    .ok_or("請先合成半透明色彩")?;
                assert!(
                    ratio >= threshold,
                    "{brand:?} {mode:?} {role} {ratio} < {threshold}"
                );
                *min = min.min(ratio);
            }
        }
    }
    println!("搜尋色彩對比下限 {minimum:.4?}");
    Ok(())
}
