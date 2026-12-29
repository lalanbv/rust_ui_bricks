//! 依視窗寬度重排的卡片與頁面標題。使用端只宣告比例與內容。
use crate::{Theme, View, behavior::ResponsiveGrid, skin::*};
use egui::{Rect, UiBuilder, vec2};
use std::hash::Hash;

/// <summary>依權重分配一列可用空間。先固定低於下限的欄，其他欄再按比例分配剩餘寬度。</summary>
fn widths(weights: &[u16], space: f32, minimum: f32, result: &mut [f32]) {
    debug_assert_eq!(result.len(), weights.len());
    let mut remaining = space;
    let mut total = weights.iter().map(|&w| w.max(1) as f32).sum::<f32>();
    // 下限相同，只要最小的未配置欄可放下，後續欄就都能放下。
    // 每列至多 255 欄。只排序使用到的前綴，不為每一列建立索引或欄寬向量。
    let mut order = [0u8; u8::MAX as usize];
    let indices = &mut order[..weights.len()];
    for (i, slot) in indices.iter_mut().enumerate() {
        *slot = i as u8;
    }
    indices.sort_unstable_by_key(|&i| (weights[i as usize], i));
    for index in indices {
        let i = *index as usize;
        let weight = weights[i].max(1) as f32;
        let share = remaining * weight / total;
        result[i] = share.max(minimum).min(remaining);
        remaining -= result[i];
        total -= weight;
    }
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
    /// <summary>標題與說明按實際字寬換行。配色由外層頁面提供，需要主題選擇器的應用可自行掛載。</summary>
    pub fn intro(&mut self, eyebrow: &str, title: &str, description: &str) {
        let rect = self.ui.available_rect_before_wrap();
        let width = rect.width();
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
        let end = bottom;
        self.ui.advance_cursor_after_rect(Rect::from_min_max(
            rect.min,
            egui::pos2(rect.right(), end + 8.),
        ));
    }
    /// <summary>將表單、空狀態或單一預覽放在限寬欄內。欄寬跟隨父容器，換窗保留內部輸入與焦點。</summary>
    pub fn centered_column<R>(
        &mut self,
        max_width: f32,
        content: impl FnOnce(&mut View<'_>) -> R,
    ) -> R {
        let mut area = self.ui.available_rect_before_wrap();
        // 在父欄內等量內縮，無須建立空白佔位元件或重新排列鍵盤焦點。
        let inset = ((area.width() - max_width.max(1.)) * 0.5).max(0.).floor();
        area.min.x += inset;
        area.max.x -= inset;
        self.ui
            .scope_builder(
                UiBuilder::new()
                    .max_rect(area)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    content(&mut View {
                        ui,
                        theme: self.theme,
                        t: self.t,
                    })
                },
            )
            .inner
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
        self.weighted_grid_in(
            id,
            weights,
            min_width,
            self.ui.available_width(),
            &mut ResponsiveGrid::default(),
            |index, _, view| item(index, view),
        );
    }

    /// <summary>捲動容器傳入扣除捲軸前的父層寬度及每個掛載獨有的排版狀態。回呼依序取得索引、實際欄數和欄內容。</summary>
    pub fn weighted_grid_in(
        &mut self,
        id: impl Hash,
        weights: &[u16],
        min_width: u16,
        parent_width: f32,
        grid: &mut ResponsiveGrid,
        mut item: impl FnMut(usize, usize, &mut View<'_>),
    ) {
        if weights.is_empty() {
            return;
        }
        let min = min_width.max(80);
        let gap = self.ui.spacing().item_spacing.x.ceil().max(0.) as u16;
        let parent = parent_width.floor().max(1.);
        let width = self.ui.available_width().floor().max(1.).min(parent);
        let pass = grid.begin(
            parent as u32,
            width as u32,
            min.into(),
            gap.into(),
            weights.len().min(255) as u8,
        );
        let count = pass.columns() as usize;
        let mut clipped = false;
        let mut scratch = [0.; u8::MAX as usize];
        let section = self.ui.id().with(id);
        let rtl = self.control_appearance().rtl;
        for (row, parts) in weights.chunks(count).enumerate() {
            let rect = self.ui.available_rect_before_wrap();
            let available = width - (parts.len() - 1) as f32 * gap as f32;
            let sizes = &mut scratch[..parts.len()];
            widths(parts, available, min as f32, sizes);
            let mut offset = 0.;
            let mut bottom = rect.top();
            for (col, span) in sizes.iter().enumerate() {
                let index = row * count + col;
                // 對累計邊界取整，最後一欄不會累積各欄的小數誤差。識別只跟原始項目走。
                let left = rect.left() + f32::round(offset);
                offset += span;
                let right = rect.left() + offset.round();
                // 只鏡射幾何，鍵、資料索引、焦點及呼叫順序不受閱讀方向影響。
                let (left, right) = if rtl {
                    let sum = rect.left() * 2. + width;
                    (sum - right, sum - left)
                } else {
                    (left, right)
                };
                let area = Rect::from_min_max(
                    egui::pos2(left, rect.top()),
                    egui::pos2(right, rect.bottom().max(rect.top())),
                );
                let mut ui = self
                    .ui
                    .new_child(UiBuilder::new().id_salt(section.with(index)).max_rect(area));
                item(
                    index,
                    count,
                    &mut View {
                        ui: &mut ui,
                        theme: self.theme,
                        t: self.t,
                    },
                );
                clipped |= ui.min_rect().right() > area.right() + 1.;
                bottom = bottom.max(ui.min_rect().bottom());
                offset += gap as f32;
            }
            self.ui.advance_cursor_after_rect(Rect::from_min_max(
                rect.min,
                egui::pos2(rect.right(), bottom),
            ));
        }
        // 本幀不重新執行欄位回呼，避免重送輸入。只在第一次分欄失敗時預約下一幀。
        if clipped && pass.reject_split() {
            self.ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// <summary>LC-13。以真實子介面製造第一欄超寬，逐幀檢查重排時每個欄位回呼只有一次。</summary>
    #[test]
    fn clipped_grid_reflows_once_without_replaying_children() {
        let ctx = egui::Context::default();
        let mut grid = ResponsiveGrid::default();
        for (parent, actual, expected) in [
            (600., 600., 2),
            (600., 600., 1),
            (600., 585., 1),
            (600., 600., 1),
            (720., 705., 2),
            (720., 720., 2),
        ] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(actual, 480.))),
                ..Default::default()
            };
            let mut calls = [0; 2];
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let mut theme = Theme::Frost;
                        let colors = theme.palette();
                        let mut view = View::using(ui, &mut theme, colors);
                        view.weighted_grid_in(
                            "probe",
                            &[1, 1],
                            280,
                            parent,
                            &mut grid,
                            |index, columns, child| {
                                assert_eq!(columns, expected, "父層 {parent} 可用 {actual}");
                                calls[index] += 1;
                                child.ui.allocate_space(vec2(
                                    if index == 0 { 330. } else { 180. },
                                    40.,
                                ));
                            },
                        );
                    });
            });
            assert_eq!(calls, [1, 1]);
        }
        // 全零權重、最末欄與單欄尾列均使用同一塊固定容量儲存。
        let mut scratch = [0.; 255];
        widths(&[0; 255], 2550., 10., &mut scratch);
        assert_eq!(scratch, [10.; 255]);
        widths(&[1], 355., 80., &mut scratch[..1]);
        assert_eq!(scratch[0], 355.);
    }
}
