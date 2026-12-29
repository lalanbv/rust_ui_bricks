//! 展廳的圖示筆畫與行程插畫。與自動分欄共用可重排的日程卡。
use crate::{Icon, OrderEvent, Slide, View, behavior::SortableEngine, skin::*};
use egui::{FontId, Sense};

/// <summary>內建四色插畫或使用目前品牌色的通用圖示。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgendaIcon {
    Coffee,
    Museum,
    Bicycle,
    Sunset,
    Symbol(Icon),
}

/// <summary>行程資料由業務識別查詢，拖動期間時間、圖示和說明一起移動。</summary>
#[derive(Clone, Copy, Debug)]
pub struct AgendaItem<'a> {
    pub time: &'a str,
    pub title: &'a str,
    pub detail: &'a str,
    pub icon: AgendaIcon,
}

/// <summary>為四段行程繪製不同漸層和活動符號。</summary>
fn activity(s: &Sheet<'_>, x: i32, y: i32, icon: AgendaIcon) {
    let (a, b) = match icon {
        AgendaIcon::Coffee => (0xfb923c, 0xea580c),
        AgendaIcon::Museum => (0x818cf8, 0x4f46e5),
        AgendaIcon::Bicycle => (0x34d399, 0x059669),
        AgendaIcon::Sunset => (0xfb7185, 0xe11d48),
        AgendaIcon::Symbol(symbol) => {
            s.tile(
                (x - 20, y - 20, 40, 40),
                s.t.cards.control_radius(12),
                s.t.chosen,
                CLEAR,
            );
            symbol.draw(s, x, y, s.t.marked);
            return;
        }
    };
    s.tile((x - 20, y - 20, 40, 40), 12, hex(a), CLEAR);
    for j in 0..20 {
        s.tile(
            (x - 20, y - 20 + j, 40, 40 - j),
            12,
            mix(hex(a), hex(b), j as f32 / 19.),
            CLEAR,
        );
    }
    let ink = hex(0x314051);
    match icon {
        AgendaIcon::Coffee => {
            s.ring(x + 6, y, 4., 1.9, WHITE);
            s.tile((x - 8, y - 4, 14, 10), 4, hex(0xffedd5), CLEAR);
            s.tile((x - 7, y - 4, 12, 4), 2, hex(0x854321), CLEAR);
            s.path(&[(x - 9, y + 6), (x + 9, y + 6)], 1.8, WHITE);
            s.path(&[(x, y - 6), (x - 2, y - 9), (x, y - 11)], 1., WHITE);
        }
        AgendaIcon::Museum => {
            s.fill(
                &[(x - 10, y - 4), (x, y - 10), (x + 10, y - 4)],
                hex(0xfbf4df),
            );
            for j in [-7, -2, 3, 7] {
                s.path(&[(x + j, y - 3), (x + j, y + 7)], 2.3, hex(0xe6dfcb));
            }
            s.path(&[(x - 10, y + 8), (x + 10, y + 8)], 2., WHITE);
        }
        AgendaIcon::Bicycle => {
            for k in [-6, 6] {
                s.ring(x + k, y + 4, 4., 1.4, ink);
            }
            s.path(
                &[
                    (x - 6, y + 4),
                    (x - 2, y - 3),
                    (x + 4, y - 3),
                    (x, y + 4),
                    (x - 6, y + 4),
                    (x, y + 4),
                    (x - 3, y - 6),
                    (x - 5, y - 6),
                ],
                1.3,
                ink,
            );
            s.path(&[(x + 6, y + 4), (x + 4, y - 6), (x + 7, y - 6)], 1.3, ink);
        }
        _ => {
            s.tile((x - 9, y - 9, 18, 18), 1, hex(0xfda75b), WHITE);
            s.dot(x, y - 1, 4.5, hex(0xffed88));
            s.fill(
                &[
                    (x - 8, y + 7),
                    (x - 5, y + 1),
                    (x + 1, y + 4),
                    (x + 8, y - 2),
                    (x + 8, y + 7),
                ],
                hex(0x97554e),
            );
        }
    }
}

/// <summary>保留標題和說明，最後一列之後保留底邊，不再加一筆列距。</summary>
fn height(rows: usize) -> i32 {
    83 + rows as i32 * 75
}
impl Sheet<'_> {
    /// <summary>拖動時只顯示預覽順序，放開才提交。鍵盤用空白鍵取放，退出鍵取消。</summary>
    pub fn agenda_card<'a, const N: usize>(
        &self,
        at: (i32, i32),
        width: i32,
        title: &str,
        order: &mut SortableEngine<N>,
        mut item: impl FnMut(u64) -> AgendaItem<'a>,
    ) -> OrderEvent {
        let len = order.preview_slice().len();
        if len == 0 || width < 200 {
            order.cancel();
            return OrderEvent::default();
        }
        let (x, y) = at;
        let t = self.t;
        let compact = width < 330;
        let inset = if compact { 11 } else { 19 };
        self.card((x, y, width, height(len)));
        self.leading(
            (x + inset, y + 16, width - inset * 2 - 82, 34),
            title,
            18.,
            true,
            t.text,
        );
        self.bounded(
            (x + width - inset - 78, y + 21, 78, 28),
            &format!("{len}  個安排"),
            sized(self.ui, 12.4 * self.zoom, false),
            t.dim,
            R,
        );
        let hint = if compact {
            "拖曳把手或用空白鍵與上下鍵排序"
        } else {
            "拖曳右側把手或按 Space＋↑↓ 調整順序"
        };
        self.leading(
            (x + inset, y + 41, width - inset * 2, 28),
            hint,
            12.3,
            false,
            t.dim,
        );
        let left = x + inset + 58;
        let w = width - inset * 2 - 58;
        self.sortable((left, y + 75, w, 65), order, |id, cy, _| {
            let row = item(id);
            self.bounded(
                (x + inset, cy - 14, 54, 28),
                row.time,
                FontId::monospace(13.3 * self.zoom),
                t.dim,
                L,
            );
            // 窄欄先讓出圖示寬度。時間和把手各有自己的空間，長文只縮略顯示，保留完整輔助文字。
            let offset = if compact {
                12
            } else {
                activity(self, left + 33, cy, row.icon);
                65
            };
            let line = |dy| (left + offset, cy + dy, w - offset - 58, 26);
            self.leading(line(-23), row.title, 14.5, true, t.text);
            self.leading(line(0), row.detail, 12.3, false, t.dim);
            let b = (left + 1, cy - 31, w - 60, 63);
            // 同名項目和重排後的焦點以資料識別區隔，且不佔用排序把手。
            let key = self.ui.id().with((self.key, "agenda-item", x, y, id));
            let r = self.hit_with_id(b, row.title, Sense::click(), key);
            self.ui.ctx().accesskit_node_builder(r.id, |n| {
                n.set_description(format!("{} {}", row.time, row.detail))
            });
            if r.hovered() {
                self.tile(b, 9, t.blue.gamma_multiply(0.07), CLEAR);
            }
            r.clicked()
        })
    }

    /// <summary>繪製可點擊的封面卡，內建風景和應用提供的自訂紋理均沿用輪播資料。</summary>
    pub fn cover_card(&self, at: (i32, i32), width: i32, slide: &Slide<'_>) -> bool {
        if width < 80 {
            return false;
        }
        let (x, y) = at;
        let b = (x, y, width, 101);
        self.card(b);
        self.cover((x + 1, y + 8, width - 2, 93), slide.cover);
        let sub = if slide.caption.is_empty() {
            0
        } else {
            (width * 2 / 5).min(124)
        };
        self.leading(
            (x + 10, y + 67, width - 23 - sub, 28),
            slide.title,
            13.,
            true,
            WHITE,
        );
        self.bounded(
            (x + width - 13 - sub, y + 67, sub, 28),
            slide.caption,
            sized(self.ui, 12. * self.zoom, true),
            WHITE,
            R,
        );
        // 篩選後同一格可能已由另一個目的地取代，舊按壓不能套用到新標題。
        let id = self.ui.id().with((self.key, x, y, slide.title));
        let response = self.hit_with_id(b, slide.title, Sense::click(), id);
        if !slide.caption.is_empty() {
            self.ui.ctx().accesskit_node_builder(id, |node| {
                node.set_description(slide.caption);
            });
        }
        if response.hovered() {
            self.tile(b, 9, self.t.blue.gamma_multiply(0.07), CLEAR);
        }
        response.clicked()
    }
}

impl View<'_> {
    /// <summary>依目前欄寬排版，回傳點擊的業務鍵或本次是否提交新順序。空集合不預留卡片。</summary>
    pub fn agenda_card<'a, const N: usize>(
        &mut self,
        title: &str,
        order: &mut SortableEngine<N>,
        item: impl FnMut(u64) -> AgendaItem<'a>,
    ) -> OrderEvent {
        let rows = order.preview_slice().len();
        if rows == 0 {
            order.cancel();
            return OrderEvent::default();
        }
        self.block(
            "agenda-card",
            self.ui.available_width().max(240.),
            height(rows) as f32,
            |s, w| s.agenda_card((0, 0), w, title, order, item),
        )
    }

    /// <summary>用於圖文入口或目的地清單。可以搭配 grid 自動換行。</summary>
    pub fn cover_card(&mut self, slide: &Slide<'_>) -> bool {
        self.block(
            "cover-card",
            self.ui.available_width().max(166.),
            101.,
            |s, w| s.cover_card((0, 0), w, slide),
        )
    }
}
