//! 數值控制項只負責像素映射。實際對齊、界限和鍵盤移動沿用行為核心。
use crate::{
    View,
    behavior::{RangeSliderEngine, RateEngine, TimePickerEngine},
};
use egui::{Stroke, vec2};
use std::hash::Hash;

use bricks_components::{ScaleEditor, ScaleValue};

impl View<'_> {
    /// <summary>交付前的拖曳保存在宿主。以掛載而非目前標籤追蹤焦點，回填或停用會撤銷手勢。</summary>
    pub fn range_field(
        &mut self,
        state: &mut bricks_components::RangeState<'_>,
    ) -> Result<bool, bricks_components::EditError> {
        let (lo, hi) = state.range();
        self.label(&format!("{}    {lo} – {hi}", state.label()));
        let mut editor = state.editor();
        let id = self
            .ui
            .make_persistent_id(("bricks.scale", editor.stamp().map(|s| s.mount())));
        let pal = self.control_palette();
        for change in
            bricks_egui::scale_with_palette(self.ui, id, &pal, state.label(), &mut editor).1
        {
            state.update(change)?;
        }
        Ok((lo, hi) != state.range())
    }
    /// <summary>標題由應用排版，星等和唯讀權限由同一份可攜狀態提供。</summary>
    pub fn rating_field(
        &mut self,
        state: &mut bricks_components::RatingState<'_>,
    ) -> Result<bool, bricks_components::EditError> {
        let initial = state.value_tenths();
        let mut editor = state.editor();
        let id = self
            .ui
            .make_persistent_id(("bricks.scale", editor.stamp().map(|s| s.mount())));
        let pal = self.control_palette();
        for change in
            bricks_egui::scale_with_palette(self.ui, id, &pal, state.label(), &mut editor).1
        {
            state.update(change)?;
        }
        Ok(initial != state.value_tenths())
    }

    /// <summary>雙端價格區間。點擊軌道選最近把手，拖曳中鎖定原把手，避免跨越時交換。</summary>
    pub fn range_slider(
        &mut self,
        key: impl Hash,
        label: &str,
        state: &mut RangeSliderEngine,
    ) -> bool {
        let (lo, hi) = state.range();
        self.label(&format!("{label}    {lo} – {hi}"));
        let id = self.ui.make_persistent_id(("range", key));
        let mut editor = ScaleEditor::immediate(ScaleValue::Range(*state));
        let pal = self.control_palette();
        let _ = bricks_egui::scale_with_palette(self.ui, id, &pal, label, &mut editor);
        if let ScaleValue::Range(after) = editor.value() {
            *state = after;
        }
        (lo, hi) != state.range()
    }
    /// <summary>半星或整星評分，支援唯讀、重按清空與鍵盤。顯示值採用十分位整數。</summary>
    pub fn rate(&mut self, key: impl Hash, label: &str, state: &mut RateEngine) -> bool {
        let initial = state.value_tenths();
        let id = self.ui.make_persistent_id(("rate", key));
        let mut editor = ScaleEditor::immediate(ScaleValue::Stars(*state));
        let pal = self.control_palette();
        let _ = bricks_egui::scale_with_palette(self.ui, id, &pal, label, &mut editor);
        if let ScaleValue::Stars(after) = editor.value() {
            *state = after;
        }
        initial != state.value_tenths()
    }
    /// <summary>時分秒分開調整，分鐘步距與上午、下午切換交給時間引擎。</summary>
    pub fn time_picker(&mut self, key: impl Hash, state: &mut TimePickerEngine) -> bool {
        let before = *state;
        let id = self.ui.make_persistent_id(("clock", key));
        let mut buf = [0; 11];
        let len = state.format_into(&mut buf);
        self.metric(std::str::from_utf8(&buf[..len]).unwrap_or_default());
        let t = self.t;
        self.ui.push_id(id, |ui| {
            ui.spacing_mut().item_spacing = vec2(8., 6.);
            // 內層橫列無法預測整組寬度。排版前先按按鈕、文字和內距決定每列可容納幾組。
            let parts = ["小時", "分鐘", "秒鐘"];
            let count = if state.show_seconds { 3 } else { 2 };
            let size = ui
                .painter()
                .layout_no_wrap("分鐘".into(), egui::FontId::proportional(13.), t.dim)
                .size()
                .x;
            let cell_width = 2. * 27. + 2. * 8. + 2. * 6. + size + 2.;
            let columns = (((ui.available_width() + 8.) / (cell_width + 8.)).floor() as usize)
                .clamp(1, count);
            for start in (0..count).step_by(columns) {
                ui.horizontal_top(|ui| {
                    for (idx, name) in parts
                        .iter()
                        .enumerate()
                        .take((start + columns).min(count))
                        .skip(start)
                    {
                        egui::Frame::NONE
                            .fill(t.faint)
                            .corner_radius(t.cards.control_radius(11))
                            .inner_margin(5)
                            .stroke(Stroke::new(1_f32, t.line))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    for (step, symbol, action) in
                                        [(-1, "−", "減少"), (1, "+", "增加")]
                                    {
                                        if step == 1 {
                                            ui.label(
                                                egui::RichText::new(*name).size(13.).color(t.dim),
                                            );
                                        }
                                        let r = ui.add(
                                            egui::Button::new(
                                                egui::RichText::new(symbol)
                                                    .color(t.marked)
                                                    .strong(),
                                            )
                                            .fill(t.chosen)
                                            .corner_radius(8)
                                            .min_size(vec2(27., 29.)),
                                        );
                                        ui.ctx().accesskit_node_builder(r.id, |n| {
                                            n.set_label(format!("{action}{name}"))
                                        });
                                        if r.clicked() {
                                            match idx {
                                                0 => state.step_hour(step),
                                                1 => state.step_minute(step),
                                                _ => state.step_second(step),
                                            }
                                        }
                                    }
                                });
                            });
                    }
                });
            }
        });
        if !state.use_24h
            && self
                .toolbar_button(
                    if state.is_pm() {
                        "改為上午"
                    } else {
                        "改為下午"
                    },
                    92.,
                    false,
                    true,
                )
                .clicked()
        {
            state.toggle_ampm();
        }
        if *state != before {
            self.ui.ctx().request_repaint();
            true
        } else {
            false
        }
    }
}
