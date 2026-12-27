//! 欄位數由型別檢查，資料列由應用借出。索引保留原始列序，不需拆開業務物件排序。
use crate::{
    list::{
        ColumnDef, ColumnKey, ColumnLayoutEngine, ColumnPin, ColumnResized, ResizeMode,
        SortDirection, TableEngine, TablePagination,
    },
    skin::*,
    tokens::ResizeTicket,
};
use std::{borrow::Cow, cmp::Ordering};

#[derive(Clone, Debug)]
pub struct Cell<'a> {
    pub text: Cow<'a, str>,
    number: Option<i64>,
}
impl<'a> Cell<'a> {
    /// <summary>一般內容以顯示文字排序，可以借用既有字串。</summary>
    pub fn text(label: impl Into<Cow<'a, str>>) -> Self {
        Self {
            text: label.into(),
            number: None,
        }
    }
    /// <summary>單位、貨幣與分隔符號只改變顯示，排序仍按傳入數值。</summary>
    pub fn number(value: i64, label: impl Into<Cow<'a, str>>) -> Self {
        Self {
            text: label.into(),
            number: Some(value),
        }
    }
    /// <summary>混合型別的欄位中，數值排在文字之前，維持可傳遞的比較關係。</summary>
    fn compare(&self, other: &Self) -> Ordering {
        match (self.number, other.number) {
            (Some(a), Some(b)) => a.cmp(&b),
            (None, None) => self.text.cmp(&other.text),
            (Some(_), None) => Ordering::Less,
            _ => Ordering::Greater,
        }
    }
}
pub struct Table<const N: usize> {
    engine: TableEngine<N, N>,
    pub(crate) query: String,
    layout: ColumnLayoutEngine<N>,
    measured: Option<(i32, [i32; N])>,
    drag: Option<(usize, ResizeTicket, f32, egui::Id)>,
    resized: Option<ColumnResized>,
}
impl<const N: usize> Table<N> {
    /// <summary>預設全部顯示。每頁介於一至一百筆，避免一次繪製過多空列。</summary>
    pub fn new(page_size: usize) -> Self {
        let mut engine = TableEngine::new(page_size.clamp(1, 100));
        for id in 1..=N {
            let _ = engine.register_column(id as u32, true, true, true, ColumnPin::None);
        }
        Self {
            engine,
            query: String::new(),
            layout: ColumnLayoutEngine::new(),
            measured: None,
            drag: None,
            resized: None,
        }
    }
    /// <summary>使用從零起算的欄位索引。複選模式依操作先後保留各欄排序優先權。</summary>
    pub fn sort(&mut self, column: usize, multi: bool) -> bool {
        column < N && self.engine.toggle_sort(column as u32 + 1, multi).is_ok()
    }
    /// <summary>欄位選單保留至少一欄，避免資料表失去可還原的入口。</summary>
    pub fn columns(&mut self, ui: &mut egui::Ui, labels: &[&str; N]) {
        for (i, name) in labels.iter().enumerate() {
            let mut on = self.engine.columns()[i].visible;
            let enabled = !on || self.engine.visible_column_count() > 1;
            if ui
                .add_enabled(enabled, egui::Checkbox::new(&mut on, *name))
                .changed()
            {
                let _ = self.engine.set_column_visible(i as u32 + 1, on);
            }
        }
    }
    /// <summary>每次變更搜尋字串，從結果的第一頁開始。</summary>
    pub fn filter(&mut self, query: &str) {
        if self.query != query {
            self.query = query.into();
            self.first_page();
        }
    }
    /// <summary>將資料游標重設至首頁。</summary>
    pub fn first_page(&mut self) {
        self.engine.set_page_index(0);
    }
    /// <summary>讀取最近一次篩選後的列數與頁碼。</summary>
    pub fn pagination(&self) -> TablePagination {
        self.engine.pagination()
    }
    /// <summary>依引擎記錄的欄位優先順序比較資料，保留票價等欄位的數值排序。</summary>
    pub fn indices(&mut self, rows: &[[Cell<'_>; N]]) -> Vec<usize> {
        let needle = self.query.trim().to_lowercase();
        let mut indices: Vec<_> = (0..rows.len())
            .filter(|&i| {
                needle.is_empty()
                    || rows[i]
                        .iter()
                        .any(|c| c.text.to_lowercase().contains(&needle))
            })
            .collect();
        if !self.engine.sorts().is_empty() {
            indices.sort_by(|&a, &b| {
                for key in self.engine.sorts() {
                    let col = key.column_id as usize - 1;
                    let cmp = rows[a][col].compare(&rows[b][col]);
                    if !cmp.is_eq() {
                        return if key.direction == SortDirection::Asc {
                            cmp
                        } else {
                            cmp.reverse()
                        };
                    }
                }
                Ordering::Equal
            });
        }
        self.engine.set_total_rows(indices.len());
        indices
    }
    /// <summary>將所有可用寬度分給顯示中的欄位，避免隱藏後仍需捲動。</summary>
    pub(crate) fn widths(&self, width: i32) -> [i32; N] {
        let count = self.engine.visible_column_count().max(1) as i32;
        let mut spare = width % count;
        std::array::from_fn(|i| {
            if self.engine.columns()[i].visible {
                let extra = i32::from(spare > 0);
                spare -= extra;
                width / count + extra
            } else {
                0
            }
        })
    }
    /// <summary>預留表頭、資料列與分頁按鈕。</summary>
    pub(crate) fn height(&self) -> i32 {
        90 + self.pagination().page_size as i32 * 42
    }
    /// <summary>按可見欄位數決定最小內容寬度。</summary>
    pub(crate) fn width(&self) -> i32 {
        (self.engine.visible_column_count() as i32 * 116).max(320)
    }

    /// <summary>取得最近一次有變化的欄寬。欄鍵從一開始，對應原始資料欄，不隨顯隱重新編號。</summary>
    pub fn take_resize(&mut self) -> Option<ColumnResized> {
        self.resized.take()
    }

    /// <summary>取得自動排版的正式欄寬，隱藏欄及量測前為零。預覽不改變此結果。</summary>
    pub fn column_widths(&self) -> [i32; N] {
        let mut widths = [0; N];
        for i in 0..self.layout.len() {
            if let Some(c) = self.layout.geometry_of(i) {
                widths[c.id as usize - 1] = c.width_px as i32;
            }
        }
        widths
    }

    /// <summary>可見欄或視窗改變時重新分配寬度，丟棄舊座標的拖曳。相同量測沿用已確認的結果。</summary>
    pub(crate) fn measure_columns(&mut self, viewport: i32) -> [i32; N] {
        let widths = self.widths(viewport.max(self.width()));
        if self.measured != Some((viewport, widths)) {
            self.layout = ColumnLayoutEngine::new();
            self.drag = None;
            self.measured = Some((viewport, widths));
            for (i, &width) in widths.iter().enumerate() {
                if width > 0 {
                    let column = ColumnDef {
                        id: i as u32 + 1,
                        width_px: width as u32,
                        min_width_px: 72,
                        max_width_px: 4096,
                        pin: ColumnPin::None,
                        resizable: true,
                    };
                    if self.layout.push_column(column).is_err() {
                        self.measured = None;
                        return widths;
                    }
                }
            }
        }
        self.column_widths()
    }

    /// <summary>滑鼠與鍵盤共用核心的欄寬上下限。失焦、取消、換窗或視圖卸載不交付舊票。</summary>
    pub(crate) fn column_grips(
        &mut self,
        s: &Sheet<'_>,
        labels: &[&str; N],
        widths: &[i32; N],
        viewport: i32,
    ) {
        use egui::{Key, PointerButton, Sense};
        let ui = &*s.ui;
        let interrupted = !ui.is_enabled()
            || !ui.input(|i| i.focused)
            || crate::order::drag_interrupted(ui, true);
        let mut policy = self.layout.resize_policy(viewport.max(0) as u32, 72);
        let total = self.layout.total_width_px();
        let mut edge = 0;
        let mut alive = false;
        for (i, &w) in widths.iter().enumerate() {
            if w == 0 {
                continue;
            }
            edge += w;
            if policy.mode == ResizeMode::ShiftNeighbour && edge == total as i32 {
                break;
            }
            // 水平捲動區的末欄只保留可見半邊，焦點框和輔助節點都不能超出視窗。
            let grip = s
                .rect((edge - 8, 1, if edge == total as i32 { 8 } else { 16 }, 43))
                .intersect(ui.clip_rect());
            if !grip.is_positive() {
                continue;
            }
            let id = ui.id().with(("column-grip", i));
            let r = ui
                .interact(grip, id, Sense::click_and_drag())
                .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            r.widget_info(|| {
                egui::WidgetInfo::slider(
                    r.enabled(),
                    f64::from(w),
                    format!("調整欄寬 · {}", labels[i]),
                )
            });
            if r.hovered() || r.has_focus() || r.dragged() {
                s.path(&[(edge, 11), (edge, 35)], 2., s.t.blue);
            }
            if interrupted || !r.enabled() {
                continue;
            }
            if r.clicked_by(PointerButton::Primary) {
                r.request_focus();
            }
            let step = if r.has_focus() && self.drag.is_none() {
                ui.input_mut(|input| {
                    i32::from(input.consume_key(egui::Modifiers::NONE, Key::ArrowRight))
                        - i32::from(input.consume_key(egui::Modifiers::NONE, Key::ArrowLeft))
                })
            } else {
                0
            };
            if (r.drag_started_by(PointerButton::Primary) || step != 0) && self.drag.is_none() {
                // 捲動表格縮到剛好容納內容為止。下一次拖曳會自動切回相鄰補償。
                if policy.mode == ResizeMode::GrowTotal {
                    let rest = total.saturating_sub(w as u32);
                    policy.min_px = 72.max((viewport.max(320) as u32).saturating_sub(rest));
                }
                let start = ui.input(|i| i.pointer.press_origin()).map(|p| p.x);
                if (step != 0 || start.is_some())
                    && let Ok(ticket) = self.layout.begin_resize(ColumnKey(i as u32 + 1), policy)
                {
                    self.drag = Some((i, ticket, start.unwrap_or_default(), id));
                    r.request_focus();
                }
            }
            let Some((owner, ticket, start, source)) = self.drag else {
                continue;
            };
            if owner != i || source != id {
                continue;
            }
            let released = r.drag_stopped_by(PointerButton::Primary);
            let delta = if step != 0 {
                ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                step * 8
            } else if (released || r.dragged_by(PointerButton::Primary))
                && let Some(p) = r.interact_pointer_pos()
            {
                ((p.x - start) / s.zoom).round() as i32
            } else {
                continue;
            };
            let Ok(preview) = self.layout.preview_resize(ticket, delta) else {
                continue;
            };
            if released || step != 0 {
                self.drag = None;
                if let Ok(Some(event)) = self.layout.finish_resize(ticket) {
                    self.resized = Some(event);
                    ui.ctx().request_repaint();
                    break;
                }
            } else {
                alive = true;
                let x = edge + preview.offset_px as i32;
                s.path(&[(x, 1), (x, self.height() - 42)], 2., s.t.blue);
            }
        }
        if !alive && let Some((_, t, _, _)) = self.drag.take() {
            self.layout.cancel_resize(t);
        }
    }
}
impl Sheet<'_> {
    /// <summary>表頭與資料共用欄寬，隱藏欄位後剩餘空間均分。座標為表頭左上角。</summary>
    pub fn table<const N: usize>(
        &self,
        origin: (i32, i32),
        widths: [i32; N],
        labels: &[&str; N],
        rows: &[[Cell<'_>; N]],
        state: &mut Table<N>,
    ) {
        self.draw_table(origin, widths, labels, rows, state, true);
    }
    /// <summary>單件表格與完整表格共用排序、表頭及資料列，只有分頁區按需保留。</summary>
    pub(crate) fn draw_table<const N: usize>(
        &self,
        origin: (i32, i32),
        widths: [i32; N],
        labels: &[&str; N],
        rows: &[[Cell<'_>; N]],
        state: &mut Table<N>,
        footer: bool,
    ) {
        if N == 0 {
            return;
        }
        let s = self;
        let t = self.t;
        let (left, top) = origin;
        // 自動排版使用零寬代表已隱藏欄。手動提供的欄寬在隱藏時仍保留為可分配空間。
        let mut widths = widths;
        for (w, col) in widths.iter_mut().zip(state.engine.columns()) {
            *w = (*w).clamp(if col.visible { 72 } else { 0 }, 4096);
        }
        let width = widths.iter().sum::<i32>().max(320);
        let count = state.pagination().page_size as i32;
        let height = 48 + count * 42;
        s.tile((left, top, width, height), 13, t.faint, t.line);
        s.tile(
            (left + 1, top + 45, width - 2, height - 47),
            11,
            t.paper,
            CLEAR,
        );
        for i in 0..=count {
            let y = top + 45 + i * 42;
            s.path(&[(left + 1, y), (left + width - 1, y)], 1., t.line);
        }
        let mut x = left + 13;
        let mut xs = [(0, 0); N];
        let columns = state.engine.columns();
        let extra = (width
            - widths
                .iter()
                .zip(columns)
                .filter(|(_, c)| c.visible)
                .map(|(w, _)| w)
                .sum::<i32>())
            / state.engine.visible_column_count() as i32;
        for (i, label) in labels.iter().enumerate() {
            if !state.engine.columns()[i].visible {
                continue;
            }
            let w = widths[i] + extra;
            xs[i] = (x, w);
            let sort = state.engine.sort_priority_of(i as u32 + 1);
            let max_label = w - if sort.is_some() { 52 } else { 22 };
            s.leading((x, top + 2, max_label, 42), label, 12.8, true, t.dim);
            if let Some((rank, dir)) = sort {
                let len =
                    s.ui.painter()
                        .layout_no_wrap((*label).into(), sized(s.ui, 12.8 * s.zoom, true), t.dim)
                        .size()
                        .x
                        / s.zoom;
                let a = x + (len.round() as i32).min(max_label) + 16;
                s.dot(a, top + 23, 10., t.chosen);
                s.text(
                    (a, top + 23),
                    C,
                    if dir == SortDirection::Asc {
                        "↑"
                    } else {
                        "↓"
                    },
                    13.,
                    true,
                    t.marked,
                );
                if rank > 1 {
                    s.text((a + 13, top + 23), L, &rank.to_string(), 11., true, t.blue);
                }
            }
            if s.click((x - 12, top + 1, w, 43), label) {
                state.sort(i, s.ui.input(|i| i.modifiers.shift));
            }
            x += w;
        }
        let indices = state.indices(rows);
        let p = state.pagination();
        for (i, &row) in indices[p.start_row..p.end_row].iter().enumerate() {
            for (cell, &(x, w)) in rows[row].iter().zip(&xs) {
                if w > 0 {
                    s.leading(
                        (x, top + 45 + i as i32 * 42, w - 20, 42),
                        &cell.text,
                        13.7,
                        false,
                        t.text,
                    );
                }
            }
        }
        if indices.is_empty() {
            s.text(
                (left + width / 2, top + height / 2 + 21),
                C,
                "沒有符合的資料",
                14.,
                true,
                t.dim,
            );
        }
        if !footer {
            return;
        }
        let mut index = p.page_index;
        if s.pagination(
            (left, top + height + 12),
            width,
            p.total_rows,
            p.page_size,
            &mut index,
        ) {
            state.engine.set_page_index(index);
        }
    }
    /// <summary>與表格共用的獨立分頁條。筆數縮減時先夾回有效頁，再處理上一頁或下一頁。</summary>
    fn pagination(
        &self,
        (left, y): (i32, i32),
        width: i32,
        rows: usize,
        size: usize,
        index: &mut usize,
    ) -> bool {
        let before = *index;
        let count = rows.div_ceil(size.max(1)).max(1);
        *index = (*index).min(count - 1);
        let s = self;
        let t = self.t;
        s.leading(
            (left, y, width - 134, 30),
            &format!("共  {}  筆  ·  第  {}  /  {}  頁", rows, *index + 1, count),
            12.5,
            false,
            t.dim,
        );
        let right = left + width;
        for (x, prev, label) in [(right - 128, true, "上一頁"), (right - 61, false, "下一頁")]
        {
            let b = (x, y, 61, 30);
            if if prev { *index > 0 } else { *index + 1 < count } {
                if s.button(b, label, false, 15) {
                    if prev {
                        *index -= 1;
                    } else {
                        *index += 1;
                    }
                }
            } else {
                s.tile(b, 15, t.neutral, CLEAR);
                s.text((x + 30, y + 15), C, label, 12.6, true, t.dim);
            }
        }
        before != *index
    }
}
impl crate::View<'_> {
    /// <summary>為任意清單提供分頁導覽。頁碼從零起算，零筆時停在第一頁。</summary>
    pub fn pagination(&mut self, rows: usize, page_size: usize, page: &mut usize) -> bool {
        self.block("pagination", 320., 30., |s, w| {
            s.pagination((0, 0), w, rows, page_size, page)
        })
    }
}
