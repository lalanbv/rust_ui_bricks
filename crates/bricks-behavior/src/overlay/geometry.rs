//! 錨定浮層的量測與投影。每個開啟世代持有一個定位器，開關狀態與幾何版次以視窗仲裁器為準。
//! 輸入是同一容器內的整數邏輯像素。每輪只允許宿主修正一次內容尺寸，不會改動錨點或焦點。
use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

// 每個仲裁器的開啟世代由一開始編號，跨仲裁器的定位回報還需一個不重用的掛接識別。
static NEXT_BINDING: AtomicU64 = AtomicU64::new(1);
use bricks_tokens::{RuntimeId, WindowId};

/// <summary>不同執行期、視窗、呈現容器或開啟世代的同號版次不可混用。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoordinateSpace {
    pub runtime: RuntimeId,
    pub window: WindowId,
    pub container: MountId,
    pub open: OpenTicket,
}

/// <summary>宿主量測時即記下完整來源。回呼抵達時不可用新視窗或新版次補填。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measurement {
    pub space: CoordinateSpace,
    pub revision: GeometryRevision,
    pub rect: Rect,
}

/// <summary>扣除安全區與邊距後，再與捲動祖先或鍵盤上方的可視範圍取交集。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnchorFrame {
    anchor: Measurement,
    viewport: Rect,
}

/// <summary>允許空交集，但不能把無效尺寸或座標溢位視為有效裁切。</summary>
fn checked_rect(r: Rect) -> Result<(), BricksError> {
    if r.width < 0
        || r.height < 0
        || r.x.checked_add(r.width).is_none()
        || r.y.checked_add(r.height).is_none()
    {
        return Err(BricksError::invalid("anchor.rect"));
    }
    Ok(())
}

impl Measurement {
    /// <summary>拒絕不同來源與晚到的矩形，舊回覆不會消耗本輪的修正機會。</summary>
    fn require(
        self,
        space: CoordinateSpace,
        revision: GeometryRevision,
    ) -> Result<(), BricksError> {
        if self.space != space || !self.revision.is_valid() || self.revision != revision {
            return Err(BricksError::stale("anchor.sample"));
        }
        checked_rect(self.rect)
    }
}

impl AnchorFrame {
    /// <summary>依左、上、右、下扣除宿主安全距離。邊距超過容器時留下空視口。</summary>
    pub fn new(
        anchor: Measurement,
        container: Measurement,
        insets: [i32; 4],
    ) -> Result<Self, BricksError> {
        anchor.require(anchor.space, anchor.revision)?;
        container.require(anchor.space, anchor.revision)?;
        if insets.iter().any(|&v| v < 0) {
            return Err(BricksError::invalid("anchor.insets"));
        }
        let [left, top, right, bottom] = insets;
        let r = container.rect;
        let viewport = Rect {
            x: r.x + left.min(r.width),
            y: r.y + top.min(r.height),
            width: r.width.saturating_sub(left).saturating_sub(right).max(0),
            height: r.height.saturating_sub(top).saturating_sub(bottom).max(0),
        };
        Ok(Self { anchor, viewport })
    }

    /// <summary>逐個合併裁切矩形，無需在核心保存祖先清單。傳入鍵盤未遮擋的可視區，不傳入鍵盤本身。</summary>
    pub fn clip(mut self, visible: Measurement) -> Result<Self, BricksError> {
        visible.require(self.anchor.space, self.anchor.revision)?;
        let old = self.viewport;
        let cut = visible.rect;
        let x = old.x.max(cut.x);
        let y = old.y.max(cut.y);
        self.viewport = Rect {
            x,
            y,
            width: old.right().min(cut.right()).saturating_sub(x).max(0),
            height: old.bottom().min(cut.bottom()).saturating_sub(y).max(0),
        };
        Ok(self)
    }

    /// <summary>回傳當輪可用區域，供宿主在首次量測前限制最大寬高。</summary>
    pub const fn viewport(self) -> Rect {
        self.viewport
    }
}

/// <summary>補充文字及非模態面板的可讀下限，尺寸含內距。不可縮小時將最小尺寸設為首次實測值。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnchorPolicy {
    pub minimum: [i32; 2],
    pub gap: i32,
    pub preferred: Placement,
    pub direction: Direction,
    pub arrow_size: i32,
    pub arrow_padding: i32,
}

/// <summary>只記錄幾何與政策。偵測交替時排除版次，避免把同一尺寸的新回報視為新形狀。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shape {
    anchor: Rect,
    viewport: Rect,
    policy: AnchorPolicy,
    initial: [i32; 2],
}

/// <summary>一次性修正要求。禁止同輪重新讀取錨點、增長任一軸或以舊要求重播量測。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Remeasure {
    binding: u64,
    revision: GeometryRevision,
    maximum: [i32; 2],
}

impl Remeasure {
    /// <summary>兩軸可用尺寸上限，至少一軸要比初次量測小。</summary>
    pub const fn maximum(self) -> [i32; 2] {
        self.maximum
    }
}

/// <summary>只有通過最小尺寸及安全範圍檢查的矩形才可交給宿主。回報須由宿主另讀實際幾何。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Projection {
    binding: u64,
    plan: FloatingPlan,
}

impl Projection {
    /// <summary>取得候選幾何、實際方向與箭頭。此資訊不表示宿主已完成套用。</summary>
    pub const fn plan(self) -> FloatingPlan {
        self.plan
    }
}

/// <summary>由宿主依元件政策選擇行內說明、受限模式或拒絕。不得直接裁掉必要操作。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallback {
    HiddenAnchor,
    Unreadable,
    NoSpace,
    CorrectionFailed,
    Oscillation,
    ProjectionMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alternative {
    Description,
    Limited,
    Dialog,
    Drawer,
    FullScreen,
    Reject,
}

impl Fallback {
    /// <summary>有界量測失敗後才選擇替代呈現。錨點已隱藏或實體回報不符時，不自動升級成新的模態。</summary>
    pub const fn alternative(self, kind: OverlayKind, allow_modal: bool) -> Alternative {
        match kind {
            OverlayKind::Tooltip => Alternative::Description,
            _ if matches!(self, Self::HiddenAnchor | Self::ProjectionMismatch) => {
                Alternative::Reject
            }
            OverlayKind::Popover if allow_modal => Alternative::Dialog,
            OverlayKind::Popover => Alternative::Limited,
            OverlayKind::Menu if allow_modal => Alternative::Drawer,
            OverlayKind::Menu => Alternative::Reject,
            OverlayKind::Dialog | OverlayKind::Drawer => Alternative::FullScreen,
        }
    }
}

/// <summary>同一輪只能依序完成初測、必要時修正一次、投影及確認。過期回覆以錯誤返回，保留最新進度。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutStep {
    Remeasure(Remeasure),
    Project(Projection),
    Confirmed(FloatingPlan),
    Fallback(Fallback),
}

/// <summary>固定保存兩個輸入、相應的已確認投影與最後成功方向。不持有文字、框架節點或外部回呼。</summary>
#[derive(Debug)]
pub struct AnchorLayout {
    binding: u64,
    space: CoordinateSpace,
    revision: GeometryRevision,
    current: Option<Shape>,
    previous: Option<Shape>,
    previous_plan: Option<FloatingPlan>,
    last_placement: Option<Placement>,
    step: Option<LayoutStep>,
}

impl AnchorLayout {
    /// <summary>一個定位器只服務指定開啟世代。不可用無效識別或保留的測試值建立來源。</summary>
    pub fn attach<const N: usize>(
        stack: &mut OverlayArbiter<N>,
        space: CoordinateSpace,
    ) -> Result<Self, BricksError> {
        if !space.runtime.is_valid()
            || !space.window.is_valid()
            || !space.container.is_valid()
            || !space.open.overlay_id.is_valid()
            || !space.open.incarnation.is_valid()
        {
            return Err(BricksError::invalid("anchor.space"));
        }
        let index = stack
            .find_index(space.open)
            .ok_or_else(|| BricksError::stale("anchor.open"))?;
        if stack.anchor_bindings[index] != 0 || stack.stack[index].is_some_and(|r| r.close_pending)
        {
            return Err(BricksError::action_busy("anchor.bound"));
        }
        let binding = NEXT_BINDING
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| BricksError::quota("anchor.bindings"))?;
        stack.anchor_bindings[index] = binding;
        Ok(Self {
            space,
            binding,
            revision: GeometryRevision::INVALID,
            current: None,
            previous: None,
            previous_plan: None,
            last_placement: None,
            step: None,
        })
    }

    /// <summary>開啟世代、幾何與關閉狀態均取自既有堆疊，不另起開關狀態。</summary>
    fn live<const N: usize>(
        &self,
        stack: &OverlayArbiter<N>,
        revision: GeometryRevision,
    ) -> Result<(), BricksError> {
        let index = stack
            .find_index(self.space.open)
            .ok_or_else(|| BricksError::stale("anchor.open"))?;
        if stack.anchor_bindings[index] != self.binding
            || !stack.stack[index]
                .is_some_and(|record| record.geometry_revision == revision && !record.close_pending)
        {
            return Err(BricksError::stale("anchor.open"));
        }
        Ok(())
    }

    /// <summary>初次量測只接受新版本。若新的可視區已裁去錨點，不授權宿主顯示面板。</summary>
    pub fn measured<const N: usize>(
        &mut self,
        stack: &OverlayArbiter<N>,
        frame: AnchorFrame,
        policy: AnchorPolicy,
        size: [i32; 2],
    ) -> Result<LayoutStep, BricksError> {
        let revision = frame.anchor.revision;
        self.live(stack, revision)?;
        if frame.anchor.space != self.space || revision <= self.revision {
            return Err(BricksError::stale("anchor.frame"));
        }
        if policy.gap < 0
            || policy.arrow_size < 0
            || policy.arrow_padding < 0
            || policy.minimum.iter().any(|&v| v <= 0)
        {
            return Err(BricksError::invalid("anchor.policy"));
        }
        let shape = Shape {
            anchor: frame.anchor.rect,
            viewport: frame.viewport,
            policy,
            initial: size,
        };
        let alternating = self.previous == Some(shape) && self.current != Some(shape);
        // A、B 均已確認時不能拿最近的 B 取代 A。保存與上一次輸入成對的確認結果。
        let cached = self.previous_plan.take();
        self.previous_plan = match self.step {
            Some(LayoutStep::Confirmed(plan)) => Some(plan),
            _ => None,
        };
        self.previous = self.current.replace(shape);
        self.revision = revision;
        let next = if alternating {
            // 只沿用同一安全區、錨點、方向、內容尺寸且已證實可用的方案。舊版投影仍須重新確認。
            match cached {
                Some(plan) if [plan.rect.width, plan.rect.height] == size => {
                    LayoutStep::Project(Projection {
                        binding: self.binding,
                        plan: FloatingPlan {
                            geometry_revision: revision,
                            ..plan
                        },
                    })
                }
                _ => LayoutStep::Fallback(Fallback::Oscillation),
            }
        } else {
            self.solve(shape, size, true)
        };
        self.step = Some(next);
        Ok(next)
    }

    /// <summary>先評估真實尺寸。無解時只用最小可讀尺寸求得修正上限，不把估計值當成第二次實測。</summary>
    fn solve(&self, shape: Shape, size: [i32; 2], initial: bool) -> LayoutStep {
        let p = shape.policy;
        if size[0] < p.minimum[0] || size[1] < p.minimum[1] {
            return LayoutStep::Fallback(Fallback::Unreadable);
        }
        let candidate = |[width, height]: [i32; 2]| {
            compute_oriented(
                FloatingMiddlewareInput {
                    geometry_revision: self.revision,
                    anchor: shape.anchor,
                    viewport: shape.viewport,
                    content_width: width,
                    content_height: height,
                    main_axis_offset: p.gap,
                    cross_axis_offset: 0,
                    viewport_padding: 0,
                    arrow_size: p.arrow_size,
                    arrow_padding: p.arrow_padding,
                    preferred: p.preferred,
                    enable_flip: true,
                    enable_shift: true,
                },
                p.direction,
                self.last_placement,
            )
        };
        let plan = candidate(size);
        if plan.hide.reference_hidden {
            return LayoutStep::Fallback(Fallback::HiddenAnchor);
        }
        if !plan.hide.escaped && plan.available_width >= size[0] && plan.available_height >= size[1]
        {
            return LayoutStep::Project(Projection {
                binding: self.binding,
                plan,
            });
        }
        if !initial {
            return LayoutStep::Fallback(Fallback::CorrectionFailed);
        }
        let small = candidate(p.minimum);
        let maximum = [
            size[0].min(small.available_width),
            size[1].min(small.available_height),
        ];
        if maximum[0] < p.minimum[0] || maximum[1] < p.minimum[1] || maximum == size {
            return LayoutStep::Fallback(Fallback::NoSpace);
        }
        LayoutStep::Remeasure(Remeasure {
            binding: self.binding,
            revision: self.revision,
            maximum,
        })
    }

    /// <summary>一次修正結束後只可投影或回退。重複及跨視窗回報不得消耗其他要求。</summary>
    pub fn corrected<const N: usize>(
        &mut self,
        stack: &OverlayArbiter<N>,
        ticket: Remeasure,
        size: [i32; 2],
    ) -> Result<LayoutStep, BricksError> {
        self.live(stack, ticket.revision)?;
        if self.step != Some(LayoutStep::Remeasure(ticket)) {
            return Err(BricksError::stale("anchor.correction"));
        }
        let shape = self
            .current
            .ok_or_else(|| BricksError::stale("anchor.frame"))?;
        let next = if size[0] > ticket.maximum[0] || size[1] > ticket.maximum[1] {
            LayoutStep::Fallback(Fallback::CorrectionFailed)
        } else {
            self.solve(shape, size, false)
        };
        self.step = Some(next);
        Ok(next)
    }

    /// <summary>只接受同一座標空間的當輪實際矩形。投影偏移後直接回退，禁止重新量測形成無界回授。</summary>
    pub fn acknowledge<const N: usize>(
        &mut self,
        stack: &OverlayArbiter<N>,
        projection: Projection,
        actual: Measurement,
    ) -> Result<LayoutStep, BricksError> {
        self.live(stack, self.revision)?;
        if self.step != Some(LayoutStep::Project(projection)) {
            return Err(BricksError::stale("anchor.projection"));
        }
        actual.require(self.space, self.revision)?;
        let next = if actual.rect == projection.plan.rect {
            self.last_placement = Some(projection.plan.placement);
            LayoutStep::Confirmed(projection.plan)
        } else {
            LayoutStep::Fallback(Fallback::ProjectionMismatch)
        };
        self.step = Some(next);
        Ok(next)
    }
}
