//! Bento 互動座位／矩陣選取器引擎（0GC、走道佈局、多選／單選替換與二維鍵盤導覽）。
//!
//! 適用於航空選座（如 11–18 排 × A–F 走道佈局）、影院選座、會議室排座與空間網格選擇：
//! - 嚴格拒選已佔用（`Occupied`）與停用（`Disabled`）格位。
//! - 當 `max_selectable == 1` 時點選新座位自動平順切換（無需先手動取消舊座），符合航空訂票習慣。
//! - 內建 O(1) 費用彙總與二維方向鍵導覽。

use bricks_tokens::BricksError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SeatState {
    Available,
    Occupied,
    Selected,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SeatTier {
    Standard,
    ExtraLegroom,
    Window,
    Aisle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeatCell {
    pub state: SeatState,
    pub tier: SeatTier,
    pub fee_cents: u32,
}

impl SeatCell {
    pub const DEFAULT: Self = Self {
        state: SeatState::Available,
        tier: SeatTier::Standard,
        fee_cents: 0,
    };
}

/// <summary>固定尺寸二維矩陣座位選取器（完全 0GC）。</summary>
#[derive(Clone, Debug)]
pub struct SeatMapEngine<const ROWS: usize, const COLS: usize> {
    grid: [[SeatCell; COLS]; ROWS],
    pub max_selectable: u8,
    pub aisle_after_col: Option<usize>,
    focused_row: usize,
    focused_col: usize,
    selected_count_cached: usize,
    total_fee_cents_cached: u64,
}

impl<const ROWS: usize, const COLS: usize> SeatMapEngine<ROWS, COLS> {
    pub const fn new(max_selectable: u8, aisle_after_col: Option<usize>) -> Self {
        Self {
            grid: [[SeatCell::DEFAULT; COLS]; ROWS],
            max_selectable: if max_selectable == 0 {
                1
            } else {
                max_selectable
            },
            aisle_after_col,
            focused_row: 0,
            focused_col: 0,
            selected_count_cached: 0,
            total_fee_cents_cached: 0,
        }
    }

    pub const fn focused(&self) -> (usize, usize) {
        (self.focused_row, self.focused_col)
    }

    pub fn cell(&self, row: usize, col: usize) -> Option<SeatCell> {
        if row < ROWS && col < COLS {
            Some(self.grid[row][col])
        } else {
            None
        }
    }

    pub fn configure_seat(
        &mut self,
        row: usize,
        col: usize,
        state: SeatState,
        tier: SeatTier,
        fee_cents: u32,
    ) -> Result<(), BricksError> {
        if row >= ROWS || col >= COLS {
            return Err(BricksError::invalid("seatmap.out_of_bounds"));
        }
        let prev = self.grid[row][col];
        let max_sel = usize::from(self.max_selectable.max(1));
        if state == SeatState::Selected
            && prev.state != SeatState::Selected
            && self.selected_count_cached >= max_sel
        {
            return Err(BricksError::quota("seatmap.max_selectable_reached"));
        }
        if prev.state == SeatState::Selected {
            self.selected_count_cached = self.selected_count_cached.saturating_sub(1);
            self.total_fee_cents_cached = self
                .total_fee_cents_cached
                .saturating_sub(u64::from(prev.fee_cents));
        }
        self.grid[row][col] = SeatCell {
            state,
            tier,
            fee_cents,
        };
        if state == SeatState::Selected {
            self.selected_count_cached += 1;
            self.total_fee_cents_cached = self
                .total_fee_cents_cached
                .saturating_add(u64::from(fee_cents));
        }
        // 若目前聚焦格變為 Disabled，自動重定位至第一個非停用座位
        if state == SeatState::Disabled && row == self.focused_row && col == self.focused_col {
            'find_focus: for r in 0..ROWS {
                for c in 0..COLS {
                    if self.grid[r][c].state != SeatState::Disabled {
                        self.focused_row = r;
                        self.focused_col = c;
                        break 'find_focus;
                    }
                }
            }
        }
        Ok(())
    }

    pub const fn selected_count(&self) -> usize {
        self.selected_count_cached
    }

    pub const fn total_fee_cents(&self) -> u64 {
        self.total_fee_cents_cached
    }

    /// 切換座位選取態：單選模式自動替換舊座；多選模式超過上限回傳 `QuotaExhausted`。
    pub fn toggle_seat(&mut self, row: usize, col: usize) -> Result<bool, BricksError> {
        if row >= ROWS || col >= COLS {
            return Err(BricksError::invalid("seatmap.out_of_bounds"));
        }
        self.focused_row = row;
        self.focused_col = col;
        let fee = u64::from(self.grid[row][col].fee_cents);
        let max_sel = usize::from(self.max_selectable.max(1));
        match self.grid[row][col].state {
            SeatState::Occupied => Err(BricksError::invalid("seatmap.seat_occupied")),
            SeatState::Disabled => Err(BricksError::invalid("seatmap.seat_disabled")),
            SeatState::Selected => {
                self.grid[row][col].state = SeatState::Available;
                self.selected_count_cached = self.selected_count_cached.saturating_sub(1);
                self.total_fee_cents_cached = self.total_fee_cents_cached.saturating_sub(fee);
                Ok(false)
            }
            SeatState::Available => {
                if max_sel == 1 {
                    for r in &mut self.grid {
                        for c in r {
                            if c.state == SeatState::Selected {
                                c.state = SeatState::Available;
                            }
                        }
                    }
                    self.grid[row][col].state = SeatState::Selected;
                    self.selected_count_cached = 1;
                    self.total_fee_cents_cached = fee;
                    return Ok(true);
                }
                if self.selected_count_cached >= max_sel {
                    return Err(BricksError::quota("seatmap.max_selectable_reached"));
                }
                self.grid[row][col].state = SeatState::Selected;
                self.selected_count_cached += 1;
                self.total_fee_cents_cached = self.total_fee_cents_cached.saturating_add(fee);
                Ok(true)
            }
        }
    }

    /// 二維方向鍵導覽焦點（自動略過 `Disabled` 格位，飽和運算永不溢位越界）。
    pub fn move_focus(&mut self, d_row: isize, d_col: isize) -> (usize, usize) {
        if ROWS == 0 || COLS == 0 {
            return (0, 0);
        }
        let mut r = self.focused_row as isize;
        let mut c = self.focused_col as isize;
        let max_steps = ROWS.max(COLS);
        for _ in 0..max_steps {
            let Some(nr) = r.checked_add(d_row) else {
                break;
            };
            let Some(nc) = c.checked_add(d_col) else {
                break;
            };
            if nr < 0 || nr >= ROWS as isize || nc < 0 || nc >= COLS as isize {
                break;
            }
            r = nr;
            c = nc;
            if self.grid[r as usize][c as usize].state != SeatState::Disabled {
                self.focused_row = r as usize;
                self.focused_col = c as usize;
                break;
            }
        }
        (self.focused_row, self.focused_col)
    }

    /// 將目前已選座位的 `(row, col)` 寫入呼叫端緩衝區（0GC）。
    pub fn selected_seats(&self, out: &mut [(usize, usize)]) -> usize {
        let mut n = 0;
        for (r, row) in self.grid.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                if cell.state == SeatState::Selected && n < out.len() {
                    out[n] = (r, c);
                    n += 1;
                }
            }
        }
        n
    }
}
