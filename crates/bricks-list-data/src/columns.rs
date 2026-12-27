//! 固定容量 0GC 表格欄位固定（Left/Center/Right）與欄寬拖曳約束引擎。
//!
//! 整合 Ant Design Table / Element Plus / Naive UI / Arco / MUI DataGrid 的凍結欄位與欄寬調整契約：
//! - 嚴格以整數邏輯像素約束 `[min_width_px, max_width_px]`。
//! - 支援 `preserve_total_width` 連動鄰欄縮放，維持總寬度不變（TH-39）。
//! - 計算左右凍結欄位的確定性 sticky 偏移，零堆積配置。

use bricks_tokens::BricksError;
mod resize;
pub use resize::{ColumnKey, ColumnResized, LockedColumn, ResizeMode, ResizePolicy, ResizePreview};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnPin {
    Left,
    None,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnDef {
    pub id: u32,
    pub width_px: u32,
    pub min_width_px: u32,
    pub max_width_px: u32,
    pub pin: ColumnPin,
    pub resizable: bool,
}

impl ColumnDef {
    const EMPTY: Self = Self {
        id: 0,
        width_px: 0,
        min_width_px: 0,
        max_width_px: 0,
        pin: ColumnPin::None,
        resizable: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnGeometry {
    pub id: u32,
    pub width_px: u32,
    pub pin: ColumnPin,
    pub sticky_offset_px: u32,
}

#[derive(Debug)]
pub struct ColumnLayoutEngine<const MAX_COLS: usize> {
    cols: [ColumnDef; MAX_COLS],
    len: usize,
    geometry_revision: u64,
    resizing: Option<resize::Session>,
}

impl<const N: usize> Clone for ColumnLayoutEngine<N> {
    /// <summary>只複製已發布的欄位，另一視窗不能繼承原先的拖曳和等待回覆。</summary>
    fn clone(&self) -> Self {
        Self {
            cols: self.cols,
            len: self.len,
            geometry_revision: self.geometry_revision,
            resizing: None,
        }
    }
}

impl<const MAX_COLS: usize> Default for ColumnLayoutEngine<MAX_COLS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const MAX_COLS: usize> ColumnLayoutEngine<MAX_COLS> {
    pub const fn new() -> Self {
        Self {
            cols: [ColumnDef::EMPTY; MAX_COLS],
            len: 0,
            geometry_revision: 1,
            resizing: None,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn geometry_revision(&self) -> u64 {
        self.geometry_revision
    }

    pub fn push_column(&mut self, mut col: ColumnDef) -> Result<usize, BricksError> {
        if self.len >= MAX_COLS {
            return Err(BricksError::quota("columns.capacity_exceeded"));
        }
        if self.cols[..self.len].iter().any(|c| c.id == col.id) {
            return Err(BricksError::invalid("columns.duplicate_id"));
        }
        if col.min_width_px == 0 || col.min_width_px > col.max_width_px {
            return Err(BricksError::invalid("columns.invalid_bounds"));
        }
        col.width_px = col.width_px.clamp(col.min_width_px, col.max_width_px);
        let idx = self.len;
        self.geometry_revision = crate::next_revision(self.geometry_revision)?;
        self.resizing = None;
        self.cols[idx] = col;
        self.len += 1;
        Ok(idx)
    }

    pub fn set_column_pin(&mut self, id: u32, pin: ColumnPin) -> Result<(), BricksError> {
        let col = self.cols[..self.len]
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| BricksError::stale("columns.unknown_id"))?;
        if col.pin != pin {
            self.geometry_revision = crate::next_revision(self.geometry_revision)?;
            self.resizing = None;
            col.pin = pin;
        }
        Ok(())
    }

    pub fn total_width_px(&self) -> u32 {
        self.cols[..self.len]
            .iter()
            .fold(0u32, |acc, c| acc.saturating_add(c.width_px))
    }

    /// 調整指定欄寬；當 `preserve_total_with_next` 為真時，將等量差值從下一欄扣除以保持總寬不變。
    pub fn resize_column(
        &mut self,
        index: usize,
        delta_px: i32,
        preserve_total_with_next: bool,
    ) -> Result<u32, BricksError> {
        if index >= self.len {
            return Err(BricksError::stale("columns.out_of_bounds"));
        }
        if !self.cols[index].resizable {
            return Ok(self.cols[index].width_px);
        }
        let cur = self.cols[index];
        let neighbour = if preserve_total_with_next {
            if index + 1 >= self.len || !self.cols[index + 1].resizable {
                return Ok(cur.width_px);
            }
            Some(index + 1)
        } else {
            None
        };
        let (min, max) = resize::bounds(cur, neighbour.map(|i| self.cols[i]), 1)?;
        let width = (i64::from(cur.width_px) + i64::from(delta_px))
            .clamp(i64::from(min), i64::from(max)) as u32;
        self.publish_width(index, neighbour, width)?;
        Ok(self.cols[index].width_px)
    }

    /// 計算指定欄位的凍結偏移量（Left 由左累進、Right 由右累進，0GC）。
    pub fn geometry_of(&self, index: usize) -> Option<ColumnGeometry> {
        if index >= self.len {
            return None;
        }
        let col = self.cols[index];
        let sticky_offset_px = match col.pin {
            ColumnPin::Left => self.cols[..index]
                .iter()
                .filter(|c| c.pin == ColumnPin::Left)
                .fold(0u32, |acc, c| acc.saturating_add(c.width_px)),
            ColumnPin::Right => self.cols[index + 1..self.len]
                .iter()
                .filter(|c| c.pin == ColumnPin::Right)
                .fold(0u32, |acc, c| acc.saturating_add(c.width_px)),
            ColumnPin::None => 0,
        };
        Some(ColumnGeometry {
            id: col.id,
            width_px: col.width_px,
            pin: col.pin,
            sticky_offset_px,
        })
    }
}
