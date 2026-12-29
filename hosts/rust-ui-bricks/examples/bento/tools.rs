use super::*;
use rust_ui_bricks::behavior::Placement;
use rust_ui_bricks::{Cell, Documents, Table};
const HEAD: [&str; 5] = ["航班編號", "航線", "航空", "耗時(分)", "票價"];
use super::content::DATA;
#[cfg(test)]
use super::content::Row;
pub(super) struct Tools {
    pub(super) table: Table<5>,
    search: String,
    rows: [[Cell<'static>; 5]; 8],
    pub(super) files: Documents<4>,
    pub(super) side: usize,
    promise: Option<(f64, bricks_tokens::NotificationId)>,
}
impl Tools {
    /// <summary>額外的文件列須併入可捲動高度。</summary>
    pub(super) fn extra_rows(&self) -> usize {
        self.files.len().saturating_sub(1)
    }

    /// <summary>固定五欄與四行分頁，首屏按票價從低至高排列。</summary>
    pub(super) fn new() -> Self {
        let mut table = Table::new(4);
        table.sort(4, false);
        let rows = DATA.map(|(code, dest, airline, minutes, fare)| {
            [
                Cell::text(code),
                Cell::text(format!("台北 → {dest}")),
                Cell::text(airline),
                Cell::number(minutes.into(), minutes.to_string()),
                Cell::number(fare, amount(fare, "¥")),
            ]
        });
        let mut model = Self {
            table,
            rows,
            search: String::new(),
            files: Default::default(),
            side: 0,
            promise: None,
        };
        model.sample();
        model
    }
    /// <summary>新增範例只登記中繼資料，從不向外傳輸檔案。</summary>
    fn sample(&mut self) -> bool {
        self.files
            .sample_pdf("NH852-boarding-pass.pdf", 184 * 1024)
            .is_ok()
    }
    /// <summary>欄位選單保留至少一欄，避免資料表失去可還原的入口。</summary>
    pub(super) fn columns(&mut self, ui: &mut egui::Ui) {
        self.table.columns(ui, &HEAD);
    }
    /// <summary>將航班改為兩行，排序、隱藏、分頁沿用桌面表格，切換尺寸不建立另一份結果。</summary>
    fn flight_list(&mut self, s: &Sheet<'_>, width: i32) {
        use rust_ui_bricks::list::SortDirection;
        let t = s.t;
        let span = width - 38;
        let mut visible = 0;
        let mut changed = None;
        for (i, label) in HEAD.iter().enumerate() {
            if !self.table.column_visible(i) {
                continue;
            }
            let col = visible % 3;
            let line = visible / 3;
            let r = (
                19 + col * (span + 6) / 3,
                123 + line * 40,
                (span + 6) / 3 - 6,
                34,
            );
            let response = s.hit(r, label, Sense::click());
            let sort = self.table.sort_priority(i);
            let hint = sort.map_or_else(String::new, |(rank, d)| {
                let arrow = if d == SortDirection::Asc {
                    "↑"
                } else {
                    "↓"
                };
                if rank == 1 {
                    arrow.to_owned()
                } else {
                    format!("{arrow}{rank}")
                }
            });
            let active = sort.is_some();
            let hint = if !active && (response.hovered() || response.has_focus()) {
                "↕"
            } else {
                &hint
            };
            s.tile(
                r,
                t.cards.control_radius(9),
                if active { t.chosen } else { t.faint },
                if response.hovered() { t.blue } else { t.line },
            );
            let name = ["航班", "航線", "航空", "耗時", "票價"][i];
            s.fitted(
                r,
                &format!("{name}{hint}"),
                13.,
                true,
                if active { t.marked } else { t.text },
            );
            s.ui.ctx().accesskit_node_builder(response.id, |node| {
                if let Some((rank, dir)) = sort {
                    let direction = if dir == SortDirection::Asc {
                        "升冪"
                    } else {
                        "降冪"
                    };
                    node.set_description(format!("{direction}，第 {rank} 順位"));
                }
            });
            if response.clicked() {
                response.request_focus();
                changed = Some(i);
            }
            visible += 1;
        }
        if let Some(i) = changed {
            self.table.sort(i, s.ui.input(|i| i.modifiers.shift));
        }
        let indices = self.table.indices(&self.rows);
        let page = self.table.pagination();
        for (i, &index) in indices[page.start_row..page.end_row].iter().enumerate() {
            let y = 208 + i as i32 * 70;
            let row = &self.rows[index];
            s.tile(
                (19, y, span, 64),
                t.cards.control_radius(10),
                t.faint,
                t.line,
            );
            let join = |fields: &[usize]| {
                fields
                    .iter()
                    .filter(|&&j| self.table.column_visible(j))
                    .map(|&j| {
                        if j == 3 {
                            format!("{} 分鐘", row[j].text)
                        } else {
                            row[j].text.to_string()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("  ·  ")
            };
            let fare = self.table.column_visible(4);
            let available = if fare { span - 82 } else { span - 20 };
            s.leading(
                (29, y + 4, available, 28),
                &join(&[0, 1]),
                13.,
                true,
                t.text,
            );
            if fare {
                s.text((width - 29, y + 18), R, &row[4].text, 14., true, t.marked);
            }
            s.leading(
                (29, y + 31, span - 20, 26),
                &join(&[2, 3]),
                13.,
                false,
                t.dim,
            );
        }
        if indices.is_empty() {
            s.text((width / 2, 332), C, "沒有符合的資料", 14., true, t.dim);
        }
        let mut current = page.page_index;
        if s.pagination(
            (19, 500),
            span,
            page.total_rows,
            page.page_size,
            &mut current,
        ) {
            self.table.set_page(current);
        }
    }
    /// <summary>重播時讀取表格引擎套用搜尋與排序之後的實際資料。</summary>
    #[cfg(test)]
    pub(super) fn rows(&mut self) -> Vec<Row> {
        self.table
            .indices(&self.rows)
            .into_iter()
            .map(|i| DATA[i])
            .collect()
    }
}
impl Gallery {
    /// <summary>資料表的輸入框保留框架原生選取、複製與輸入法處理，表頭可組合排序。</summary>
    pub(super) fn flights(&mut self, s: &mut Sheet<'_>, narrow: Option<i32>) {
        let t = s.t;
        let width = narrow.unwrap_or(665);
        let input = if narrow.is_some() { width - 128 } else { 210 };
        s.card((0, 0, width, if narrow.is_some() { 552 } else { 448 }));
        s.text(
            (19, 30),
            L,
            "TanStack Table · 航班與訂票比較表",
            16.5,
            true,
            t.text,
        );
        if narrow.is_some() {
            s.note(19, 50, "點欄名排序，按住 Shift 可加入多欄排序。");
        } else {
            s.note(19, 50, "點擊表頭單欄排序，按住");
            s.tile((160, 42, 45, 19), 4, CLEAR, t.edge);
            s.text((182, 51), C, "Shift", 11.5, false, t.dim);
            s.note(
                209,
                50,
                "支援多欄優先權排序，右側彈層以 Floating UI 箭頭精準定位。",
            );
        }
        s.tile((19, 71, input, 40), 14, t.faint, t.border);
        let area = s.rect((32, 83, input - 24, 23));
        let font = sized(s.ui, 13. * s.zoom, false);
        let r = s.ui.put(
            area,
            egui::TextEdit::singleline(&mut self.tools.search)
                .id_salt("航班搜尋")
                .hint_text(egui::RichText::new("篩選航班、航司或城市...").color(t.dim))
                .font(font)
                .margin(egui::Margin::ZERO)
                .frame(false)
                .text_color(t.text)
                .char_limit(80),
        );
        if r.changed() {
            self.tools.table.filter(&self.tools.search);
        }
        let button = if narrow.is_some() {
            (width - 105, 71, 86, 40)
        } else {
            (19, 119, 86, 40)
        };
        if s.button(button, "欄位顯隱", false, 14) {
            self.open(Panel::Columns);
        }
        if narrow.is_some() {
            self.tools.flight_list(s, width);
            return;
        }
        s.table(
            (19, 171),
            [113, 179, 113, 109, 113],
            &HEAD,
            &self.tools.rows,
            &mut self.tools.table,
        );
    }
    /// <summary>驗證拖放位置及類型，視清單長度推移下方卡片，防止彼此重疊。</summary>
    pub(super) fn utilities(&mut self, s: &mut Sheet<'_>) {
        let t = s.t;
        let extra = 50 * self.tools.files.len().saturating_sub(1) as i32;
        s.card((0, 0, 459, 318 + extra));
        s.text(
            (19, 30),
            L,
            "React Dropzone · 行程憑證上傳",
            16.5,
            true,
            t.text,
        );
        s.note(
            19,
            51,
            "只收 PDF 或 PNG，檔案留在本機（對應 Rust DropzoneEngine）。",
        );
        let drop = s.drop_zone(
            (19, 72, 421, 113),
            "拖曳機票 PDF / PNG 至此，或點擊新增範例憑證",
            &mut self.tools.files,
        );
        if drop.accepted > 0 {
            self.notify(s.ui.ctx(), "檔頭通過，已加入本機清單");
        }
        if drop.rejected > 0 {
            self.notify(s.ui.ctx(), "檔案格式、數量或大小不符");
        }
        let add = drop.clicked;
        if (s.button((19, 197, 100, 30), "加入合法憑證", false, 15) || add) && !self.tools.sample()
        {
            self.notify(s.ui.ctx(), "最多可加入四份憑證");
        }
        s.tile((127, 197, 134, 30), 15, mix(t.paper, t.danger, 0.10), CLEAR);
        s.text((194, 212), C, "模擬惡意 SVG 攔截", 12.6, true, t.danger);
        if s.click((127, 197, 134, 30), "模擬惡意 SVG 攔截")
            && self
                .tools
                .files
                .add_bytes("denied.svg", b"<svg></svg>".as_slice().into())
                .is_err()
        {
            self.notify(s.ui.ctx(), "已拒絕 SVG，僅接受 PDF 與 PNG");
        }
        s.document_rows((19, 251, 421, 50 + extra), &mut self.tools.files);
        super::trip::next_gap(s);
        self.floating(s, 335 + extra);
    }
    /// <summary>將展廳座標轉為引擎的整數矩形，以回傳的位置繪製箭頭，按鈕切換首選方向。</summary>
    fn floating(&mut self, s: &Sheet<'_>, y: i32) {
        let t = s.t;
        s.card((0, y, 459, 310));
        s.text(
            (19, y + 30),
            L,
            "Floating UI 箭頭定位 × Sonner 堆疊通知",
            16.6,
            true,
            t.text,
        );
        s.note(
            19,
            y + 50,
            "即時演算 offset ／ flip ／ shift ／ arrow，並體驗懸停展開的",
        );
        s.note(19, y + 68, "Sonner 通知堆疊。");
        s.tile((19, y + 89, 421, 112), 14, t.faint, t.line);
        if s.button((192, y + 130, 75, 30), "錨點元素", true, 15) {
            self.tools.side = (self.tools.side + 1) % 4;
        }
        let side = self.tools.side;
        let preferred = [
            Placement::TopCenter,
            Placement::BottomCenter,
            Placement::LeftCenter,
            Placement::RightCenter,
        ][side];
        if let Some(plan) = rust_ui_bricks::tooltip_plan(
            (192, y + 130, 75, 30),
            (10, y + 75, 439, 141),
            (if side < 2 { 197 } else { 162 }, 31),
            preferred,
        ) {
            let placement = plan.placement;
            let flip = if plan.flipped { "flipped" } else { "flip ok" };
            let label = if side < 2 {
                format!(
                    "{placement:?} · arrow {}px · {flip}",
                    plan.arrow.center_offset_px
                )
            } else {
                format!("{placement:?} · {flip}")
            };
            s.tooltip(plan, &label);
        }
        for (i, label) in ["上方", "下方", "左側", "右側"].iter().enumerate() {
            if s.button((19 + i as i32 * 62, y + 213, 58, 40), label, false, 14) {
                self.tools.side = i;
            }
        }
        s.tile((19, y + 261, 127, 30), 15, t.chosen, CLEAR);
        s.text((82, y + 276), C, "Sonner Promise", 12.4, true, t.marked);
        let now = s.ui.input(|i| i.time);
        if s.click((19, y + 261, 127, 30), "模擬非同步通知") {
            if self.tools.promise.is_none() {
                self.tools.promise = self.toast.pending("正在核對行程…").map(|id| (now + 1., id));
            }
            s.ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        if let Some((time, id)) = self.tools.promise
            && time <= now
        {
            self.tools.promise = None;
            self.toast.finish(id, true, "行程確認完成");
        }
        if s.button((154, y + 261, 116, 30), "連發 3 筆堆疊", false, 15) {
            for msg in ["票價已更新", "座位確認完成", "已備妥登機憑證"] {
                self.notify(s.ui.ctx(), msg);
            }
        }
    }
}
