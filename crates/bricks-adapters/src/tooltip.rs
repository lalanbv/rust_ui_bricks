//! 將視窗中同一個觸發項的輸入、量測和繪製放在同一份狀態。只在建立掛載時配置。
//! 視窗或明細重開應建立新把手，尚未完成的舊畫面只能改變自身的狀態。
pub use crate::tooltip_layout::{TooltipGeometry, TooltipLayout};
pub use bricks_components::tooltip::Rect as TooltipRect;
use bricks_components::{TooltipInput, TooltipPlan, TooltipSpec, TooltipState, tooltip::Rect};
use bricks_tokens::GeometryRevision;
use std::{cell::RefCell, rc::Rc};

/// <summary>單執行緒的繪製把手。複製把手可在不同框架階段共用同一筆狀態。</summary>
#[derive(Default, Clone, Debug)]
pub struct TooltipHandle(Rc<RefCell<Frame>>);

#[derive(Default, Debug)]
struct Frame {
    layout: TooltipLayout,
    interaction: TooltipState,
    plan: TooltipPlan,
    revision: u64,
    painted: bool,
}

/// <summary>錨點與視口依次為左、上、寬、高，單位為同一容器內的邏輯像素。</summary>
#[derive(Clone, Copy, Debug)]
pub struct TooltipMetrics {
    pub anchor: [f32; 4],
    pub viewport: [f32; 4],
    pub size: [f32; 2],
    pub pointer: Option<[f32; 2]>,
    pub focused: bool,
    pub inline_only: bool,
}

/// <summary>向外取整觸發區，向內取整視口。不可用的尺寸直接交付空矩形，不把無效座標投射到原點。</summary>
fn bounds([x, y, w, h]: [f32; 4], inward: bool) -> Rect {
    let empty = Rect {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    };
    if w <= 0.
        || h <= 0.
        || ![x, y, x + w, y + h]
            .iter()
            .all(|n| n.is_finite() && n.abs() < i32::MAX as f32)
    {
        return empty;
    }
    let axis = |a: f32, b: f32| {
        let (start, end) = if inward {
            (a.ceil(), b.floor())
        } else {
            (a.floor(), b.ceil())
        };
        (
            start as i32,
            (end as i32).saturating_sub(start as i32).max(0),
        )
    };
    let (x, width) = axis(x, x + w);
    let (y, height) = axis(y, y + h);
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// <summary>半開矩形避免同一指標同時落在相鄰兩個按鈕。</summary>
fn contains(r: Rect, x: i32, y: i32) -> bool {
    x >= r.x && x < r.right() && y >= r.y && y < r.bottom()
}

impl TooltipHandle {
    /// <summary>每次定位只允許當輪的成功繪製回報。舊版次即使與新矩形相同仍然失效。</summary>
    pub fn project(&self, spec: TooltipSpec<'_>, metrics: TooltipMetrics) -> TooltipPlan {
        let anchor = bounds(metrics.anchor, false);
        let viewport = bounds(metrics.viewport, true);
        let pointer = metrics
            .pointer
            .filter(|p| p.iter().all(|n| n.is_finite() && n.abs() < i32::MAX as f32))
            .map(|[x, y]| (x.floor() as i32, y.floor() as i32));
        let hovered =
            pointer.is_some_and(|(x, y)| contains(anchor, x, y) && contains(viewport, x, y));
        let [w, h] = metrics.size;
        let size = if w.is_finite() && h.is_finite() {
            (w.ceil() as i32, h.ceil() as i32)
        } else {
            (0, 0)
        };
        self.project_input(
            spec,
            TooltipInput {
                revision: GeometryRevision::from_raw(1).unwrap_or(GeometryRevision::INVALID),
                anchor,
                viewport,
                size,
                focused: metrics.focused,
                hovered,
                pointer,
                inline_only: metrics.inline_only,
            },
        )
    }

    /// <summary>保留原生命中判斷。同步輸入的版次必須有效，宿主重繪序號和幾何版次由掛載分開管理。</summary>
    pub fn project_input(&self, spec: TooltipSpec<'_>, input: TooltipInput) -> TooltipPlan {
        let mut f = self.0.borrow_mut();
        let Some(next) = f.revision.checked_add(1) else {
            *f = Frame {
                revision: u64::MAX,
                ..Frame::default()
            };
            return TooltipPlan::Hidden;
        };
        f.revision = next;
        f.painted = false;
        let eligible = spec.description().is_some()
            && !input.inline_only
            && input.revision.is_valid()
            && (input.focused || input.hovered || matches!(f.plan, TooltipPlan::Floating(_)));
        let candidate = if eligible {
            f.layout
                .measure(input.anchor, input.viewport, [input.size.0, input.size.1])
                .ok()
                .flatten()
        } else {
            None
        };
        f.plan = f.interaction.update_positioned(spec, input, candidate);
        if !eligible || f.plan == TooltipPlan::Hidden {
            f.layout.close();
        }
        f.plan
    }

    /// <summary>取得當輪由宿主實際讀回的矩形。僅呼叫繪製而沒有量測時不回報成功。</summary>
    pub fn confirmed(&self) -> Option<Rect> {
        let f = self.0.borrow();
        if f.painted {
            f.layout.confirmed()
        } else {
            None
        }
    }

    /// <summary>只讀目前決定，呼叫端據此保留行內說明的位置。</summary>
    pub fn plan(&self) -> TooltipPlan {
        self.0.borrow().plan
    }

    /// <summary>浮動計畫與掛載共同形成回報憑證。無法繪製的計畫不可取得憑證。</summary>
    pub fn pending(&self) -> Option<TooltipPaint> {
        let f = self.0.borrow();
        if let TooltipPlan::Floating(rect) = f.plan {
            return Some(TooltipPaint {
                handle: self.clone(),
                revision: f.revision,
                rect,
            });
        }
        None
    }

    /// <summary>已呼叫對應的繪製介面，不代表顯示器已呈現該幀。</summary>
    pub fn painted(&self) -> bool {
        self.0.borrow().painted
    }

    /// <summary>退出時使舊畫面的回報失效，同時避免下一幀因焦點仍在而立即重開。</summary>
    pub fn dismiss(&self, composing: bool) -> bool {
        let mut f = self.0.borrow_mut();
        if !f.interaction.dismiss(composing) {
            return false;
        }
        f.plan = TooltipPlan::Hidden;
        f.painted = false;
        f.layout.close();
        true
    }
}

/// <summary>單次繪製憑證只歸屬於取得它的掛載。延後繪製時也能再檢查目前版次。</summary>
#[derive(Debug)]
pub struct TooltipPaint {
    handle: TooltipHandle,
    revision: u64,
    rect: Rect,
}

impl TooltipPaint {
    /// <summary>只供仍有效的當輪繪製使用。</summary>
    pub fn rect(&self) -> Option<Rect> {
        let f = self.handle.0.borrow();
        (f.revision == self.revision && f.plan == TooltipPlan::Floating(self.rect))
            .then_some(self.rect)
    }
    /// <summary>成功繪製後回報。重排、收起或換代前取得的憑證不能確認目前畫面。</summary>
    pub fn complete(&self) -> bool {
        if self.rect().is_none() {
            return false;
        }
        let mut f = self.handle.0.borrow_mut();
        if f.painted {
            return false;
        }
        f.painted = true;
        true
    }

    /// <summary>用相同的容器座標核對原生版面或繪製清單。錯位必須改用行內說明，重複回報與舊票不影響新畫面。</summary>
    pub fn acknowledge(&self, actual: Rect) -> bool {
        if self.rect().is_none() {
            return false;
        }
        let mut f = self.handle.0.borrow_mut();
        if f.painted {
            return false;
        }
        let Some(ticket) = f.layout.pending() else {
            return false;
        };
        if !f.layout.acknowledge(ticket, actual) {
            f.plan = TooltipPlan::Inline;
            f.interaction = TooltipState::default();
            return false;
        }
        f.painted = true;
        true
    }
}
