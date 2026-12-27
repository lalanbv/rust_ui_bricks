//! 可變列高虛擬視口引擎（Fenwick Tree / 二元索引樹 O(log N) 實作，0GC、零浮點漂移）。
//!
//! 整合 Ant Design / Element Plus TableV2 / Naive UI / Arco / MUI DataGrid 的可變高度虛擬清單需求：
//! - 固定容量內聯 Fenwick 陣列，更新單列實測高度 O(log N)，查詢任意列頂部偏移 O(log N)，
//!   透過二進位提升（Binary Lifting）從捲動位置反查首個可見列同樣 O(log N)，完全零堆積配置。
//! - 支援視口上方列高更新時的捲動錨點補償，防止畫面跳動。

use bricks_tokens::BricksError;

/// <summary>取最低有效位得到樹狀陣列步幅。無號補數運算在各字長和除錯建置均有定義。</summary>
const fn low_bit(index: usize) -> usize {
    index & index.wrapping_neg()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VariableVirtualRange {
    pub first_visible: usize,
    pub last_visible_exclusive: usize,
    pub render_start: usize,
    pub render_end_exclusive: usize,
    pub top_spacer_px: u64,
    pub bottom_spacer_px: u64,
    pub total_height_px: u64,
}

/// <summary>基於 Fenwick Tree 的固定容量 0GC 可變列高虛擬視口計算器。</summary>
#[derive(Clone, Debug)]
pub struct VariableVirtualViewport<const MAX_ROWS: usize> {
    len: usize,
    heights: [u32; MAX_ROWS],
    // 1-based Fenwick tree，索引 0..MAX_ROWS 實際存放 bit[1..=MAX_ROWS] 對應 [i-1]
    bit: [u64; MAX_ROWS],
    total_height: u64,
    viewport_revision: u64,
}

impl<const MAX_ROWS: usize> Default for VariableVirtualViewport<MAX_ROWS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const MAX_ROWS: usize> VariableVirtualViewport<MAX_ROWS> {
    pub const fn new() -> Self {
        Self {
            len: 0,
            heights: [0; MAX_ROWS],
            bit: [0; MAX_ROWS],
            total_height: 0,
            viewport_revision: 1,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn total_height_px(&self) -> u64 {
        self.total_height
    }

    pub const fn viewport_revision(&self) -> u64 {
        self.viewport_revision
    }

    /// 以統一估計列高初始化 `count` 列（O(N) 建樹，零堆積配置）。
    pub fn reset_uniform(
        &mut self,
        count: usize,
        estimated_row_height: u32,
    ) -> Result<(), BricksError> {
        if count > MAX_ROWS {
            return Err(BricksError::quota("viewport.capacity_exceeded"));
        }
        if estimated_row_height == 0 {
            return Err(BricksError::invalid("viewport.zero_row_height"));
        }
        self.len = count;
        self.heights[..count].fill(estimated_row_height);
        self.bit[..count].fill(0);
        for i in 1..=count {
            self.bit[i - 1] += u64::from(estimated_row_height);
            let parent = i + low_bit(i);
            if parent <= count {
                self.bit[parent - 1] += self.bit[i - 1];
            }
        }
        self.total_height = (count as u64) * u64::from(estimated_row_height);
        self.viewport_revision = self.viewport_revision.saturating_add(1);
        Ok(())
    }

    /// 更新單一列實測高度（O(log N)），並依視口捲動位置回傳補償後的新 `scroll_top`。
    /// 若被量測列位於目前捲動起點之上，將自動調整 `scroll_top` 避免內容跳動（Arco 捲動錨點契約）。
    pub fn set_row_height(
        &mut self,
        index: usize,
        new_height: u32,
        current_scroll_top: u64,
    ) -> Result<u64, BricksError> {
        if index >= self.len {
            return Err(BricksError::stale("viewport.row_out_of_bounds"));
        }
        if new_height == 0 {
            return Err(BricksError::invalid("viewport.zero_row_height"));
        }
        let old = self.heights[index];
        if old == new_height {
            return Ok(current_scroll_top);
        }
        let row_top = self.row_offset_px(index);
        self.heights[index] = new_height;
        let diff = i64::from(new_height) - i64::from(old);
        self.add_bit(index + 1, diff);
        self.total_height = self.total_height.saturating_add_signed(diff);
        self.viewport_revision = self.viewport_revision.saturating_add(1);

        // 若該列頂部在捲動位置之上，補償捲動偏移；若橫跨視口頂部並大幅縮高，夾緊不跳至 row_top 之上
        let next_scroll = if row_top < current_scroll_top {
            current_scroll_top.saturating_add_signed(diff).max(row_top)
        } else {
            current_scroll_top
        };
        Ok(next_scroll)
    }

    /// 動態插入一列並保留其餘所有已實測列高（0GC，同時計算視口錨點捲動補償）。
    pub fn insert_row(
        &mut self,
        index: usize,
        height: u32,
        current_scroll_top: u64,
    ) -> Result<u64, BricksError> {
        if self.len >= MAX_ROWS {
            return Err(BricksError::quota("viewport.capacity_exceeded"));
        }
        if index > self.len {
            return Err(BricksError::stale("viewport.row_out_of_bounds"));
        }
        if height == 0 {
            return Err(BricksError::invalid("viewport.zero_row_height"));
        }
        let insert_top = self.row_offset_px(index);
        for i in (index..self.len).rev() {
            self.heights[i + 1] = self.heights[i];
        }
        self.heights[index] = height;
        self.len += 1;
        self.rebuild_bit();
        self.viewport_revision = self.viewport_revision.saturating_add(1);
        let next_scroll = if insert_top <= current_scroll_top && current_scroll_top > 0 {
            current_scroll_top.saturating_add(u64::from(height))
        } else {
            current_scroll_top
        };
        Ok(next_scroll)
    }

    /// 動態移除一列並保留其餘所有已實測列高（0GC，同時計算視口錨點捲動補償）。
    pub fn remove_row(
        &mut self,
        index: usize,
        current_scroll_top: u64,
    ) -> Result<u64, BricksError> {
        if index >= self.len {
            return Err(BricksError::stale("viewport.row_out_of_bounds"));
        }
        let removed_top = self.row_offset_px(index);
        let removed_h = u64::from(self.heights[index]);
        for i in index..self.len - 1 {
            self.heights[i] = self.heights[i + 1];
        }
        self.len -= 1;
        self.heights[self.len] = 0;
        self.rebuild_bit();
        self.viewport_revision = self.viewport_revision.saturating_add(1);
        let next_scroll = if removed_top < current_scroll_top {
            current_scroll_top
                .saturating_sub(removed_h)
                .max(removed_top)
        } else {
            current_scroll_top
        };
        Ok(next_scroll)
    }

    fn rebuild_bit(&mut self) {
        self.bit[..self.len].fill(0);
        let mut total = 0u64;
        for i in 1..=self.len {
            let h = u64::from(self.heights[i - 1]);
            total = total.saturating_add(h);
            self.bit[i - 1] += h;
            let parent = i + low_bit(i);
            if parent <= self.len {
                self.bit[parent - 1] += self.bit[i - 1];
            }
        }
        self.total_height = total;
    }

    /// 查詢第 `index` 列頂部距離清單起點的累積像素偏移（O(log N)）。
    pub fn row_offset_px(&self, index: usize) -> u64 {
        let mut i = index.min(self.len);
        let mut sum = 0u64;
        while i > 0 {
            sum += self.bit[i - 1];
            i -= low_bit(i);
        }
        sum
    }

    /// O(log N) 二進位提升反查包含 `scroll_top_px` 的首個列索引。
    pub fn find_row_at_offset(&self, scroll_top_px: u64) -> usize {
        if self.len == 0 {
            return 0;
        }
        if scroll_top_px >= self.total_height {
            return self.len - 1;
        }
        let mut pos = 0usize;
        let mut acc = 0u64;
        let mut step = 1usize;
        while (step << 1) <= self.len {
            step <<= 1;
        }
        while step > 0 {
            let next = pos + step;
            if next <= self.len && acc + self.bit[next - 1] <= scroll_top_px {
                acc += self.bit[next - 1];
                pos = next;
            }
            step >>= 1;
        }
        pos.min(self.len - 1)
    }

    /// 計算給定捲動位置、視口高度與過掃（overscan）的精確可變高度虛擬視口範圍（O(log N)，0GC）。
    pub fn compute_range(
        &self,
        scroll_top_px: u64,
        viewport_height_px: u64,
        overscan: usize,
    ) -> VariableVirtualRange {
        if self.len == 0 || viewport_height_px == 0 {
            return VariableVirtualRange {
                first_visible: 0,
                last_visible_exclusive: 0,
                render_start: 0,
                render_end_exclusive: 0,
                top_spacer_px: 0,
                bottom_spacer_px: self.total_height,
                total_height_px: self.total_height,
            };
        }
        if scroll_top_px >= self.total_height {
            let start = self.len.saturating_sub(overscan);
            let top_spacer_px = self.row_offset_px(start);
            return VariableVirtualRange {
                first_visible: self.len,
                last_visible_exclusive: self.len,
                render_start: start,
                render_end_exclusive: self.len,
                top_spacer_px,
                bottom_spacer_px: 0,
                total_height_px: self.total_height,
            };
        }
        let first_visible = self.find_row_at_offset(scroll_top_px);
        let bottom_edge = scroll_top_px.saturating_add(viewport_height_px);
        // bottom_edge 為開區間邊界，取 bottom_edge - 1 反查避免恰好貼齊列邊界時多含 0px 可見列
        let last_visible = if bottom_edge >= self.total_height {
            self.len
        } else {
            (self.find_row_at_offset(bottom_edge.saturating_sub(1)) + 1).min(self.len)
        };
        let render_start = first_visible.saturating_sub(overscan);
        let render_end = last_visible.saturating_add(overscan).min(self.len);
        let top_spacer_px = self.row_offset_px(render_start);
        let render_end_px = self.row_offset_px(render_end);
        let bottom_spacer_px = self.total_height.saturating_sub(render_end_px);

        VariableVirtualRange {
            first_visible,
            last_visible_exclusive: last_visible,
            render_start,
            render_end_exclusive: render_end,
            top_spacer_px,
            bottom_spacer_px,
            total_height_px: self.total_height,
        }
    }

    fn add_bit(&mut self, mut one_based: usize, delta: i64) {
        while one_based <= self.len {
            self.bit[one_based - 1] = self.bit[one_based - 1].saturating_add_signed(delta);
            one_based += low_bit(one_based);
        }
    }
}
