//! dnd-kit 風格雙感測器可排序拖曳引擎（0GC、碰撞策略與即時預覽位移）。
//!
//! 參考 `clauderic/dnd-kit` 架構：
//! - 同時支援指標感測器（門檻前不觸發拖曳）與鍵盤無障礙感測器（Space 拾起 → 方向鍵移動 → Space 放下／Esc 還原）。
//! - 內建三種 0GC 碰撞偵測策略：`ClosestCenter`、`ClosestCorners`、`PointerWithin`。
//! - 嚴格區分「即時預覽順序（`preview`）」與「已提交順序（`committed`）」，取消時零殘留原子還原。

use bricks_tokens::BricksError;

use crate::overlay::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SortableSensor {
    Pointer,
    Keyboard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CollisionStrategy {
    ClosestCenter,
    ClosestCorners,
    PointerWithin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AxisLock {
    None,
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SortablePhase {
    Idle,
    Armed,
    Dragging,
    Committed,
    Cancelled,
}

/// <summary>固定容量 0GC 可排序拖曳集合引擎。</summary>
#[derive(Clone, Debug)]
pub struct SortableEngine<const MAX_ITEMS: usize> {
    committed: [u64; MAX_ITEMS],
    preview: [u64; MAX_ITEMS],
    len: usize,
    phase: SortablePhase,
    sensor: Option<SortableSensor>,
    pub strategy: CollisionStrategy,
    pub axis_lock: AxisLock,
    pub require_handle: bool,
    active_id: Option<u64>,
    origin_index: usize,
    current_index: usize,
    start_x: i32,
    start_y: i32,
    delta_x: i32,
    delta_y: i32,
    threshold_px: i32,
}

impl<const MAX_ITEMS: usize> Default for SortableEngine<MAX_ITEMS> {
    fn default() -> Self {
        Self::new(CollisionStrategy::ClosestCenter, AxisLock::Vertical, true)
    }
}

impl<const MAX_ITEMS: usize> SortableEngine<MAX_ITEMS> {
    pub const fn new(
        strategy: CollisionStrategy,
        axis_lock: AxisLock,
        require_handle: bool,
    ) -> Self {
        Self {
            committed: [0; MAX_ITEMS],
            preview: [0; MAX_ITEMS],
            len: 0,
            phase: SortablePhase::Idle,
            sensor: None,
            strategy,
            axis_lock,
            require_handle,
            active_id: None,
            origin_index: 0,
            current_index: 0,
            start_x: 0,
            start_y: 0,
            delta_x: 0,
            delta_y: 0,
            threshold_px: 6,
        }
    }

    pub const fn phase(&self) -> SortablePhase {
        self.phase
    }

    pub const fn active_id(&self) -> Option<u64> {
        self.active_id
    }

    pub const fn active_index(&self) -> Option<usize> {
        if self.active_id.is_some() {
            Some(self.current_index)
        } else {
            None
        }
    }

    pub const fn delta(&self) -> (i32, i32) {
        (self.delta_x, self.delta_y)
    }

    pub fn committed_slice(&self) -> &[u64] {
        &self.committed[..self.len]
    }

    pub fn preview_slice(&self) -> &[u64] {
        &self.preview[..self.len]
    }

    /// 發布受控項目識別清單（拒絕重複鍵與超額容量；同步重設預覽陣列）。
    pub fn set_items(&mut self, ids: &[u64]) -> Result<(), BricksError> {
        if ids.len() > MAX_ITEMS {
            return Err(BricksError::quota("sortable.capacity_exceeded"));
        }
        for i in 0..ids.len() {
            for j in (i + 1)..ids.len() {
                if ids[i] == ids[j] {
                    return Err(BricksError::invalid("sortable.duplicate_item_id"));
                }
            }
        }
        self.len = ids.len();
        for (i, &id) in ids.iter().enumerate() {
            self.committed[i] = id;
            self.preview[i] = id;
        }
        self.reset_session(SortablePhase::Idle);
        Ok(())
    }

    /// 指標感測器武裝：若 `require_handle = true` 且非從拖曳把手啟動則拒絕。
    pub fn pointer_arm(
        &mut self,
        item_id: u64,
        from_handle: bool,
        start_x: i32,
        start_y: i32,
        threshold_px: i32,
    ) -> Result<(), BricksError> {
        if matches!(self.phase, SortablePhase::Armed | SortablePhase::Dragging) {
            return Err(BricksError::invalid("sortable.already_active"));
        }
        if self.require_handle && !from_handle {
            return Err(BricksError::invalid("sortable.handle_required"));
        }
        let idx = self.committed[..self.len]
            .iter()
            .position(|&id| id == item_id)
            .ok_or_else(|| BricksError::stale("sortable.unknown_item"))?;
        self.preview[..self.len].copy_from_slice(&self.committed[..self.len]);
        self.phase = SortablePhase::Armed;
        self.sensor = Some(SortableSensor::Pointer);
        self.active_id = Some(item_id);
        self.origin_index = idx;
        self.current_index = idx;
        self.start_x = start_x;
        self.start_y = start_y;
        self.delta_x = 0;
        self.delta_y = 0;
        self.threshold_px = threshold_px.max(1);
        Ok(())
    }

    /// 指標移動：先套用軸向鎖定再判定拖曳門檻，全程防溢位並更新 `preview`（不改動 `committed`）。
    pub fn pointer_move(&mut self, x: i32, y: i32, item_rects: &[Rect]) -> Option<usize> {
        if self.sensor != Some(SortableSensor::Pointer) {
            return None;
        }
        let raw_dx = x.saturating_sub(self.start_x);
        let raw_dy = y.saturating_sub(self.start_y);
        let (dx, dy) = match self.axis_lock {
            AxisLock::None => (raw_dx, raw_dy),
            AxisLock::Vertical => (0, raw_dy),
            AxisLock::Horizontal => (raw_dx, 0),
        };
        if self.phase == SortablePhase::Armed {
            let dist_sq = i128::from(dx) * i128::from(dx) + i128::from(dy) * i128::from(dy);
            let thresh_sq = i128::from(self.threshold_px) * i128::from(self.threshold_px);
            if dist_sq < thresh_sq {
                return None;
            }
            self.phase = SortablePhase::Dragging;
        }
        if self.phase != SortablePhase::Dragging {
            return None;
        }
        self.delta_x = dx;
        self.delta_y = dy;

        if item_rects.len() < self.len || self.len == 0 {
            return Some(self.current_index);
        }
        let origin_rect = item_rects[self.origin_index];
        let dragged_rect = Rect {
            x: origin_rect.x.saturating_add(dx),
            y: origin_rect.y.saturating_add(dy),
            width: origin_rect.width,
            height: origin_rect.height,
        };
        let target_idx = self.detect_collision(x, y, dragged_rect, &item_rects[..self.len]);
        if let Some(target) = target_idx.filter(|&target| target != self.current_index) {
            self.relocate_preview(self.current_index, target);
            self.current_index = target;
        }
        Some(self.current_index)
    }

    /// 鍵盤感測器拾起（Space / Enter）。
    pub fn keyboard_pickup(&mut self, item_id: u64) -> Result<usize, BricksError> {
        if matches!(self.phase, SortablePhase::Armed | SortablePhase::Dragging) {
            return Err(BricksError::invalid("sortable.already_active"));
        }
        let idx = self.committed[..self.len]
            .iter()
            .position(|&id| id == item_id)
            .ok_or_else(|| BricksError::stale("sortable.unknown_item"))?;
        self.preview[..self.len].copy_from_slice(&self.committed[..self.len]);
        self.phase = SortablePhase::Dragging;
        self.sensor = Some(SortableSensor::Keyboard);
        self.active_id = Some(item_id);
        self.origin_index = idx;
        self.current_index = idx;
        self.delta_x = 0;
        self.delta_y = 0;
        Ok(idx)
    }

    /// 鍵盤方向鍵移動預覽位置（-1 向上／左，+1 向下／右）。
    pub fn keyboard_step(&mut self, delta: isize) -> Option<usize> {
        if self.phase != SortablePhase::Dragging || self.sensor != Some(SortableSensor::Keyboard) {
            return None;
        }
        if self.len == 0 {
            return None;
        }
        let next = (self.current_index as isize + delta).clamp(0, (self.len - 1) as isize) as usize;
        if next != self.current_index {
            self.relocate_preview(self.current_index, next);
            self.current_index = next;
        }
        Some(self.current_index)
    }

    /// 放下並原子提交預覽順序至 `committed`；若尚未過門檻則視為無變更取消。
    pub fn drop_commit(&mut self) -> Result<bool, BricksError> {
        match self.phase {
            SortablePhase::Dragging => {
                let changed = self.current_index != self.origin_index;
                self.committed[..self.len].copy_from_slice(&self.preview[..self.len]);
                self.reset_session(SortablePhase::Committed);
                Ok(changed)
            }
            SortablePhase::Armed => {
                self.preview[..self.len].copy_from_slice(&self.committed[..self.len]);
                self.reset_session(SortablePhase::Cancelled);
                Ok(false)
            }
            _ => Err(BricksError::stale("sortable.not_dragging")),
        }
    }

    /// 取消目前拖曳並原子還原 `preview = committed`（Escape 或視窗失焦）。
    pub fn cancel(&mut self) -> bool {
        if !matches!(self.phase, SortablePhase::Armed | SortablePhase::Dragging) {
            return false;
        }
        self.preview[..self.len].copy_from_slice(&self.committed[..self.len]);
        self.reset_session(SortablePhase::Cancelled);
        true
    }

    fn reset_session(&mut self, next_phase: SortablePhase) {
        self.phase = next_phase;
        self.sensor = None;
        self.active_id = None;
        self.origin_index = 0;
        self.current_index = 0;
        self.delta_x = 0;
        self.delta_y = 0;
    }

    fn relocate_preview(&mut self, from: usize, to: usize) {
        if from >= self.len || to >= self.len || from == to {
            return;
        }
        let moved = self.preview[from];
        if from < to {
            for i in from..to {
                self.preview[i] = self.preview[i + 1];
            }
        } else {
            for i in (to..from).rev() {
                self.preview[i + 1] = self.preview[i];
            }
        }
        self.preview[to] = moved;
    }

    fn detect_collision(
        &self,
        pointer_x: i32,
        pointer_y: i32,
        dragged: Rect,
        rects: &[Rect],
    ) -> Option<usize> {
        match self.strategy {
            CollisionStrategy::PointerWithin => rects.iter().position(|r| {
                pointer_x >= r.x
                    && pointer_x <= r.right()
                    && pointer_y >= r.y
                    && pointer_y <= r.bottom()
            }),
            CollisionStrategy::ClosestCenter => {
                let dcx = i128::from(dragged.x) * 2 + i128::from(dragged.width);
                let dcy = i128::from(dragged.y) * 2 + i128::from(dragged.height);
                let mut best_idx = None;
                let mut best_dist = i128::MAX;
                for (i, r) in rects.iter().enumerate() {
                    let rcx = i128::from(r.x) * 2 + i128::from(r.width);
                    let rcy = i128::from(r.y) * 2 + i128::from(r.height);
                    let dx = dcx - rcx;
                    let dy = dcy - rcy;
                    let dist = dx * dx + dy * dy;
                    if dist < best_dist {
                        best_dist = dist;
                        best_idx = Some(i);
                    }
                }
                best_idx
            }
            CollisionStrategy::ClosestCorners => {
                let mut best_idx = None;
                let mut best_dist = i128::MAX;
                for (i, r) in rects.iter().enumerate() {
                    let dist = corner_dist_sq(dragged.x, dragged.y, r.x, r.y)
                        + corner_dist_sq(dragged.right(), dragged.y, r.right(), r.y)
                        + corner_dist_sq(dragged.x, dragged.bottom(), r.x, r.bottom())
                        + corner_dist_sq(dragged.right(), dragged.bottom(), r.right(), r.bottom());
                    if dist < best_dist {
                        best_dist = dist;
                        best_idx = Some(i);
                    }
                }
                best_idx
            }
        }
    }
}

const fn corner_dist_sq(x1: i32, y1: i32, x2: i32, y2: i32) -> i128 {
    let dx = (x1 as i128) - (x2 as i128);
    let dy = (y1 as i128) - (y2 as i128);
    dx * dx + dy * dy
}
