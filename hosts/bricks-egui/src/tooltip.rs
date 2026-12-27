//! 只畫補充文字，不建立會取得焦點的視窗。觸發控制項仍是無障礙樹的閱讀入口。
use super::{BricksUi, color};
use bricks_adapters::tooltip::TooltipHandle;
use bricks_components::{TooltipInput, TooltipPlan, TooltipSpec, TooltipState, tooltip::Rect};
use bricks_tokens::GeometryRevision;
use egui::{LayerId, Order, Response, TextStyle, Ui, pos2, vec2};

/// <summary>以整數向外包住來源，向內取整視口，避免半個邏輯像素遮住文字。</summary>
fn bounds(r: egui::Rect, inside: bool) -> Rect {
    let (min, max) = if inside {
        (r.min.ceil(), r.max.floor())
    } else {
        (r.min.floor(), r.max.ceil())
    };
    Rect {
        x: min.x as i32,
        y: min.y as i32,
        width: (max.x - min.x) as i32,
        height: (max.y - min.y) as i32,
    }
}

impl BricksUi<'_> {
    /// <summary>每個觸發項持有獨立狀態。呼叫端在父層退出前先呼叫狀態的 dismiss，並保留訊息區供行內回退。</summary>
    pub fn tooltip(
        &self,
        ui: &mut Ui,
        trigger: &Response,
        state: &mut TooltipState,
        spec: TooltipSpec<'_>,
        inline_only: bool,
    ) -> TooltipPlan {
        self.render_tooltip(
            ui,
            trigger,
            spec,
            inline_only,
            |input| state.update(spec, input),
            None,
        )
    }

    /// <summary>從當輪繪製清單讀回背景矩形與裁切範圍，另檢查文字已送入同一層。</summary>
    pub fn measured_tooltip(
        &self,
        ui: &mut Ui,
        trigger: &Response,
        handle: &TooltipHandle,
        spec: TooltipSpec<'_>,
        inline_only: bool,
    ) -> TooltipPlan {
        self.render_tooltip(
            ui,
            trigger,
            spec,
            inline_only,
            |input| handle.project_input(spec, input),
            Some(handle),
        )
    }

    /// <summary>兩種接入共用字形量測與焦點描述。保留原有同步狀態呼叫者的生命週期。</summary>
    fn render_tooltip(
        &self,
        ui: &mut Ui,
        trigger: &Response,
        spec: TooltipSpec<'_>,
        inline_only: bool,
        project: impl FnOnce(TooltipInput) -> TooltipPlan,
        handle: Option<&TooltipHandle>,
    ) -> TooltipPlan {
        let ctx = ui.ctx();
        if let Some(text) = spec.description() {
            ctx.accesskit_node_builder(trigger.id, |n| n.set_description(text));
        }
        let text = color(self.tokens.surface.canvas_background);
        let panel = color(self.tokens.surface.text);
        let font = TextStyle::Body.resolve(ui.style());
        let galley = ui.painter().layout_no_wrap(spec.text.into(), font, text);
        let viewport = ctx.content_rect();
        let clipped = trigger.rect.intersect(ui.clip_rect());
        let input = TooltipInput {
            revision: GeometryRevision::from_raw(ctx.cumulative_frame_nr().saturating_add(1))
                .unwrap_or(GeometryRevision::INVALID),
            anchor: bounds(clipped, false),
            viewport: bounds(viewport, true),
            size: (
                (galley.size().x.ceil() as i32).saturating_add(20),
                (galley.size().y.ceil() as i32).saturating_add(12),
            ),
            focused: trigger.has_focus(),
            hovered: trigger.hovered(),
            pointer: ctx
                .pointer_hover_pos()
                .map(|p| (p.x.floor() as i32, p.y.floor() as i32)),
            inline_only,
        };
        let plan = project(input);
        if let TooltipPlan::Floating(rect) = plan {
            let area = egui::Rect::from_min_size(
                pos2(rect.x as f32, rect.y as f32),
                vec2(rect.width as f32, rect.height as f32),
            );
            let painter = ctx
                .layer_painter(LayerId::new(Order::Tooltip, trigger.id.with("hint")))
                .with_clip_rect(viewport);
            let index = painter.rect_filled(area, self.tokens.overlay.radius_px as f32, panel);
            painter.galley(area.min + vec2(10., 6.), galley, text);
            if let Some(h) = handle
                && let Some(ticket) = h.pending()
            {
                let observed = ctx.graphics(|g| {
                    let mut entries = g.get(painter.layer_id())?.all_entries();
                    let entry = entries.nth(index.0)?;
                    let egui::Shape::Rect(shape) = &entry.shape else {
                        return None;
                    };
                    let egui::Shape::Text(label) = &entries.next()?.shape else {
                        return None;
                    };
                    if label.galley.text() != spec.text {
                        return None;
                    }
                    Some(bounds(shape.rect.intersect(entry.clip_rect), true))
                });
                if let Some(observed) = observed
                    && !ticket.acknowledge(observed)
                {
                    ctx.request_repaint();
                }
                return h.plan();
            }
        }
        plan
    }
}
