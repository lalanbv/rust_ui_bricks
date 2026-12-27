//! 可獨立嵌入的公曆月曆。規則由應用提供，端點草稿、正式值及焦點分開保存。
use crate::{Control, EditError, EditStamp};
use bricks_behavior::{CalendarCell, CalendarEngine, CalendarMode, CalendarNavKey, CivilDate};
use bricks_tokens::{BricksError, Color, MountId, palette::SemanticPalette};

/// <summary>單日模式只交付相同的兩個端點。</summary>
#[cfg(feature = "date_picker")]
pub type DateState = CalendarState<false>;
/// <summary>區間模式必須取得兩個合法端點才變更正式值。</summary>
#[cfg(feature = "date_range_picker")]
pub type DateRangeState = CalendarState<true>;

/// <summary>鍵盤、指標或觸控都以日期傳遞，避免換月後同一格改指另一日。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarAction {
    Move(CalendarNavKey),
    Year { forward: bool },
    Pick(CivilDate),
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Selection {
    focused: CivilDate,
    confirmed: Option<(CivilDate, CivilDate)>,
    // 草稿儲存起始日與選取前的焦點，跨月取消時需要兩者。
    draft: Option<(CivilDate, CivilDate)>,
}

/// <summary>一次繪製可交付多個有序操作。外部不能自行建構未通過規則的值。</summary>
#[derive(Clone, Copy, Debug)]
pub struct CalendarChange {
    source: EditStamp,
    serial: u32,
    before: Selection,
    after: Selection,
}

/// <summary>由應用持有。單日與區間控制項在型別上區分，建立時核對引擎模式。</summary>
#[derive(Debug)]
pub struct CalendarState<const RANGE: bool> {
    model: Control<Selection>,
    rules: CalendarEngine,
    batch: Option<(EditStamp, u32)>,
}

impl<const RANGE: bool> CalendarState<RANGE> {
    /// <summary>以完整的初值和禁選規則建立月曆。不把只填了一端的區間當成正式值。</summary>
    pub fn new(mount: MountId, rules: CalendarEngine) -> Result<Self, BricksError> {
        let selection = Self::initial(rules)?;
        Ok(Self {
            model: Control::new(mount, selection)?,
            rules,
            batch: None,
        })
    }

    /// <summary>外部規格可直接填入公曆欄位。先驗證資料，再走與點擊相同的區間檢查。</summary>
    fn initial(mut rules: CalendarEngine) -> Result<Selection, BricksError> {
        let invalid = || BricksError::invalid("calendar.invalid_configuration");
        if (rules.mode == CalendarMode::Range) != RANGE
            || rules.first_day_of_week > 6
            || rules.disabled_weekday_mask > 127
            || rules
                .min_date
                .zip(rules.max_date)
                .is_some_and(|(a, b)| a > b)
            || rules
                .min_range_days
                .zip(rules.max_range_days)
                .is_some_and(|(a, b)| a > b)
        {
            return Err(invalid());
        }
        for date in [rules.min_date, rules.max_date, rules.today]
            .into_iter()
            .flatten()
        {
            CivilDate::new(date.year, date.month, date.day)?;
        }
        let focused = rules.focus_near(rules.focused, true).ok_or_else(invalid)?;
        let start = rules.selected_start.take();
        let end = rules.selected_end.take();
        let confirmed = match (start, end) {
            (None, None) => None,
            (Some(a), b) if !RANGE && b.is_none_or(|last| last == a) => {
                rules.select(a)?;
                Some((a, a))
            }
            (Some(a), Some(b)) if RANGE => {
                rules.select(a)?;
                rules.select(b)?;
                Some((a.min(b), a.max(b)))
            }
            _ => return Err(invalid()),
        };
        Ok(Selection {
            focused,
            confirmed,
            draft: None,
        })
    }

    /// <summary>應用回填或更新條件。設定不合法時保持原值及原版次。</summary>
    pub fn reset(&mut self, rules: CalendarEngine) -> Result<(), EditError> {
        let selection = Self::initial(rules).map_err(|_| EditError::Invalid)?;
        self.model.replace(selection)?;
        self.rules = rules;
        self.batch = None;
        Ok(())
    }

    /// <summary>停用時撤銷未完成的區間，重新啟用後不能重播先前按鍵。</summary>
    pub fn set_enabled(&mut self, enabled: bool) -> Result<(), EditError> {
        if self.enabled() != enabled {
            let mut selection = *self.model.value();
            if let Some((_, origin)) = selection.draft.take() {
                selection.focused = origin;
            }
            self.model.replace_enabled(selection, enabled)?;
            self.batch = None;
        }
        Ok(())
    }

    /// <summary>非輸入期仍可繪製，不能交付變更。</summary>
    pub const fn enabled(&self) -> bool {
        self.model.enabled()
    }
    /// <summary>即使月曆正在選取新的第一端，業務仍讀取上一段完整區間。</summary>
    pub const fn confirmed(&self) -> Option<(CivilDate, CivilDate)> {
        self.model.value().confirmed
    }
    /// <summary>取得未完成的起始日。</summary>
    pub fn pending(&self) -> Option<CivilDate> {
        self.model.value().draft.map(|(start, _)| start)
    }
    /// <summary>用於鍵盤導覽及檢視年月。</summary>
    pub const fn focused(&self) -> CivilDate {
        self.model.value().focused
    }
    /// <summary>同一掛載在重新繪製時保留焦點。</summary>
    pub const fn mount(&self) -> MountId {
        self.model.stamp().mount()
    }

    /// <summary>建立本輪輸入副本。宿主不需要保留跨畫面的日曆資料。</summary>
    pub fn editor(&self) -> CalendarEditor {
        let selection = *self.model.value();
        CalendarEditor {
            change: CalendarChange {
                source: self.model.stamp(),
                serial: 0,
                before: selection,
                after: selection,
            },
            rules: self.rules,
            enabled: self.enabled(),
        }
    }

    /// <summary>只接受同一掛載、同一版次的有序操作。結果為真表示正式值已變更。</summary>
    pub fn update(&mut self, change: CalendarChange) -> Result<bool, EditError> {
        if change.source.mount() != self.mount() {
            return Err(EditError::ForeignMount);
        }
        if !self.enabled() {
            return Err(EditError::Disabled);
        }
        let first = self.model.stamp() == change.source && change.serial == 1;
        if change.before != *self.model.value()
            || (!first && self.batch != Some((change.source, change.serial - 1)))
        {
            return Err(EditError::Stale);
        }
        self.model.replace(change.after)?;
        self.batch = Some((change.source, change.serial));
        Ok(change.before.confirmed != change.after.confirmed)
    }
}

/// <summary>同輪輸入相繼套用，前一個按鍵產生的日期就是下一個按鍵的起點。</summary>
#[derive(Debug)]
pub struct CalendarEditor {
    rules: CalendarEngine,
    change: CalendarChange,
    enabled: bool,
}

impl CalendarEditor {
    /// <summary>指標按下及放開時需核對同一份規則，避免跨換月或回填誤投。</summary>
    pub const fn stamp(&self) -> EditStamp {
        self.change.source
    }

    /// <summary>把目前的正式值或單一草稿端點投影到共用引擎。</summary>
    pub fn calendar(&self) -> CalendarEngine {
        let mut view = self.rules;
        let selection = self.change.after;
        view.focused = selection.focused;
        view.view_year = selection.focused.year;
        view.view_month = selection.focused.month;
        view.hover_date = None;
        (view.selected_start, view.selected_end) = match (selection.draft, selection.confirmed) {
            (Some((start, _)), _) => (Some(start), None),
            (_, Some((a, b))) => (Some(a), Some(b)),
            _ => (None, None),
        };
        view
    }

    /// <summary>沒有合法第二端時不畫出可提交的預覽，並在兩個框架停用同一批日格。</summary>
    pub fn grid(&self, hover: Option<CivilDate>) -> [CalendarCell; 42] {
        let view = self.calendar();
        let pending = self.change.after.draft.is_some();
        let valid = |date| {
            let mut copy = view;
            copy.select(date).is_ok()
        };
        let preview = hover.filter(|&d| self.enabled && pending && valid(d));
        let mut cells = CalendarEngine {
            hover_date: preview,
            ..view
        }
        .build_month_grid();
        for cell in &mut cells {
            cell.disabled |=
                !self.enabled || !cell.in_current_month || (pending && !valid(cell.date));
        }
        cells
    }

    /// <summary>以同一規則檢查滑鼠、觸控、方向鍵、換年和取消。拒絕時不消耗訊息序號。</summary>
    pub fn act(&mut self, action: CalendarAction) -> Result<CalendarChange, EditError> {
        if !self.enabled {
            return Err(EditError::Disabled);
        }
        let mut view = self.calendar();
        let before = self.change.after;
        let mut next = before;
        match action {
            CalendarAction::Move(key) => next.focused = view.handle_key(key),
            CalendarAction::Year { forward } => {
                next.focused = view.shift_months(if forward { 12 } else { -12 });
            }
            CalendarAction::Cancel => {
                if let Some((_, origin)) = next.draft.take() {
                    next.focused = origin;
                }
            }
            CalendarAction::Pick(date) => {
                view.select(date).map_err(|_| EditError::Invalid)?;
                next.focused = date;
                if let Some(end) = view.selected_end {
                    next.confirmed = Some((view.selected_start.ok_or(EditError::Invalid)?, end));
                    next.draft = None;
                } else {
                    next.draft = Some((date, before.focused));
                }
            }
        }
        if next == before {
            return Err(EditError::Unchanged);
        }
        self.change.serial = self
            .change
            .serial
            .checked_add(1)
            .ok_or(EditError::Exhausted)?;
        self.change.before = before;
        self.change.after = next;
        Ok(self.change)
    }
}

/// <summary>七欄月曆的共用幾何。標準寬度 246 點，六週月份壓縮列距，窄欄同步縮小日格。</summary>
#[derive(Debug, Clone, Copy)]
pub struct CalendarLayout {
    width: i32,
    six: bool,
    rtl: bool,
}

impl CalendarLayout {
    /// <summary>用整數中心座標保持與展廳相同的奇數欄分配。</summary>
    pub fn new(width: i32, six: bool, rtl: bool) -> Self {
        Self {
            width: width.clamp(0, 1_000_000),
            six,
            rtl,
        }
    }
    /// <summary>行首與星期標籤共用同一個鏡像座標。</summary>
    pub fn center(self, column: usize) -> i32 {
        let col = (column % 7) as i32;
        let col = if self.rtl { 6 - col } else { col };
        let inset = 18.min((self.width - 210).max(0) / 2).min(self.width / 2);
        inset + (2 * col + 1) * (self.width - 2 * inset) / 14
    }
    /// <summary>回傳中心、寬度和高度。指標命中與繪製使用同一格。</summary>
    pub fn day(self, index: usize) -> (i32, i32, i32, i32) {
        let row = (index.min(41) / 7) as i32;
        let (y, h) = if self.six {
            (104 + row * 29, 27)
        } else {
            (113 + row * 35, 32)
        };
        (self.center(index), y, (self.width / 7 - 2).clamp(0, 28), h)
    }
}

/// <summary>文字交由宿主用原生字型繪製。核心只傳遞數值和固定字串。</summary>
#[derive(Debug, Clone, Copy)]
pub enum CalendarText {
    Month(i32, u8),
    ShortMonth(i32, u8),
    Label(&'static str),
    Day(u8),
}

impl core::fmt::Display for CalendarText {
    /// <summary>在窄欄以短年月保留按鈕所需空間。</summary>
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Month(year, month) => write!(f, "{year} 年 {month} 月"),
            Self::ShortMonth(year, month) => write!(f, "{year}/{month:02}"),
            Self::Label(label) => f.write_str(label),
            Self::Day(day) => write!(f, "{day}"),
        }
    }
}

/// <summary>月曆的一個繪製部位。矩形從左上角算起，單位是邏輯點。</summary>
#[derive(Debug, Clone, Copy)]
pub struct CalendarTile {
    pub bounds: (i32, i32, i32, i32),
    pub text: CalendarText,
    pub font_size: f32,
    pub ink: Color,
    pub fill: Option<Color>,
    pub radius: u8,
    pub ring: Option<Color>,
}

impl CalendarLayout {
    /// <summary>標題列的上一月、下一月與取消。寬度不足時先縮短標題。</summary>
    fn button(self, index: i32) -> (i32, i32, i32, i32) {
        let size = ((self.width - 4) / 5).clamp(0, 28);
        let right = self.width - ((self.width - 210) / 2).clamp(4, 19);
        (right - size - index * (size + 4), 33 - size / 2, size, size)
    }
    /// <summary>以圖一格距定位，窄欄的寬度由七欄均分。</summary>
    fn bounds(self, index: usize) -> (i32, i32, i32, i32) {
        let (x, y, w, h) = self.day(index);
        (x - w / 2, y - h / 2, w, h)
    }
}

/// <summary>同一個半開矩形同時決定滑鼠移入、按下及觸控放開的命中。</summary>
fn contains((x, y, w, h): (i32, i32, i32, i32), point: (f32, f32)) -> bool {
    point.0 >= x as f32
        && point.1 >= y as f32
        && point.0 < (x + w) as f32
        && point.1 < (y + h) as f32
}

impl CalendarEditor {
    /// <summary>命中前檢查日期、跨度、按鈕邊界與欄位權限。無效的日期不提供操作。</summary>
    pub fn hit(&self, width: i32, point: (f32, f32)) -> Option<CalendarAction> {
        if !self.enabled {
            return None;
        }
        let mut view = self.calendar();
        let grid = view.build_month_grid();
        let layout = CalendarLayout::new(width, grid[35].in_current_month, view.rtl);
        for (i, key) in [(0, CalendarNavKey::PageDown), (1, CalendarNavKey::PageUp)] {
            if contains(layout.button(i), point) {
                let old = view.focused;
                return (view.handle_key(key) != old).then_some(CalendarAction::Move(key));
            }
        }
        if self.change.after.draft.is_some() && contains(layout.button(2), point) {
            return Some(CalendarAction::Cancel);
        }
        grid.iter().enumerate().find_map(|(i, cell)| {
            (cell.in_current_month
                && contains(layout.bounds(i), point)
                && view.select(cell.date).is_ok())
            .then_some(CalendarAction::Pick(cell.date))
        })
    }

    /// <summary>純值繪製。兩個框架共用同一套部位、色盤、標題、端點、懸停預覽與鍵盤焦點環。</summary>
    pub fn tiles(
        &self,
        width: i32,
        pal: &SemanticPalette,
        focus: bool,
        hover: Option<CalendarAction>,
        mut paint: impl FnMut(CalendarTile),
    ) {
        let view = self.calendar();
        let preview = if let Some(CalendarAction::Pick(date)) = hover {
            Some(date)
        } else {
            None
        };
        let cells = self.grid(preview);
        let layout = CalendarLayout::new(width, cells[35].in_current_month, view.rtl);
        let pending = self.change.after.draft.is_some();
        let (left, _, _, _) = layout.button(if pending { 2 } else { 1 });
        let short = left < 118;
        let inset = if short { 4 } else { 18 };
        if left >= 45 {
            paint(CalendarTile {
                bounds: (
                    inset,
                    19,
                    (left - inset - 3).min(if short { 66 } else { 98 }),
                    28,
                ),
                text: if short {
                    CalendarText::ShortMonth(view.view_year, view.view_month)
                } else {
                    CalendarText::Month(view.view_year, view.view_month)
                },
                font_size: if short { 11. } else { 14.5 },
                ink: pal.text,
                fill: None,
                radius: 0,
                ring: None,
            });
        }
        for (index, label, action) in [
            (0, "›", CalendarAction::Move(CalendarNavKey::PageDown)),
            (1, "‹", CalendarAction::Move(CalendarNavKey::PageUp)),
            (2, "×", CalendarAction::Cancel),
        ] {
            if index == 2 && !pending {
                continue;
            }
            let mut copy = view;
            let enabled = self.enabled
                && match action {
                    CalendarAction::Move(key) => copy.handle_key(key) != view.focused,
                    _ => true,
                };
            paint(CalendarTile {
                bounds: layout.button(index),
                text: CalendarText::Label(label),
                font_size: 18.,
                ink: if enabled { pal.text } else { pal.edge },
                fill: Some(if hover == Some(action) {
                    pal.chosen
                } else {
                    pal.neutral
                }),
                radius: 8,
                ring: None,
            });
        }
        for i in 0..7 {
            let name = ["日", "一", "二", "三", "四", "五", "六"]
                [(i + view.first_day_of_week as usize) % 7];
            paint(CalendarTile {
                bounds: (layout.center(i) - 9, 61, 18, 22),
                text: CalendarText::Label(name),
                font_size: 12.,
                ink: pal.sub,
                fill: None,
                radius: 0,
                ring: None,
            });
        }
        for (i, cell) in cells
            .iter()
            .enumerate()
            .filter(|(_, cell)| cell.in_current_month)
        {
            let endpoint = cell.range_start || cell.range_end;
            let bounds = layout.bounds(i);
            let (ink, fill) = if !self.enabled {
                (pal.sub, (endpoint || cell.in_range).then_some(pal.neutral))
            } else if endpoint {
                (pal.on_accent, Some(pal.accent))
            } else if cell.disabled {
                (pal.edge, None)
            } else if cell.in_range || preview == Some(cell.date) {
                (pal.marked, Some(pal.chosen))
            } else {
                (pal.text, None)
            };
            let ring = if self.enabled && focus && cell.focused {
                Some(if endpoint { pal.on_accent } else { pal.accent })
            } else if cell.is_today && !endpoint {
                Some(pal.line_strong)
            } else {
                None
            };
            paint(CalendarTile {
                bounds,
                text: CalendarText::Day(cell.date.day),
                font_size: if bounds.2 < 21 { 11. } else { 13.5 },
                ink,
                fill,
                radius: if endpoint { 10 } else { 6 },
                ring,
            });
        }
    }
}
