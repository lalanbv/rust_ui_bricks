//! 純文字工具提示。宿主在同一輪讀取量測和輸入，不登記新焦點或捲動鎖。
//! 每個觸發項及開啟世代各自持有狀態。使用非同步量測的宿主應先核對視窗、掛載及幾何版次。
use crate::TooltipSpec;
pub use bricks_behavior::Rect;
use bricks_behavior::{FloatingMiddlewareInput, OverlayKind, Placement, compute_floating_position};
use bricks_tokens::GeometryRevision;

/// <summary>使用同一容器的邏輯座標。可見區須先扣除捲動裁切與安全區，文字尺寸包含內距。</summary>
#[derive(Debug, Clone, Copy)]
pub struct TooltipInput {
    pub revision: GeometryRevision,
    pub anchor: Rect,
    pub viewport: Rect,
    pub size: (i32, i32),
    pub focused: bool,
    pub hovered: bool,
    pub pointer: Option<(i32, i32)>,
    pub inline_only: bool,
}

/// <summary>行內說明保留完整文字，不屬於退出鍵可關閉的浮層。</summary>
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub enum TooltipPlan {
    #[default]
    Hidden,
    Inline,
    Floating(Rect),
}

/// <summary>純值狀態只保存連續操作所需的兩個旗標，不保存宿主資源或文字。</summary>
#[derive(Debug, Clone, Copy, Default)]
pub struct TooltipState {
    visible: bool,
    dismissed: bool,
}

impl<'a> TooltipSpec<'a> {
    /// <summary>將補充文字綁定為純提示。空白不開啟，零與非空字串保留原文。</summary>
    pub const fn plain(text: &'a str) -> Self {
        Self {
            text,
            kind: OverlayKind::Tooltip,
        }
    }

    /// <summary>供宿主建立觸發項的無障礙描述，無需移動焦點到提示內容。</summary>
    pub fn description(self) -> Option<&'a str> {
        (self.kind == OverlayKind::Tooltip && !self.text.trim().is_empty()).then_some(self.text)
    }
}

impl TooltipState {
    /// <summary>只有可見的浮動提示能接走退出鍵。宿主必須優先保留輸入法消費的事件。</summary>
    pub fn dismiss(&mut self, composing: bool) -> bool {
        if composing || !self.visible {
            return false;
        }
        self.visible = false;
        self.dismissed = true;
        true
    }

    /// <summary>本輪重新定位，只在完整可見且不覆蓋來源時浮動。滑入提示後仍能停留閱讀。</summary>
    pub fn update(&mut self, spec: TooltipSpec<'_>, input: TooltipInput) -> TooltipPlan {
        self.resolve(spec, input, || {
            let (width, height) = input.size;
            // 零間距使來源與浮層邊界相接，不必用計時器猜測指標穿越間隙的速度。
            let plan = compute_floating_position(FloatingMiddlewareInput {
                geometry_revision: input.revision,
                anchor: input.anchor,
                viewport: input.viewport,
                content_width: width,
                content_height: height,
                main_axis_offset: 0,
                cross_axis_offset: 0,
                viewport_padding: 0,
                arrow_size: 0,
                arrow_padding: 0,
                preferred: Placement::TopCenter,
                enable_flip: true,
                enable_shift: true,
            });
            (!plan.hide.escaped).then_some(plan.rect)
        })
    }

    /// <summary>供已使用分階段定位的宿主共用指標與鍵盤政策。只接受完整、未遮住觸發項的當輪候選。</summary>
    pub fn update_positioned(
        &mut self,
        spec: TooltipSpec<'_>,
        input: TooltipInput,
        candidate: Option<Rect>,
    ) -> TooltipPlan {
        self.resolve(spec, input, || candidate)
    }

    /// <summary>先決定是否需要文字，再檢查定位。沒有候選時保留鍵盤及指標可讀的行內說明。</summary>
    fn resolve(
        &mut self,
        spec: TooltipSpec<'_>,
        input: TooltipInput,
        place: impl FnOnce() -> Option<Rect>,
    ) -> TooltipPlan {
        let active = input.hovered || input.focused;
        if !active {
            self.dismissed = false;
        }
        let was_visible = core::mem::take(&mut self.visible);
        if spec.description().is_none() {
            return TooltipPlan::Hidden;
        }
        if input.inline_only {
            return TooltipPlan::Inline;
        }
        if self.dismissed || (!active && !was_visible) {
            return TooltipPlan::Hidden;
        }
        if !input.revision.is_valid() || !intersects(input.anchor, input.viewport) {
            return TooltipPlan::Hidden;
        }
        let (width, height) = input.size;
        if width <= 0 || height <= 0 {
            return TooltipPlan::Hidden;
        }
        let Some(rect) = place().filter(|r| {
            r.width == width
                && r.height == height
                && r.x >= input.viewport.x
                && r.y >= input.viewport.y
                && r.right() <= input.viewport.right()
                && r.bottom() <= input.viewport.bottom()
                && !intersects(input.anchor, *r)
        }) else {
            return if active {
                TooltipPlan::Inline
            } else {
                TooltipPlan::Hidden
            };
        };
        if active
            || (was_visible
                && input.pointer.is_some_and(|(x, y)| {
                    x >= rect.x && x < rect.right() && y >= rect.y && y < rect.bottom()
                }))
        {
            self.visible = true;
            return TooltipPlan::Floating(rect);
        }
        TooltipPlan::Hidden
    }
}

/// <summary>採半開區間，共邊不算遮擋，空矩形永遠不可見。</summary>
fn intersects(a: Rect, b: Rect) -> bool {
    a.width > 0
        && a.height > 0
        && b.width > 0
        && b.height > 0
        && a.x < b.right()
        && b.x < a.right()
        && a.y < b.bottom()
        && b.y < a.bottom()
}
