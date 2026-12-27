//! 0GC 響應式斷點、四種捲軸寬度預算與窄視口單欄降級求解器（對齊《架構與驗收方案》）。

use bricks_tokens::Direction;

/// <summary>標準六階響應式斷點。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Breakpoint {
    /// `< 480 px`（手機直式）
    Xs,
    /// `480..768 px`（手機橫式／迷你面板）
    Sm,
    /// `768..1024 px`（平板／窄桌面）
    Md,
    /// `1024..1280 px`（標準筆電）
    Lg,
    /// `1280..1536 px`（寬螢幕桌面）
    Xl,
    /// `>= 1536 px`（超寬顯示器）
    Xxl,
}

impl Breakpoint {
    pub const fn from_width_px(width_px: u32) -> Self {
        if width_px < 480 {
            Self::Xs
        } else if width_px < 768 {
            Self::Sm
        } else if width_px < 1024 {
            Self::Md
        } else if width_px < 1280 {
            Self::Lg
        } else if width_px < 1536 {
            Self::Xl
        } else {
            Self::Xxl
        }
    }
}

/// <summary>四種跨宿主捲軸佔位模型（《首版設計系統落地方案》）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollbarModel {
    /// 懸浮覆蓋式捲軸（macOS / 行動端，佔位寬度恆為 0）。
    Overlay,
    /// 傳統佔位捲軸（Windows / X11：僅於內容溢出時扣減內容寬度）。
    Classic,
    /// 穩定留白溝槽（`scrollbar-gutter: stable`：無論是否溢出皆預留溝槽，防止版面水平抖動）。
    StableGutter,
    /// 隱藏捲軸（佔位寬度 0）。
    Hidden,
}

/// <summary>響應式與捲軸預算輸入（0GC Copy）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutInput {
    pub viewport_width_px: u32,
    pub viewport_height_px: u32,
    pub scale_percent: u16,
    pub scrollbar_model: ScrollbarModel,
    pub classic_scrollbar_width_px: u16,
    pub has_vertical_overflow: bool,
    pub direction: Direction,
}

impl LayoutInput {
    pub const fn desktop(viewport_width_px: u32, viewport_height_px: u32) -> Self {
        Self {
            viewport_width_px,
            viewport_height_px,
            scale_percent: 100,
            scrollbar_model: ScrollbarModel::Overlay,
            classic_scrollbar_width_px: 15,
            has_vertical_overflow: false,
            direction: Direction::Ltr,
        }
    }
}

/// <summary>確定性響應式版面預算結果（0GC）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResponsivePlan {
    pub breakpoint: Breakpoint,
    pub effective_logical_width_px: u32,
    pub reserved_scrollbar_gutter_px: u32,
    pub content_width_px: u32,
    pub columns: u8,
    pub single_column_degraded: bool,
    pub prefer_bottom_sheet: bool,
    pub rtl: bool,
}

/// <summary>純整數 0GC 響應式斷點、捲軸寬度預算與單欄降級求解器。</summary>
pub const fn solve_responsive_layout(
    input: LayoutInput,
    min_column_width_px: u32,
    gap_px: u32,
    max_columns: u8,
) -> ResponsivePlan {
    let scale = if input.scale_percent < 50 {
        50
    } else if input.scale_percent > 400 {
        400
    } else {
        input.scale_percent
    } as u32;

    // 依系統縮放換算等效邏輯視口寬度，確保高縮放比例觸發窄視口單欄降級
    // 先擴寬再乘，只有最終值超出可表達範圍時才裁切。
    let scaled = input.viewport_width_px as u64 * 100 / scale as u64;
    let logical_w = if scaled > u32::MAX as u64 {
        u32::MAX
    } else {
        scaled as u32
    };
    let gutter = match input.scrollbar_model {
        ScrollbarModel::Overlay | ScrollbarModel::Hidden => 0,
        ScrollbarModel::Classic => {
            if input.has_vertical_overflow {
                input.classic_scrollbar_width_px as u32
            } else {
                0
            }
        }
        ScrollbarModel::StableGutter => input.classic_scrollbar_width_px as u32,
    };
    let content_w = logical_w.saturating_sub(gutter);
    let breakpoint = Breakpoint::from_width_px(content_w);

    let min_col = if min_column_width_px < 1 {
        1
    } else {
        min_column_width_px
    };
    let max_c = if max_columns < 1 { 1 } else { max_columns };

    // 計算不違反 min_column_width_px 與 gap_px 之最大合法欄數
    let denom = min_col as u64 + gap_px as u64;
    let fit_cols = ((content_w as u64 + gap_px as u64) / denom) as u32;
    let clamped_cols = if fit_cols < 1 {
        1
    } else if fit_cols > max_c as u32 {
        max_c as u32
    } else {
        fit_cols
    } as u8;

    let single_column_degraded = clamped_cols == 1 && max_c > 1;
    let prefer_bottom_sheet = matches!(breakpoint, Breakpoint::Xs | Breakpoint::Sm);

    ResponsivePlan {
        breakpoint,
        effective_logical_width_px: logical_w,
        reserved_scrollbar_gutter_px: gutter,
        content_width_px: content_w,
        columns: clamped_cols,
        single_column_degraded,
        prefer_bottom_sheet,
        rtl: input.direction.is_rtl(),
    }
}

/// <summary>每個容器掛載持有一份狀態。父層寬度、欄寬與間隔是穩定限制，捲軸扣掉的空間只影響當輪可用寬度。</summary>
#[derive(Debug, Default)]
pub struct ResponsiveGrid {
    constraints: Option<(u32, u32, u32, u8)>,
    ceiling: u8,
}

/// <summary>只借用當輪的欄數上限。消耗或放棄後才可開始下一輪，舊量測無法回寫新配置。</summary>
#[derive(Debug)]
pub struct GridPass<'a> {
    ceiling: &'a mut u8,
}

impl ResponsiveGrid {
    /// <summary>以邏輯單位計算實際欄數。外部限制不變時只能減少欄數，禁止捲軸消失後反覆重開分欄。</summary>
    pub fn begin(
        &mut self,
        parent_width: u32,
        available_width: u32,
        minimum: u32,
        gap: u32,
        maximum: u8,
    ) -> GridPass<'_> {
        let limits = (parent_width, minimum.max(1), gap, maximum.max(1));
        if self.constraints != Some(limits) {
            self.constraints = Some(limits);
            self.ceiling = limits.3;
        }
        let input = LayoutInput::desktop(available_width.min(parent_width), 0);
        self.ceiling = solve_responsive_layout(input, minimum, gap, self.ceiling).columns;
        GridPass {
            ceiling: &mut self.ceiling,
        }
    }
}

impl GridPass<'_> {
    /// <summary>欄位排列與內容分配必須使用同一個結果。</summary>
    pub const fn columns(&self) -> u8 {
        *self.ceiling
    }

    /// <summary>必要內容在分欄後仍被裁切時請求下一輪改為單欄。單欄仍不足時不再要求重排。</summary>
    pub fn reject_split(self) -> bool {
        let changed = *self.ceiling > 1;
        *self.ceiling = 1;
        changed
    }
}
