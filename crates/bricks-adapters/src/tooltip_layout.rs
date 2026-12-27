//! 每個提示掛載獨立持有一個分階段定位器。內容以單行實測尺寸作可讀下限，放不下時交回行內說明。
use bricks_behavior::{
    DismissPolicy, DismissReason, FocusScope, LayerClass, Modality, OpenOverlayRequest,
    OverlayArbiter, OverlayKind, Placement, Rect, ScrollPolicy,
    overlay::geometry::{
        AnchorFrame, AnchorLayout, AnchorPolicy, CoordinateSpace, LayoutStep, Measurement,
    },
};
use bricks_tokens::{
    BricksError, Direction, GeometryRevision, MountId, OverlayId, RuntimeId, WindowId,
};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_WINDOW: AtomicU64 = AtomicU64::new(1);

/// <summary>同一掛載內只比較會影響定位的幾何。焦點切換、指標移動及純換色不耗用新幾何版次。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shape {
    anchor: Rect,
    viewport: Rect,
    size: [i32; 2],
}

#[derive(Debug)]
struct Active {
    layout: AnchorLayout,
    space: CoordinateSpace,
    revision: GeometryRevision,
    sequence: u64,
    received: bool,
    shape: Option<Shape>,
    step: Option<LayoutStep>,
}

/// <summary>同步與跨程序宿主共用同一規格。橋接另須核對頁面、明細世代及當輪量測的回覆順序。</summary>
#[derive(Debug, Default)]
pub struct TooltipLayout {
    stack: OverlayArbiter<1>,
    active: Option<Active>,
    window: Option<WindowId>,
}

impl TooltipLayout {
    /// <summary>局部堆疊只管理一個純提示，不取得真正視窗的焦點或背景捲動鎖。識別僅限此掛載的局部座標空間。</summary>
    fn begin(&mut self) -> Result<(), BricksError> {
        let window = match self.window {
            Some(w) => w,
            None => {
                let raw = NEXT_WINDOW
                    .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
                    .map_err(|_| BricksError::quota("tooltip.windows"))?;
                let w = WindowId::try_from(raw)?;
                self.window = Some(w);
                w
            }
        };
        let revision = GeometryRevision::try_from(1)?;
        let container = MountId::try_from(1)?;
        let runtime = RuntimeId::try_from(1)?;
        let open = self.stack.open(OpenOverlayRequest {
            overlay_id: OverlayId::try_from(1)?,
            kind: OverlayKind::Tooltip,
            source_scope: None,
            trigger_mount: Some(MountId::try_from(2)?),
            modality: Modality::NonModal,
            focus_scope: FocusScope::None,
            dismiss: DismissPolicy {
                escape: true,
                outside_pointer: false,
                interceptable: false,
            },
            scroll: ScrollPolicy::Reposition,
            layer: LayerClass::Tooltip,
            opening_input: None,
            geometry_revision: revision,
        })?;
        let space = CoordinateSpace {
            runtime,
            window,
            container,
            open,
        };
        let layout = match AnchorLayout::attach(&mut self.stack, space) {
            Ok(layout) => layout,
            Err(error) => {
                self.stack.request_dismiss(
                    open,
                    DismissReason::ForceUnmount,
                    None,
                    None,
                    revision,
                    false,
                )?;
                return Err(error);
            }
        };
        self.active = Some(Active {
            layout,
            space,
            revision,
            sequence: 0,
            received: false,
            shape: None,
            step: None,
        });
        Ok(())
    }

    /// <summary>只在幾何實質改變時推進版次。無法完整容納文字時不授權繪製裁短的矩形。</summary>
    pub fn measure(
        &mut self,
        anchor: Rect,
        viewport: Rect,
        size: [i32; 2],
    ) -> Result<Option<Rect>, BricksError> {
        let shape = Shape {
            anchor,
            viewport,
            size,
        };
        if self.active.is_none() {
            self.begin()?;
        }
        let current = self
            .active
            .as_mut()
            .ok_or_else(|| BricksError::stale("tooltip.unmounted"))?;
        // 繪製序號獨立於幾何版次，即使位置相同也只允許本輪回覆一次。
        current.sequence = current
            .sequence
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("tooltip.sequence"))?;
        current.received = false;
        if current.shape != Some(shape) {
            if current.shape.is_some() {
                let next = GeometryRevision::try_from(current.revision.raw().saturating_add(1))?;
                if !self.stack.advance_geometry(current.space.open, next) {
                    return Err(BricksError::stale("tooltip.geometry"));
                }
                current.revision = next;
            }
            // 先撤銷舊方案，即使這次宿主量測無效，也不得保留原先的確認。
            current.shape = Some(shape);
            current.step = None;
            let reading = |rect| Measurement {
                space: current.space,
                revision: current.revision,
                rect,
            };
            let frame = AnchorFrame::new(reading(anchor), reading(viewport), [0; 4])?;
            let policy = AnchorPolicy {
                minimum: size,
                gap: 0,
                preferred: Placement::TopCenter,
                direction: Direction::Ltr,
                arrow_size: 0,
                arrow_padding: 0,
            };
            current.step = Some(current.layout.measured(&self.stack, frame, policy, size)?);
        }
        Ok(match current.step {
            Some(LayoutStep::Project(p)) => Some(p.plan().rect),
            Some(LayoutStep::Confirmed(plan)) => Some(plan.rect),
            _ => None,
        })
    }

    /// <summary>產生只屬於目前容器和版次的回報票。使用者不能透過票據修改計畫或來源。</summary>
    pub fn pending(&self) -> Option<TooltipGeometry> {
        let current = self.active.as_ref()?;
        if !current.received
            && matches!(
                current.step,
                Some(LayoutStep::Project(_) | LayoutStep::Confirmed(_))
            )
        {
            return Some(TooltipGeometry {
                sequence: current.sequence,
                space: current.space,
                revision: current.revision,
            });
        }
        None
    }

    /// <summary>只接受宿主另讀的實際矩形。相同幾何下重繪仍檢查位置，錯位後維持行內回退直至幾何更新或重開。</summary>
    pub fn acknowledge(&mut self, ticket: TooltipGeometry, actual: Rect) -> bool {
        if self.pending() != Some(ticket) {
            return false;
        }
        let Some(current) = self.active.as_mut() else {
            return false;
        };
        current.received = true;
        let measurement = Measurement {
            space: ticket.space,
            revision: ticket.revision,
            rect: actual,
        };
        current.step = match current.step {
            Some(LayoutStep::Project(p)) => {
                current.layout.acknowledge(&self.stack, p, measurement).ok()
            }
            Some(LayoutStep::Confirmed(plan)) if actual == plan.rect => {
                Some(LayoutStep::Confirmed(plan))
            }
            _ => None,
        };
        self.confirmed().is_some()
    }

    /// <summary>只有已回報的幾何才可作為實測結果。</summary>
    pub fn confirmed(&self) -> Option<Rect> {
        match self.active.as_ref().filter(|c| c.received)?.step {
            Some(LayoutStep::Confirmed(p)) => Some(p.rect),
            _ => None,
        }
    }

    /// <summary>離開或卸載後，下一次啟用一定獲得新的開啟世代。</summary>
    pub fn close(&mut self) {
        if let Some(current) = self.active.take() {
            let _ = self.stack.request_dismiss(
                current.space.open,
                DismissReason::ForceUnmount,
                None,
                None,
                current.revision,
                false,
            );
        }
    }
}

/// <summary>保留在本機的量測回報資格，跨程序使用受控序號對應，不能由網頁組裝內部識別。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooltipGeometry {
    sequence: u64,
    space: CoordinateSpace,
    revision: GeometryRevision,
}
