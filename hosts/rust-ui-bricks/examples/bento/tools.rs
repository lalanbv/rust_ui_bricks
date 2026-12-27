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
    pub(super) fn flights(&mut self, s: &mut Sheet<'_>) {
        let t = s.t;
        s.card((0, 0, 665, 448));
        s.text(
            (19, 30),
            L,
            "TanStack Table · 航班與訂票比較表",
            16.5,
            true,
            t.text,
        );
        s.note(19, 50, "點擊表頭單欄排序，按住");
        s.tile((160, 42, 45, 19), 4, CLEAR, t.edge);
        s.text((182, 51), C, "Shift", 11.5, false, t.dim);
        s.note(
            209,
            50,
            "支援多欄優先權排序，右側彈層以 Floating UI 箭頭精準定位。",
        );
        s.tile((19, 71, 210, 40), 14, CLEAR, t.edge);
        let area = s.rect((32, 83, 186, 23));
        let font = sized(s.ui, 13. * s.zoom, false);
        let r = s.ui.put(
            area,
            egui::TextEdit::singleline(&mut self.tools.search)
                .id_salt("航班搜尋")
                .hint_text(egui::RichText::new("篩選航班、航司或城市...").color(t.edge))
                .font(font)
                .margin(egui::Margin::ZERO)
                .frame(false)
                .text_color(t.text)
                .char_limit(80),
        );
        if r.changed() {
            self.tools.table.filter(&self.tools.search);
        }
        if s.button((19, 119, 86, 40), "欄位顯隱", false, 14) {
            self.open(Panel::Columns);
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
