//! 不需要指定座標的自動排版入口。每個容器透過自己的識別隔離輸入及焦點。
use crate::{DateEvent, skin::*};
use bricks_behavior::{CalendarEngine, OtpEngine, SeatMapEngine};
use egui::{RichText, Sense, Stroke, Ui, vec2};
use std::{hash::Hash, ops::RangeInclusive};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(usize)]
pub enum Theme {
    #[default]
    Frost,
    Nordic,
    Midnight,
    Plum,
}
impl Theme {
    pub const ALL: [Self; 4] = [Self::Frost, Self::Nordic, Self::Midnight, Self::Plum];
    /// <summary>取得本機預設色盤。</summary>
    pub fn palette(self) -> Palette {
        Palette::new(self as usize)
    }
}
/// <summary>一般頁面始終選中預設主題之一。工作區可暫時覆寫已存外觀，返回設定頁後重設。</summary>
pub(crate) trait ThemeTarget {
    /// <summary>自訂工作區外觀可讓預設主題全部不勾選。</summary>
    fn selected(&self) -> Option<Theme>;
    /// <summary>點擊當幀只改變下一幀的選擇。</summary>
    fn select(&mut self, next: Theme);
}
impl ThemeTarget for Theme {
    /// <summary>取得獨立頁面的目前主題。</summary>
    fn selected(&self) -> Option<Theme> {
        Some(*self)
    }
    /// <summary>寫回應用提供的主題變數。</summary>
    fn select(&mut self, next: Theme) {
        *self = next;
    }
}
impl ThemeTarget for Option<Theme> {
    /// <summary>沒有暫時選擇時沿用工作區色盤。</summary>
    fn selected(&self) -> Option<Theme> {
        *self
    }
    /// <summary>暫時切換不寫入設定檔。</summary>
    fn select(&mut self, next: Theme) {
        *self = Some(next);
    }
}
pub struct View<'a> {
    pub(crate) ui: &'a mut Ui,
    pub(crate) theme: &'a mut dyn ThemeTarget,
    pub(crate) t: Palette,
}
/// <summary>本幀的方向、對比及字級共同來自正式發布，舊版入口沿用原生配置。</summary>
#[derive(Clone, Copy)]
pub(crate) struct ControlAppearance {
    pub rtl: bool,
    pub contrast: bool,
    pub scale: f32,
}

impl<'a> View<'a> {
    /// <summary>在建立浮層之前讀取，避免獨立彈窗遺失來源環境。</summary>
    pub(crate) fn control_appearance(&self) -> ControlAppearance {
        #[cfg(feature = "settings")]
        if let Some(colors) = self.t.published {
            let e = colors.environment;
            return ControlAppearance {
                rtl: e.direction == bricks_tokens::Direction::Rtl,
                contrast: e.high_contrast || e.forced_colors,
                scale: f32::from(e.normalized_scale_percent()) / 100.,
            };
        }
        ControlAppearance {
            rtl: self.ui.layout().prefer_right_to_left(),
            contrast: false,
            scale: 1.,
        }
    }
    /// <summary>在現有原生面板內掛載元件。字型只需在視窗建立時註冊一次。</summary>
    pub fn new(ui: &'a mut Ui, theme: &'a mut Theme) -> Self {
        let t = theme.palette();
        Self::using(ui, theme, t)
    }
    /// <summary>由呼叫端提供已解析外觀，避免用預設色覆寫工作區明暗狀態。</summary>
    pub(crate) fn using(ui: &'a mut Ui, theme: &'a mut dyn ThemeTarget, t: Palette) -> Self {
        ui.style_mut().visuals = t.visuals();
        // 子區域可以再減少動效，但換色不能解除父層要求。作用域結束後由 egui 還原原樣式。
        if t.reduce_in_scope() {
            ui.style_mut().animation_time = 0.;
        }
        ui.spacing_mut().item_spacing = t.cards.spacing();
        Self { ui, t, theme }
    }
    /// <summary>供自訂控制項讀取此區域生效的動效限制，包含父層、發布主題及可讀的系統偏好。</summary>
    pub fn reduced_motion(&self) -> bool {
        self.ui.style().animation_time <= 0. || self.t.reduced_motion()
    }
    /// <summary>只限制此區域的裝飾動效。傳入 false 沿用上層偏好，兩種狀態保留相同的控制項識別。</summary>
    pub fn with_reduced_motion<R>(
        &mut self,
        reduce: bool,
        content: impl FnOnce(&mut View<'_>) -> R,
    ) -> R {
        let t = self.t;
        let theme = &mut *self.theme;
        // 只調整動效，不重新建立色盤，保留宿主在父層自訂的字級和間距。
        self.ui
            .scope(|ui| {
                if reduce {
                    ui.style_mut().animation_time = 0.;
                }
                content(&mut View { ui, t, theme })
            })
            .inner
    }
    /// <summary>已有自訂元件或需要更細緻的版面時，可直接使用目前的宿主區域。</summary>
    pub fn native(&mut self) -> &mut Ui {
        self.ui
    }
    /// <summary>讀取本幀一致的色盤。選擇新主題會在下一幀整頁切換。</summary>
    pub fn palette(&self) -> Palette {
        self.t
    }
    /// <summary>只在指定區域套用品牌色，不會改動同頁其他卡片或儲存中的主題。</summary>
    pub fn styled<R>(&mut self, palette: Palette, content: impl FnOnce(&mut View<'_>) -> R) -> R {
        let theme = &mut *self.theme;
        self.ui
            .scope(|ui| content(&mut View::using(ui, theme, palette)))
            .inner
    }
    /// <summary>根據可用寬度自動折行，無需自行處理斷點。索引是資料的原始順序。</summary>
    pub fn grid(
        &mut self,
        count: usize,
        min_width: f32,
        mut item: impl FnMut(usize, &mut View<'_>),
    ) {
        if count == 0 {
            return;
        }
        let gap = self.ui.spacing().item_spacing.x;
        let per_row = (((self.ui.available_width() + gap) / (min_width.max(80.) + gap)).floor()
            as usize)
            .clamp(1, count);
        let t = self.t;
        let theme = &mut *self.theme;
        for start in (0..count).step_by(per_row) {
            self.ui.columns(per_row, |columns| {
                for (index, ui) in columns.iter_mut().enumerate().take(count - start) {
                    let i = start + index;
                    ui.push_id(i, |ui| {
                        item(i, &mut View { ui, theme, t });
                    });
                }
            });
        }
    }
    /// <summary>以顯式穩定鍵識別卡片，內容自行決定高度。陰影、內距及圓角跟隨目前設計。</summary>
    pub fn card<R>(&mut self, id: impl Hash, content: impl FnOnce(&mut View<'_>) -> R) -> R {
        self.card_with_inset(id, self.t.cards.inset(), content)
    }
    /// <summary>適合紀錄、工具和表單分組的緊湊卡片。沿用相同的材質及密度，不改變內部控制項的尺寸。</summary>
    pub fn compact_card<R>(
        &mut self,
        id: impl Hash,
        content: impl FnOnce(&mut View<'_>) -> R,
    ) -> R {
        self.card_with_inset(id, self.t.cards.inset() / 2 + 3, content)
    }
    /// <summary>只量測一次內容，兩種內距均使用同一個原生背景。</summary>
    fn card_with_inset<R>(
        &mut self,
        id: impl Hash,
        inset: i8,
        content: impl FnOnce(&mut View<'_>) -> R,
    ) -> R {
        let t = self.t;
        let theme = &mut *self.theme;
        self.ui
            .push_id(id, |ui| {
                // 先保留背景圖層。內容量測完成後才知道高度，回填外框不會重跑回呼或覆蓋文字。
                let backdrop = ui.painter().add(egui::Shape::Noop);
                let card = egui::Frame::NONE.inner_margin(inset).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    content(&mut View { ui, t, theme })
                });
                ui.painter()
                    .set(backdrop, t.card_shape(ui, card.response.rect, 1.));
                card.inner
            })
            .inner
    }
    /// <summary>畫面主標題。</summary>
    pub fn heading(&mut self, label: &str) {
        let size = if self.ui.available_width() < 480. {
            24.
        } else {
            28.
        };
        self.typography(label, size, true, self.t.text);
    }
    /// <summary>卡片標題。</summary>
    pub fn title(&mut self, label: &str) {
        // 標題採用與分區圖示同一色彩。另量測文字區域，長文仍可折行，標記只跟隨第一行。
        let t = self.t;
        let scale = self.control_appearance().scale;
        let rtl = self.control_appearance().rtl;
        egui::Frame::NONE
            .inner_margin(if rtl {
                egui::Margin {
                    right: 12,
                    ..Default::default()
                }
            } else {
                egui::Margin {
                    left: 12,
                    ..Default::default()
                }
            })
            .show(self.ui, |ui| {
                let r = ui
                    .add(
                        egui::Label::new(
                            RichText::new(label)
                                .font(sized(ui, 17. * scale, true))
                                .color(t.text),
                        )
                        .wrap(),
                    )
                    .rect;
                let x = if rtl { r.right() + 8. } else { r.left() - 12. };
                let h = (16. * scale).min(r.height());
                let y = r.top() + (r.height().min(23. * scale) - h).max(0.) / 2.;
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(egui::pos2(x, y), vec2(4., h)),
                    t.cards.control_radius(2),
                    t.blue,
                );
            });
    }
    /// <summary>支援中英文自動換行的正文。</summary>
    pub fn label(&mut self, label: &str) {
        self.typography(label, 14., false, self.t.text);
    }
    /// <summary>次要資訊與說明。</summary>
    pub fn note(&mut self, label: &str) {
        self.typography(label, 13., false, self.t.dim);
    }
    /// <summary>以強調色顯示當前關鍵指標。</summary>
    pub fn metric(&mut self, value: &str) {
        self.typography(value, 27., true, self.t.blue);
    }
    /// <summary>依字型實際尺寸設定文字，長標題採用段落換行。</summary>
    pub(crate) fn typography(&mut self, label: &str, size: f32, bold: bool, color: Ink) {
        let size = size * self.control_appearance().scale;
        self.ui.add(
            egui::Label::new(
                RichText::new(label)
                    .font(sized(self.ui, size, bold))
                    .color(color),
            )
            .wrap(),
        );
    }
    /// <summary>保留自動配置的區域，再把繪製及命中測試委派給展廳共用的元件。</summary>
    pub(crate) fn block<R>(
        &mut self,
        key: &'static str,
        width: f32,
        height: f32,
        draw: impl FnOnce(&Sheet<'_>, i32) -> R,
    ) -> R {
        let t = self.t;
        let id = self.ui.next_auto_id();
        self.ui
            .push_id(id, |ui| {
                let available = ui.available_width().max(1.);
                let natural = if width > 0. { width } else { available };
                let zoom = (available / natural).min(1.);
                let (area, _) =
                    ui.allocate_exact_size(vec2(available, height * zoom), Sense::hover());
                let origin = area.min + vec2((available - natural * zoom) * 0.5, 0.);
                draw(
                    &Sheet {
                        ui,
                        origin,
                        zoom,
                        t,
                        key,
                    },
                    natural.floor() as i32,
                )
            })
            .inner
    }
    /// <summary>整行主要動作，點擊或鍵盤觸發時回傳真值。</summary>
    pub fn button(&mut self, label: &str) -> bool {
        self.block("button", 0., 44., |s, w| {
            s.button((0, 0, w, 44), label, true, 14)
        })
    }
    /// <summary>整行開關。</summary>
    pub fn switch(&mut self, label: &str, on: &mut bool) -> bool {
        self.block("switch", 0., 36., |s, w| s.switch((0, 0, w, 36), label, on))
    }
    /// <summary>日曆、分段選項及步進器共用工作區目前發布的表面、文字和選取色。</summary>
    pub(crate) fn control_palette(&self) -> bricks_tokens::palette::SemanticPalette {
        self.t.semantic()
    }
    /// <summary>沿用同一個按需適配器。縮窄時改為直排，選項索引與鍵盤焦點不變。</summary>
    pub fn segmented_control(
        &mut self,
        label: &str,
        state: &mut bricks_components::SegmentState<'_>,
    ) -> Result<bool, bricks_components::EditError> {
        let before = state.selected();
        for c in self.adjust(state.editor(label)) {
            state.update(c)?;
        }
        Ok(before != state.selected())
    }
    /// <summary>可自訂步距的人數或數量欄位。小於或大於合法格點時不會重複送出。</summary>
    pub fn number_stepper(
        &mut self,
        state: &mut bricks_components::NumberState<'_>,
    ) -> Result<bool, bricks_components::EditError> {
        let before = state.value();
        for c in self.adjust(state.editor()) {
            state.update(c)?;
        }
        Ok(before != state.value())
    }
    /// <summary>使用桌面字型、圓角與語義色。長按和快速點按的判斷由適配器負責。</summary>
    fn adjust(
        &mut self,
        editor: bricks_components::AdjustEditor<'_>,
    ) -> Vec<bricks_components::Adjustment> {
        let pal = self.control_palette();
        let face = sized(self.ui, 1., true);
        bricks_egui::adjust_with_palette(
            self.ui,
            &pal,
            editor,
            face,
            self.t.cards.control_radius(9),
        )
        .1
    }
    /// <summary>分段單選，索引由應用持有。</summary>
    pub fn segments(&mut self, labels: &[&str], current: &mut usize) -> bool {
        self.segments_with_id(self.ui.next_auto_id().with("segments"), labels, current)
    }
    /// <summary>跨頁導覽傳入視窗內唯一且不隨頁面變動的群組識別。一般卡片可直接使用 segments。</summary>
    pub fn segments_with_id(
        &mut self,
        group: egui::Id,
        labels: &[&str],
        current: &mut usize,
    ) -> bool {
        if labels.is_empty() {
            return false;
        }
        // 短分類用同一列呈現。確實需要折行時平分各列，避免最後一項單獨撐滿整行。
        let minimum = if labels.iter().all(|v| v.chars().count() <= 3) {
            56.
        } else {
            70.
        };
        let capacity = (self.ui.available_width() / minimum).floor().max(1.) as usize;
        let per = labels.len().div_ceil(labels.len().div_ceil(capacity));
        // 同一組只配置一個識別範圍，選項跨列後焦點仍綁定原索引。
        let rows = labels.len().div_ceil(per) as i32;
        let height = rows * 44 - 4;
        self.block("segments", 0., height as f32, |s, w| {
            s.segmented_rows((0, 0, w, 40), labels, current, per, group)
        })
    }
    /// <summary>帶標題的數值選擇，可由鍵盤及滑鼠調整。</summary>
    pub fn slider(
        &mut self,
        label: &str,
        value: &mut i32,
        range: RangeInclusive<i32>,
        step: i32,
    ) -> bool {
        self.note(&format!("{label}　{value}"));
        self.block("slider", 0., 32., |s, w| {
            s.slider((0, 0, w, 32), label, value, range, step)
        })
    }
    /// <summary>帶標題、上下界和加減鍵的整數步進器。</summary>
    pub fn stepper(&mut self, label: &str, value: &mut i32, range: RangeInclusive<i32>) -> bool {
        self.block("stepper", 0., 36., |s, w| {
            let width = if w >= 200 { 112 } else { w };
            if w > width {
                s.leading((0, 0, w - width - 6, 36), label, 13., true, s.t.text);
            }
            s.stepper((w - width, 3, width, 30), label, value, range)
        })
    }
    /// <summary>輸入碼格數來自狀態，輸入完成的那一幀回傳真值。</summary>
    pub fn code<const N: usize>(&mut self, otp: &mut OtpEngine<N>) -> bool {
        self.block("code", otp.slot_count() as f32 * 48., 54., |s, _| {
            s.code((4, 4), otp)
        })
    }
    /// <summary>單一套件直接嵌入單日月曆。回傳真表示正式日期變更。</summary>
    pub fn date_picker(
        &mut self,
        label: &str,
        state: &mut bricks_components::DateState,
    ) -> Result<bool, bricks_components::EditError> {
        self.dates(label, state)
    }
    /// <summary>區間月曆保留正式值直到完整選取，按退出鍵或標題取消按鈕復原草稿。</summary>
    pub fn date_range_picker(
        &mut self,
        label: &str,
        state: &mut bricks_components::DateRangeState,
    ) -> Result<bool, bricks_components::EditError> {
        self.dates(label, state)
    }
    /// <summary>工作區、自訂作用域及展廳共用當前色盤。使用按需套件的原生輸入與繪製。</summary>
    fn dates<const RANGE: bool>(
        &mut self,
        label: &str,
        state: &mut bricks_components::CalendarState<RANGE>,
    ) -> Result<bool, bricks_components::EditError> {
        let t = self.t;
        let pal = self.control_palette();
        let face = sized(self.ui, 1., true);
        let (_, changes) =
            bricks_egui::calendar_with_palette(self.ui, &pal, label, state, face, |ui, rect| {
                ui.painter().add(t.card_shape(ui, rect, 1.));
            });
        let before = state.confirmed();
        for change in changes {
            state.update(change)?;
        }
        Ok(before != state.confirmed())
    }
    /// <summary>單日或區間日曆，支援核心中的禁用星期和日期邊界。</summary>
    pub fn calendar(&mut self, calendar: &mut CalendarEngine) -> DateEvent {
        let width = self.ui.available_width().clamp(246., 480.);
        self.block("calendar", width, 288., |s, w| s.calendar_in(w, calendar))
    }
    /// <summary>由呼叫端提供封面與文字，保留可受控的選取索引。可與其他元件雙向連動。</summary>
    pub fn carousel(&mut self, slides: &[crate::Slide<'_>], selected: &mut usize) -> bool {
        if slides.is_empty() {
            return false;
        }
        self.block("carousel", 411., 259., |s, _| {
            s.carousel(0, slides, selected)
        })
    }
    /// <summary>可互動趨勢圖。空資料不繪製，點選時回傳最接近的樣本索引。</summary>
    pub fn trend(&mut self, values: &[i64]) -> Option<usize> {
        if values.is_empty() {
            return None;
        }
        self.block("trend", 0., 98., |s, w| {
            s.trend((11, 10, (w - 22).max(1), 66), values)
        })
    }
    /// <summary>按座位引擎的行列與狀態產生可選矩陣，名稱由業務提供。回傳這次變更的位置。</summary>
    pub fn seats<const ROWS: usize, const COLS: usize>(
        &mut self,
        seats: &mut SeatMapEngine<ROWS, COLS>,
        name: impl Fn(usize, usize) -> String,
    ) -> Option<(usize, usize)> {
        if ROWS == 0 || COLS == 0 {
            return None;
        }
        self.block("seats", COLS as f32 * 46., ROWS as f32 * 41., |s, _| {
            let mut action = None;
            for row in 0..ROWS {
                for col in 0..COLS {
                    if let Some(cell) = seats.cell(row, col)
                        && s.seat(
                            (3 + col as i32 * 46, 3 + row as i32 * 41, 40, 35),
                            &name(row, col),
                            cell.state,
                        )
                        && seats.toggle_seat(row, col).is_ok()
                    {
                        action = Some((row, col));
                    }
                }
            }
            action
        })
    }
}
impl View<'_> {
    /// <summary>圓角文字欄位。完整編輯、組字和鍵盤選取由原生宿主執行。</summary>
    pub fn input(&mut self, id: impl Hash, hint: &str, value: &mut String) -> bool {
        self.input_response(self.ui.make_persistent_id(id), hint, value, false)
            .changed()
    }
    /// <summary>帶明確輸入焦點的文字欄位，讓應用可接入組字緩衝區與錯誤提示。</summary>
    pub fn input_response(
        &mut self,
        id: egui::Id,
        hint: &str,
        value: &mut String,
        invalid: bool,
    ) -> egui::Response {
        self.text_editor(id, hint, egui::TextEdit::singleline(value), invalid)
    }
    /// <summary>為單行欄位提供持續可見的標題。標題與焦點使用同一區域的配色。</summary>
    pub fn labeled_input(
        &mut self,
        id: egui::Id,
        title: &str,
        hint: &str,
        value: &mut String,
        error: bool,
    ) -> egui::Response {
        let font = sized(self.ui, 13., true);
        let label = self
            .ui
            .label(RichText::new(title).font(font).color(self.t.dim));
        self.input_response(id, hint, value, error)
            .labelled_by(label.id)
    }
    /// <summary>共用單行、多行與遮罩欄位外觀。編輯器仍由原生宿主處理選取及組字。</summary>
    pub(crate) fn text_editor(
        &mut self,
        id: egui::Id,
        hint: &str,
        edit: egui::TextEdit<'_>,
        invalid: bool,
    ) -> egui::Response {
        let t = self.t;
        let font = sized(self.ui, 14., false);
        let edge = if invalid {
            t.danger
        } else if self.ui.memory(|m| m.has_focus(id)) {
            t.blue
        } else {
            t.border
        };
        let panel = egui::Frame::NONE
            .fill(t.faint)
            .stroke(Stroke::new(1_f32, edge))
            .corner_radius(t.cards.control_radius(13))
            .inner_margin(11)
            .show(self.ui, |ui| {
                ui.add(
                    edit.id(id)
                        .desired_width(f32::INFINITY)
                        .font(font)
                        .frame(false)
                        .text_color(t.text)
                        .hint_text(RichText::new(hint).color(t.dim)),
                )
            });
        let response = panel.inner;
        // 焦點和錯誤可以同時存在。第二層繪製在量測之後，輸入時相鄰欄位不會跳動。
        if response.has_focus() {
            self.ui.painter().rect_stroke(
                panel.response.rect.expand(2.),
                t.cards.control_radius(13) + 2,
                Stroke::new(2_f32, t.focus_ink()),
                egui::StrokeKind::Outside,
            );
        } else if !invalid && response.enabled() && panel.response.contains_pointer() {
            self.ui.painter().rect_stroke(
                panel.response.rect,
                t.cards.control_radius(13),
                Stroke::new(1_f32, t.edge),
                egui::StrokeKind::Inside,
            );
        }
        // 提示文字在輸入內容後消失，輔助介面仍須有名稱。正式欄位可再指定持久標籤。
        if !hint.is_empty() {
            self.ui
                .ctx()
                .accesskit_node_builder(response.id, |n| n.set_label(hint));
        }
        if invalid {
            self.ui.ctx().accesskit_node_builder(response.id, |n| {
                n.set_invalid(egui::accesskit::Invalid::True)
            });
        }
        response
    }
    /// <summary>輕量狀態徽章。色彩由本幀主題控制。</summary>
    pub fn badge(&mut self, label: &str) {
        let font = sized(self.ui, 12., true);
        egui::Frame::NONE
            .fill(self.t.chosen)
            .corner_radius(14)
            .inner_margin(egui::Margin::symmetric(10, 5))
            .show(self.ui, |ui| {
                ui.add(
                    egui::Label::new(RichText::new(label).color(self.t.marked).font(font)).wrap(),
                );
            });
    }
    /// <summary>顯示已完成比例，無效或越界輸入夾在可繪範圍。</summary>
    pub fn progress(&mut self, ratio: f32) {
        let value = if ratio.is_finite() {
            ratio.clamp(0., 1.)
        } else {
            0.
        };
        self.block("progress", 0., 10., |s, w| {
            s.tile((0, 0, w, 10), 5, s.t.neutral, CLEAR);
            let size = (value * w as f32).round() as i32;
            if size > 0 {
                s.tile((0, 0, size, 10), 5, s.t.blue, CLEAR);
            }
        });
    }
}
impl View<'_> {
    /// <summary>每幀在根頁面結尾顯示通知，會自動跟隨主題、視窗焦點和懸停狀態。</summary>
    pub fn notices(&mut self, queue: &mut crate::Notices) {
        queue.show(self.ui.ctx(), self.t);
    }
}

impl View<'_> {
    /// <summary>可搜尋、多欄排序、切換欄位與分頁的表格。窄窗橫向捲動，不縮小字型。</summary>
    pub fn table<const N: usize>(
        &mut self,
        labels: &[&str; N],
        rows: &[[crate::Cell<'_>; N]],
        table: &mut crate::Table<N>,
    ) {
        let _ = self.search_table(labels, (rows, None, None), table);
    }
    /// <summary>動態資料表以原始業務鍵打破排序平手，來源重新排列不會改變同值列相對位置。</summary>
    pub fn keyed_table<const N: usize>(
        &mut self,
        labels: &[&str; N],
        rows: &[[crate::Cell<'_>; N]],
        keys: &[u64],
        table: &mut crate::Table<N>,
    ) -> Result<(), crate::tokens::BricksError> {
        self.search_table(labels, (rows, Some(keys), None), table)
    }
    /// <summary>資料、來源順序或鍵異動時傳入新版本。一般重繪只走目前頁，條件變更由表格自行撤銷索引。</summary>
    pub fn revision_table<const N: usize>(
        &mut self,
        labels: &[&str; N],
        rows: &[[crate::Cell<'_>; N]],
        keys: &[u64],
        revision: u64,
        table: &mut crate::Table<N>,
    ) -> Result<(), crate::tokens::BricksError> {
        self.search_table(labels, (rows, Some(keys), Some(revision)), table)
    }
    /// <summary>三種表格共用條件、欄位選單、鍵盤與分頁。</summary>
    fn search_table<const N: usize>(
        &mut self,
        labels: &[&str; N],
        data: crate::table::TableRows<'_, N>,
        table: &mut crate::Table<N>,
    ) -> Result<(), crate::tokens::BricksError> {
        if N == 0 {
            return Ok(());
        }
        let id = self.ui.next_auto_id();
        if self.input(id, "搜尋表格", &mut table.query) {
            table.sync_filter();
        }
        self.ui
            .menu_button("欄位顯隱", |ui| table.columns(ui, labels));
        self.draw_rows(id, labels, data, table, true)
    }
    /// <summary>只繪製可排序的表格，無搜尋與欄位選單。超過一頁時保留分頁，避免資料無法抵達。</summary>
    pub fn table_rows<const N: usize>(
        &mut self,
        labels: &[&str; N],
        rows: &[[crate::Cell<'_>; N]],
        table: &mut crate::Table<N>,
    ) {
        if N == 0 {
            return;
        }
        let footer = rows.len() > table.pagination().page_size;
        let _ = self.draw_rows(
            self.ui.next_auto_id(),
            labels,
            (rows, None, None),
            table,
            footer,
        );
    }
    /// <summary>單件和組合沿用相同的欄寬及窄窗橫向捲動區，收起分頁後讓出下方空間。</summary>
    fn draw_rows<const N: usize>(
        &mut self,
        id: egui::Id,
        labels: &[&str; N],
        data: crate::table::TableRows<'_, N>,
        table: &mut crate::Table<N>,
        footer: bool,
    ) -> Result<(), crate::tokens::BricksError> {
        let viewport = self.ui.available_width().floor() as i32;
        let weights = table.measure_columns(viewport);
        let width = weights.iter().sum::<i32>().max(320);
        let height = table.height() - 42;
        let t = self.t;
        egui::ScrollArea::horizontal()
            .id_salt(id)
            .auto_shrink([false, true])
            .show(self.ui, |ui| {
                let (area, _) =
                    ui.allocate_exact_size(vec2(width as f32, height as f32), Sense::hover());
                let sheet = Sheet {
                    ui,
                    t,
                    origin: area.min,
                    zoom: 1.,
                    key: "table",
                };
                sheet.draw_table((0, 0), weights, labels, data, table, false)?;
                table.column_grips(&sheet, labels, &weights, viewport);
                Ok::<(), crate::tokens::BricksError>(())
            })
            .inner?;
        // 分頁屬於整份查詢。在所有尺寸都使用同一組鍵，水平捲動或調寬欄位不再帶走下一頁。
        if footer {
            let page = table.pagination();
            let mut index = page.page_index;
            let span = self.ui.available_width().max(236.);
            if self.block("table-page", span, 30., |s, w| {
                s.pagination((0, 0), w, page.total_rows, page.page_size, &mut index)
            }) {
                table.set_page(index);
            }
        }
        Ok(())
    }
}

impl View<'_> {
    /// <summary>以穩定的資料識別取得每列主副標題。點選、拖曳與鍵盤調序均由控制項處理。</summary>
    pub fn sortable<'b, const N: usize>(
        &mut self,
        order: &mut crate::behavior::SortableEngine<N>,
        mut labels: impl FnMut(u64) -> (&'b str, &'b str),
    ) -> crate::OrderEvent {
        let n = order.preview_slice().len();
        if n == 0 {
            return Default::default();
        }
        self.block("order", 0., n as f32 * 75. - 10., |s, w| {
            s.sortable((0, 0, w, 65), order, |id, cy, _| {
                let (title, subtitle) = labels(id);
                let width = w - 72;
                s.leading(
                    (
                        14,
                        cy - if subtitle.is_empty() { 13 } else { 23 },
                        width,
                        26,
                    ),
                    title,
                    14.5,
                    true,
                    s.t.text,
                );
                if !subtitle.is_empty() {
                    s.leading((14, cy + 2, width, 22), subtitle, 12.5, false, s.t.dim);
                }
                s.click((1, cy - 30, w - 58, 60), title)
            })
        })
    }
}

impl View<'_> {
    /// <summary>原生搜尋列與快捷命令面板，回傳未經篩選的來源索引。由呼叫端決定命令動作。</summary>
    pub fn commands<'a, T: Copy + Into<crate::Command<'a>>>(
        &mut self,
        hint: &str,
        state: &mut crate::CommandPalette,
        items: &[T],
    ) -> Option<usize> {
        let id = self.ui.next_auto_id().with("commands");
        let click = self.block("command", 0., 48., |s, w| {
            s.command_trigger((0, 0, w, 48), hint)
        });
        state.modal(self.ui, id, self.t, hint, items, click)
    }
}
