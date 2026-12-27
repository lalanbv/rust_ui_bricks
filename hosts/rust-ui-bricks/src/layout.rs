//! 依視窗寬度重排的卡片與頁面標題。使用端只宣告比例與內容。
use crate::{
    Theme, View,
    behavior::{LayoutInput, solve_responsive_layout},
    skin::*,
};
use egui::{Rect, UiBuilder, vec2};
use std::hash::Hash;

/// <summary>依權重分配一列可用空間。先固定低於下限的欄，其他欄再按比例分配剩餘寬度。</summary>
fn widths(weights: &[u16], space: f32, minimum: f32) -> Vec<f32> {
    let mut result = vec![0.; weights.len()];
    let mut remaining = space;
    let mut total = weights.iter().map(|&w| w.max(1) as f32).sum::<f32>();
    // 下限相同，只要最小的未配置欄可放下，後續欄就都能放下。
    let mut indices: Vec<_> = (0..weights.len()).collect();
    indices.sort_unstable_by_key(|&i| weights[i]);
    for i in indices {
        let weight = weights[i].max(1) as f32;
        let share = remaining * weight / total;
        result[i] = share.max(minimum).min(remaining);
        remaining -= result[i];
        total -= weight;
    }
    result
}
/// <summary>在可用寬度內，決定主題按鈕每列件數與高度。</summary>
fn theme_rows(width: i32) -> (i32, i32) {
    let per = ((width + 6) / 83).clamp(1, 4);
    let per = if per == 3 { 2 } else { per };
    (per, (4 / per) * 38 - 6)
}
impl Sheet<'_> {
    /// <summary>展廳和一般應用共用同一組主題按鈕，選取後回傳新主題。窄窗採二欄或一欄。</summary>
    pub fn theme_picker(&self, at: (i32, i32), width: i32, current: Theme) -> Theme {
        self.theme_selection(at, width, Some(current))
            .unwrap_or(current)
    }
    /// <summary>來自設定中心的自訂色盤可不勾選任何內建外觀。只在使用者按下時回傳選擇。</summary>
    pub fn theme_selection(
        &self,
        at: (i32, i32),
        width: i32,
        current: Option<Theme>,
    ) -> Option<Theme> {
        let mut result = None;
        let (per, _) = theme_rows(width);
        for (i, label) in FACES.iter().enumerate() {
            let x = at.0 + (i as i32 % per) * 83;
            let y = at.1 + (i as i32 / per) * 38;
            let active = Some(Theme::ALL[i]) == current;
            let b = (x, y, width.clamp(1, 77), 32);
            let t = self.t;
            self.tile(
                b,
                16,
                if active { t.blue } else { t.paper },
                if active { CLEAR } else { t.border },
            );
            self.fitted(b, label, 12.6, true, if active { t.on } else { t.text });
            if self.click(b, label) {
                result = Some(Theme::ALL[i]);
            }
        }
        result
    }
}
impl View<'_> {
    /// <summary>套用四套配色之一。窄窗以按鈕自動換行。</summary>
    pub fn themes(&mut self) {
        let current = self.theme.selected();
        let (_, height) = theme_rows(self.ui.available_width().floor() as i32);
        let selected = self.block("theme-picker", 0., height as f32, |s, w| {
            s.theme_selection((0, 0), w, current)
        });
        if let Some(selected) = selected
            && Some(selected) != current
        {
            self.theme.select(selected);
            self.ui.ctx().request_repaint();
        }
    }
    /// <summary>標題與說明按實際字寬換行。寬窗將主題列靠右對齊，窄窗移到段落下。</summary>
    pub fn intro(&mut self, eyebrow: &str, title: &str, description: &str) {
        let rect = self.ui.available_rect_before_wrap();
        let inline = rect.width() >= 744.;
        let width = if inline {
            rect.width() - 351.
        } else {
            rect.width()
        };
        let mut text = self.ui.new_child(
            UiBuilder::new()
                .id_salt("intro-text")
                .max_rect(Rect::from_min_size(rect.min, vec2(width, rect.height()))),
        );
        text.spacing_mut().item_spacing.y = 5.;
        let mut body = View {
            ui: &mut text,
            theme: self.theme,
            t: self.t,
        };
        if !eyebrow.is_empty() {
            body.typography(eyebrow, 11., true, self.t.blue);
        }
        body.heading(title);
        if !description.is_empty() {
            body.typography(description, 14., false, self.t.dim);
        }
        let bottom = text.min_rect().bottom();
        let theme_origin = if inline {
            egui::pos2(rect.right() - 326., (bottom - 32.).max(rect.top()))
        } else {
            egui::pos2(rect.left(), bottom + 12.)
        };
        let mut picker = self
            .ui
            .new_child(
                UiBuilder::new()
                    .id_salt("intro-themes")
                    .max_rect(Rect::from_min_max(
                        theme_origin,
                        egui::pos2(rect.right(), theme_origin.y + 148.),
                    )),
            );
        View {
            ui: &mut picker,
            theme: self.theme,
            t: self.t,
        }
        .themes();
        let end = picker.min_rect().bottom().max(bottom);
        self.ui.advance_cursor_after_rect(Rect::from_min_max(
            rect.min,
            egui::pos2(rect.right(), end + 8.),
        ));
    }
    /// <summary>展廳的三欄比例。在 1180 點的預設頁面中，三欄分別寬 270、411、427 點，間隔 16 點。</summary>
    pub fn bento(&mut self, id: impl Hash, item: impl FnMut(usize, &mut View<'_>)) {
        self.weighted_grid(id, &[270, 411, 427], 248, item);
    }
    /// <summary>不等寬分欄。以呼叫端指定的最小欄寬決定折行，零權重視為一，尾列填滿可用空間。</summary>
    pub fn weighted_grid(
        &mut self,
        id: impl Hash,
        weights: &[u16],
        min_width: u16,
        mut item: impl FnMut(usize, &mut View<'_>),
    ) {
        if weights.is_empty() {
            return;
        }
        let min = min_width.max(80);
        let gap = self.ui.spacing().item_spacing.x.ceil().max(0.) as u16;
        let width = self.ui.available_width().floor().max(1.);
        let layout = solve_responsive_layout(
            LayoutInput::desktop(width as u32, 0),
            min.into(),
            gap.into(),
            weights.len().min(255) as u8,
        );
        let count = layout.columns as usize;
        let section = self.ui.id().with(id);
        for (row, parts) in weights.chunks(count).enumerate() {
            let rect = self.ui.available_rect_before_wrap();
            let available = width - (parts.len() - 1) as f32 * gap as f32;
            let sizes = widths(parts, available, min as f32);
            let mut offset = 0.;
            let mut bottom = rect.top();
            for (col, span) in sizes.iter().enumerate() {
                let index = row * count + col;
                // 對累計邊界取整，最後一欄不會累積各欄的小數誤差。識別只跟原始項目走。
                let left = rect.left() + f32::round(offset);
                offset += span;
                let right = rect.left() + offset.round();
                let area = Rect::from_min_max(
                    egui::pos2(left, rect.top()),
                    egui::pos2(right, rect.bottom().max(rect.top())),
                );
                let mut ui = self
                    .ui
                    .new_child(UiBuilder::new().id_salt(section.with(index)).max_rect(area));
                item(
                    index,
                    &mut View {
                        ui: &mut ui,
                        theme: self.theme,
                        t: self.t,
                    },
                );
                bottom = bottom.max(ui.min_rect().bottom());
                offset += gap as f32;
            }
            self.ui.advance_cursor_after_rect(Rect::from_min_max(
                rect.min,
                egui::pos2(rect.right(), bottom),
            ));
        }
    }
}
