//! 錨點與可見範圍共用相同的邏輯座標。箭頭依最終方位與偏移繪製。
use crate::{
    View,
    behavior::{
        FloatingMiddlewareInput, FloatingPlan, FloatingSide, Placement, Rect,
        compute_floating_position,
    },
    skin::*,
    tokens::GeometryRevision,
};
/// <summary>以單次同步量測求解位置。視窗或錨點不可見時省略提示。</summary>
pub fn tooltip_plan(
    anchor: Box2,
    viewport: Box2,
    size: (i32, i32),
    preferred: Placement,
) -> Option<FloatingPlan> {
    if viewport.2 < 34 || viewport.3 < 26 || size.0 < 32 || size.1 < 24 || size.1 > viewport.3 - 2 {
        return None;
    }
    let rect = |(x, y, width, height)| Rect {
        x,
        y,
        width,
        height,
    };
    let plan = compute_floating_position(FloatingMiddlewareInput {
        geometry_revision: GeometryRevision::from_raw(1)?,
        anchor: rect(anchor),
        viewport: rect(viewport),
        content_width: size.0.min(viewport.2 - 2),
        content_height: size.1,
        main_axis_offset: 6,
        cross_axis_offset: 0,
        viewport_padding: 1,
        arrow_size: 12,
        arrow_padding: 7,
        preferred,
        enable_flip: true,
        enable_shift: true,
    });
    (!plan.hide.reference_hidden && !plan.hide.escaped).then_some(plan)
}
impl Sheet<'_> {
    /// <summary>即使提示被翻轉或推離視窗邊界，箭頭仍朝向實際錨點。</summary>
    pub fn tooltip(&self, plan: FloatingPlan, label: &str) {
        if plan.hide.reference_hidden || plan.hide.escaped || label.trim().is_empty() {
            return;
        }
        self.tip_frame(plan);
        let Rect {
            x,
            y,
            width: w,
            height: h,
        } = plan.rect;
        self.fitted((x + 7, y, w - 14, h), label, 12., true, self.t.paper);
    }

    /// <summary>固定畫布和自動換行的說明文字沿用相同箭頭原點、朝向與底板。</summary>
    fn tip_frame(&self, plan: FloatingPlan) {
        let Rect {
            x,
            y,
            width: w,
            height: h,
        } = plan.rect;
        let ink = self.t.text;
        let [ox, oy] = plan.origin(12);
        let offset = match plan.arrow.attached_side {
            FloatingSide::Top | FloatingSide::Bottom => ox,
            FloatingSide::Left | FloatingSide::Right => oy,
        };
        let arrow = match plan.arrow.attached_side {
            FloatingSide::Top => [
                (x + offset - 6, y + 1),
                (x + offset + 6, y + 1),
                (x + offset, y - 6),
            ],
            FloatingSide::Bottom => [
                (x + offset - 6, y + h - 1),
                (x + offset + 6, y + h - 1),
                (x + offset, y + h + 6),
            ],
            FloatingSide::Left => [
                (x + 1, y + offset - 6),
                (x + 1, y + offset + 6),
                (x - 6, y + offset),
            ],
            FloatingSide::Right => [
                (x + w - 1, y + offset - 6),
                (x + w - 1, y + offset + 6),
                (x + w + 6, y + offset),
            ],
        };
        self.fill(&arrow, ink);
        self.tile((x, y, w, h), 10, ink, CLEAR);
    }
}
impl View<'_> {
    /// <summary>懸停、點擊或鍵盤聚焦時顯示短說明。退出鍵可收起，離開後重設。</summary>
    pub fn help(&mut self, label: &str, tip: &str, preferred: Placement) -> Option<FloatingPlan> {
        self.floating_arrow(label, tip, preferred)
    }
    /// <summary>繪製可翻轉、位移的箭頭氣泡，並回傳最終方位、偏移與可見範圍。</summary>
    pub fn floating_arrow(
        &mut self,
        label: &str,
        tip: &str,
        preferred: Placement,
    ) -> Option<FloatingPlan> {
        self.help_in(label, tip, preferred, self.ui.ctx().content_rect())
    }
    /// <summary>宿主傳入已扣除軟鍵盤與安全邊距的可見範圍。提示不接收指標，完整說明始終留在觸發節點。</summary>
    pub fn help_in(
        &mut self,
        label: &str,
        tip: &str,
        preferred: Placement,
        visible: egui::Rect,
    ) -> Option<FloatingPlan> {
        let env = self.control_appearance();
        let r = self.block("help", 0., 32., |s, w| {
            let b = (0, 0, w.min(168), 32);
            let r = s.hit(b, label, egui::Sense::click());
            s.tile(b, 16, s.t.chosen, CLEAR);
            s.fitted((8, 0, b.2 - 16, 32), label, 12.7, true, s.t.marked);
            r
        });
        let t = self.palette();
        let ui = self.native();
        let hidden = r.id.with("dismissed");
        if tip.trim().is_empty() {
            ui.data_mut(|m| m.remove::<bool>(hidden));
            return None;
        }
        // 即使視口無法容納提示，讀屏仍可從原觸發節點取得等效說明。
        ui.ctx()
            .accesskit_node_builder(r.id, |node| node.set_description(tip));
        if r.clicked() {
            r.request_focus();
            ui.data_mut(|m| m.remove::<bool>(hidden));
        }
        if (!r.hovered() && !r.has_focus())
            || !ui.is_enabled()
            || !ui.memory(|m| m.allows_interaction(ui.layer_id()))
            || !ui.is_rect_visible(r.rect)
        {
            ui.data_mut(|m| m.remove::<bool>(hidden));
            return None;
        }
        if !crate::panels::guard_ime(ui.ctx())
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            ui.data_mut(|m| m.insert_temp(hidden, true));
        }
        if ui.data(|m| m.get_temp::<bool>(hidden).unwrap_or(false)) {
            return None;
        }
        if !visible.is_finite() || !visible.is_positive() {
            return None;
        }
        let area = ui.ctx().content_rect().intersect(visible);
        if area.width() < 46. || area.height() < 46. || !area.intersects(r.rect) {
            return None;
        }
        // 先以安全寬度排版，再用同一份字形結果繪製。外緣留給箭頭與圓角。
        let max_width = (area.width().floor() - 38.).min(360. * env.scale);
        let text = ui.painter().layout(
            tip.to_owned(),
            sized(ui, 12. * env.scale, true),
            t.paper,
            max_width,
        );
        if text.size().x > max_width + 0.5 || text.size().y > area.height() - 26. {
            return None;
        }
        let width = (text.size().x.ceil() as i32 + 24).max(32);
        let height = (text.size().y.ceil() as i32 + 12).max(32);
        let bounds = |b: egui::Rect| {
            (
                b.left().round() as i32,
                b.top().round() as i32,
                b.width() as i32,
                b.height() as i32,
            )
        };
        let plan = tooltip_plan(
            bounds(r.rect),
            bounds(area.shrink(6.)),
            (width, height),
            preferred,
        )?;
        let panel = egui::Rect::from_min_size(
            egui::pos2(plan.rect.x as f32, plan.rect.y as f32),
            egui::vec2(plan.rect.width as f32, plan.rect.height as f32),
        );
        if !area.contains_rect(panel) || panel.intersects(r.rect) {
            return None;
        }
        let mut layer = ui.new_child(
            egui::UiBuilder::new()
                .layer_id(egui::LayerId::new(egui::Order::Tooltip, r.id))
                .max_rect(area),
        );
        layer.set_clip_rect(area);
        let sheet = Sheet {
            ui: &mut layer,
            origin: egui::Pos2::ZERO,
            zoom: 1.,
            t,
            key: "tooltip",
        };
        sheet.tip_frame(plan);
        let origin = panel.center() - text.size() * 0.5;
        sheet
            .ui
            .painter()
            .with_clip_rect(panel)
            .galley(origin, text, t.paper);
        Some(plan)
    }
}
