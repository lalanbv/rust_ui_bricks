//! 拖曳的邏輯點與放置線。所有計算只讀取排版結果，不取樣動畫、主題或螢幕倍率。
use super::{
    DropPosition, GeometryRevision, ManipulationEngine, ManipulationId, ManipulationPhase,
};
use bricks_tokens::Direction;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoordinateSpace {
    Window,
    Container,
    Preview,
}

/// <summary>同一視窗一次量測的邏輯座標，預覽原點是未做視覺變換的左上角。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DragFrame {
    pub revision: GeometryRevision,
    pub container_in_window: (i32, i32),
    pub scroll: (i32, i32),
    pub preview_in_window: (i32, i32),
}

/// <summary>保留取樣時的版次與所屬空間，跨空間時必須經過同版量測。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DragPoint {
    pub revision: GeometryRevision,
    pub space: CoordinateSpace,
    pub x: i32,
    pub y: i32,
}

impl DragFrame {
    /// <summary>容器座標包含已捲出視窗的內容。先擴寬再相減，允許極端原點互相抵消。</summary>
    fn origin(self, space: CoordinateSpace) -> (i64, i64) {
        let wide = |(x, y): (i32, i32)| (i64::from(x), i64::from(y));
        match space {
            CoordinateSpace::Window => (0, 0),
            CoordinateSpace::Container => {
                let (x, y) = wide(self.container_in_window);
                (x - i64::from(self.scroll.0), y - i64::from(self.scroll.1))
            }
            CoordinateSpace::Preview => wide(self.preview_in_window),
        }
    }

    /// <summary>同空間亦核對版次。超出可表示範圍時不裁到邊緣，以免變成另一個合法命中。</summary>
    pub fn convert(self, point: DragPoint, space: CoordinateSpace) -> Option<DragPoint> {
        if !self.revision.is_valid() || point.revision != self.revision {
            return None;
        }
        let (x, y) = self.origin(point.space);
        let (dx, dy) = self.origin(space);
        Some(DragPoint {
            revision: self.revision,
            space,
            x: i32::try_from(i64::from(point.x) + x - dx).ok()?,
            y: i32::try_from(i64::from(point.y) + y - dy).ok()?,
        })
    }
}

/// <summary>目標的實際排版矩形，縮排從閱讀起側算到展開圖示。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropBounds {
    pub origin: DragPoint,
    pub width: i32,
    pub height: i32,
    pub indent: u32,
    pub direction: Direction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndicatorGeometry {
    Line { left: DragPoint, right: DragPoint },
    Outline { min: DragPoint, max: DragPoint },
}

impl DropBounds {
    /// <summary>垂直清單的前後線沿上下邊緣放置，樹內放置使用完整內框。預覽不能作為命中來源。</summary>
    pub fn indicator(self, position: DropPosition) -> Option<IndicatorGeometry> {
        let p = self.origin;
        let inset = i32::try_from(self.indent).ok()?;
        if !p.revision.is_valid()
            || p.space == CoordinateSpace::Preview
            || self.width <= inset
            || self.height <= 0
        {
            return None;
        }
        let mut left = p;
        let mut right = DragPoint {
            x: p.x.checked_add(self.width)?,
            y: p.y.checked_add(self.height)?,
            ..p
        };
        if self.direction.is_rtl() {
            right.x -= inset;
        } else {
            left.x += inset;
        }
        match position {
            DropPosition::Before => right.y = left.y,
            DropPosition::After => left.y = right.y,
            DropPosition::Inside => {
                return Some(IndicatorGeometry::Outline {
                    min: left,
                    max: right,
                });
            }
        }
        Some(IndicatorGeometry::Line { left, right })
    }
}

impl ManipulationEngine {
    /// <summary>沒有跨過門檻、量測已換版或已經放開時，預覽與放置指示器都不可再繪製。</summary>
    pub fn can_preview(&self, id: ManipulationId, revision: GeometryRevision) -> bool {
        self.current_id == Some(id)
            && self.phase == ManipulationPhase::Active
            && self.geometry_revision == revision
            && self.tracking.is_some()
    }

    /// <summary>利用最新通過資格檢查的目標計算，不允許延後回覆自行指定放置位置。</summary>
    pub fn indicator(
        &self,
        id: ManipulationId,
        key: u64,
        bounds: DropBounds,
    ) -> Option<IndicatorGeometry> {
        let (target, position) = self.drag_target(id, bounds.origin.revision)?;
        if target != key {
            return None;
        }
        bounds.indicator(position)
    }
}
