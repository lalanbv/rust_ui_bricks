//! 視窗指標正規化。宿主提供同一指標鏈的序號、邏輯座標與當次量測結果。
use super::{
    BricksError, DropPosition, DropProposal, GeometryRevision, InputId, ManipulationEngine,
    ManipulationId, ManipulationKind, ManipulationPhase, PointerSerial,
};
use bricks_tokens::PayloadHandle;

/// <summary>宿主只能為成功跨過門檻的指標安裝下列其中一種監聽。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    Pointer,
    Window,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerKind {
    Mouse,
    Touch,
    Pen,
}

/// <summary>同一實體觸控的兩種框架通知必須映射到相同序號。每次新按下嚴格遞增。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NormalizedPointer {
    pub kind: PointerKind,
    pub serial: PointerSerial,
    pub x: i32,
    pub y: i32,
    pub primary_down: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragAxis {
    Horizontal,
    Vertical,
}

/// <summary>宿主按手指當下的移動方向檢查沿途容器的餘裕。</summary>
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollRoom {
    pub horizontal: bool,
    pub vertical: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DragPolicy {
    pub threshold: i32,
    pub capture: Capture,
    pub can_start: bool,
}
impl Default for DragPolicy {
    /// <summary>三個邏輯像素，未提供捕捉能力的宿主使用視窗監聽。</summary>
    fn default() -> Self {
        Self {
            threshold: 3,
            capture: Capture::Window,
            can_start: true,
        }
    }
}

/// <summary>當次量測推導的放置位置。父子關係和相鄰鍵來自權威資料，不依賴畫面索引。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropTarget {
    pub key: u64,
    pub position: DropPosition,
    pub can_drop: bool,
    pub related: bool,
    pub previous: Option<u64>,
    pub next: Option<u64>,
}

impl DropTarget {
    /// <summary>在半開區間內按中心或四分位命中。擴大整數後再計算，奇數高度不丟失尾端。</summary>
    pub fn position_at(offset: i32, extent: i32, tree: bool) -> Option<DropPosition> {
        if offset < 0 || offset >= extent {
            return None;
        }
        let quarter = 4 * i64::from(offset) / i64::from(extent);
        Some(match (tree, quarter) {
            (true, 1 | 2) => DropPosition::Inside,
            (_, 0 | 1) => DropPosition::Before,
            _ => DropPosition::After,
        })
    }

    /// <summary>來源已緊鄰放置線、自身或結構循環時，連候選指示器都不產生。</summary>
    fn accepts(self, source: u64) -> bool {
        self.can_drop
            && !self.related
            && self.key != source
            && match self.position {
                DropPosition::Before => self.previous != Some(source),
                DropPosition::After => self.next != Some(source),
                DropPosition::Inside => true,
            }
    }
}

/// <summary>一次輸入最多產生一筆變動。只有 Started 安裝監聽，結束時取下監聽。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerStep {
    Ignored,
    Pending,
    YieldedToScroll,
    Started(DragAxis),
    Moved(DragAxis),
    Released(Option<DropProposal>),
    Cancelled,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Tracking {
    capture: Capture,
    kind: PointerKind,
    axis: Option<DragAxis>,
    pub(super) target: Option<(u64, DropPosition)>,
    payload: PayloadHandle,
}

impl ManipulationEngine {
    /// <summary>預備時只記錄來源和應用槽。重送同一按下只取得原識別，不重設座標或啟動監聽。</summary>
    pub fn begin_drag(
        &mut self,
        source: u64,
        input: InputId,
        down: NormalizedPointer,
        policy: DragPolicy,
        geometry: GeometryRevision,
        slot: u32,
    ) -> Result<ManipulationId, BricksError> {
        if !down.primary_down
            || !policy.can_start
            || !input.is_valid()
            || !down.serial.is_valid()
            || !geometry.is_valid()
        {
            return Err(BricksError::invalid("drag.ineligible"));
        }
        if let Some(track) = self.tracking {
            if self.pointer_serial == Some(down.serial)
                && self.source_key == source
                && self.input_id == Some(input)
            {
                return Ok(track.payload.manipulation);
            }
            return Err(BricksError::action_busy("drag.other_pointer"));
        }
        if down.serial <= self.last_serial {
            return Err(BricksError::stale("drag.old_serial"));
        }
        let manipulation = self.arm(
            ManipulationKind::DragReorder,
            source,
            input,
            down.serial,
            down.x,
            down.y,
            policy.threshold,
            geometry,
        )?;
        self.tracking = Some(Tracking {
            capture: policy.capture,
            kind: down.kind,
            axis: None,
            target: None,
            payload: PayloadHandle { manipulation, slot },
        });
        Ok(manipulation)
    }

    /// <summary>槽位只供本次拖曳讀取，應用在放開時自行接續業務資料的所有權。</summary>
    pub fn drag_payload(&self, id: ManipulationId) -> Option<PayloadHandle> {
        self.tracking
            .map(|t| t.payload)
            .filter(|p| p.manipulation == id)
    }

    /// <summary>只有跨過門檻才要求宿主捕捉。</summary>
    pub fn capture(&self) -> Option<Capture> {
        self.tracking
            .filter(|t| t.axis.is_some())
            .map(|t| t.capture)
    }

    /// <summary>每次更新提供同版量測選出的唯一目標。重複通知或舊回呼不發布任何變動。</summary>
    pub fn retarget(
        &mut self,
        id: ManipulationId,
        geometry: GeometryRevision,
        candidate: Option<DropTarget>,
    ) -> bool {
        if self.current_id != Some(id)
            || self.phase != ManipulationPhase::Active
            || geometry != self.geometry_revision
        {
            return false;
        }
        let Some(track) = self.tracking.as_mut() else {
            return false;
        };
        let next = candidate
            .filter(|t| t.accepts(self.source_key))
            .map(|t| (t.key, t.position));
        let changed = track.target != next;
        track.target = next;
        changed
    }

    /// <summary>延遲繪圖需同時核對拖曳識別與幾何版次。</summary>
    pub fn drag_target(
        &self,
        id: ManipulationId,
        geometry: GeometryRevision,
    ) -> Option<(u64, DropPosition)> {
        if self.current_id != Some(id) || geometry != self.geometry_revision {
            return None;
        }
        self.tracking?.target
    }

    /// <summary>移動時先裁決觸控捲動，再一次鎖軸。失去主鍵視為放開，只使用最後一次有效量測。</summary>
    pub fn drag_sample(
        &mut self,
        id: ManipulationId,
        sample: NormalizedPointer,
        room: ScrollRoom,
    ) -> PointerStep {
        let Some(track) = self.tracking else {
            return PointerStep::Ignored;
        };
        if self.current_id != Some(id)
            || self.pointer_serial != Some(sample.serial)
            || track.kind != sample.kind
        {
            return PointerStep::Ignored;
        }
        if !sample.primary_down {
            if let Some((key, pos)) = track.target {
                return match self.pointer_up_drop(id, key, pos, false, self.geometry_revision) {
                    Ok(ticket) => PointerStep::Released(ticket),
                    Err(_) => PointerStep::Cancelled,
                };
            }
            self.cancel(Some(id));
            return if track.axis.is_some() {
                PointerStep::Cancelled
            } else {
                PointerStep::Released(None)
            };
        }
        if let Some(axis) = track.axis {
            return PointerStep::Moved(axis);
        }
        let dx = sample.x.abs_diff(self.start_x);
        let dy = sample.y.abs_diff(self.start_y);
        if dx.max(dy) <= self.threshold_px as u32 {
            return PointerStep::Pending;
        }
        let (axis, scroll) = if dx > dy {
            (DragAxis::Horizontal, room.horizontal)
        } else {
            (DragAxis::Vertical, room.vertical)
        };
        if sample.kind == PointerKind::Touch && scroll {
            self.cancel(Some(id));
            return PointerStep::YieldedToScroll;
        }
        self.phase = ManipulationPhase::Active;
        self.tracking = Some(Tracking {
            axis: Some(axis),
            ..track
        });
        PointerStep::Started(axis)
    }
}

/// <summary>容器內側 32 邏輯像素的線性速度。狹小容器以中線區分兩側，離開即停止。</summary>
pub fn scroll_velocity(offset: f32, extent: f32) -> f32 {
    if !extent.is_finite()
        || !offset.is_finite()
        || extent <= 0.0
        || offset < 0.0
        || offset > extent
    {
        return 0.0;
    }
    let band = (extent * 0.5).min(32.0);
    if band <= 0.0 {
        return 0.0;
    }
    let depth = if offset < band {
        offset - band
    } else {
        (band - (extent - offset)).max(0.0)
    };
    (depth / band).clamp(-1.0, 1.0) * 1200.0
}
