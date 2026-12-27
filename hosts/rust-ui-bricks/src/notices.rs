//! 預設顯示三則通知，使用既有引擎管理識別、壽命、暫停和完成事件。
use crate::{
    behavior::{SonnerEngine, ToastLayoutSlot, ToastTone},
    skin::Palette,
    tokens::NotificationId,
};
use egui::{Context, Rect, vec2};
use std::time::Duration;
#[derive(Default)]
pub struct Notices {
    engine: SonnerEngine<3>,
    messages: Vec<(NotificationId, String)>,
    last_time: Option<f64>,
}
impl Notices {
    /// <summary>取得仍在顯示或等待結果的訊息數量。</summary>
    pub fn len(&self) -> usize {
        self.engine.active_count()
    }
    /// <summary>目前沒有通知時可省略所有繪製。</summary>
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// <summary>加入短訊息，空間不足時沿用核心的舊訊息替換規則。</summary>
    pub fn push(&mut self, text: impl Into<String>) -> Option<NotificationId> {
        let id = self.engine.push(0, ToastTone::Info, 3200, true).ok()?;
        self.record(id, text.into());
        Some(id)
    }
    /// <summary>建立不會自行消失的等待通知。使用傳回識別更新同一筆通知。</summary>
    pub fn pending(&mut self, text: impl Into<String>) -> Option<NotificationId> {
        let id = self.engine.start_promise(0).ok()?;
        self.record(id, text.into());
        Some(id)
    }
    /// <summary>成功或失敗只允許完成一次，逾期訊息不影響其他卡片。</summary>
    pub fn finish(&mut self, id: NotificationId, success: bool, text: impl Into<String>) -> bool {
        if !self.engine.resolve_promise(id, success, 3200) {
            return false;
        }
        self.record(id, text.into());
        true
    }
    /// <summary>只保留目前仍存活且不重複的識別，避免無限累積通知內容。</summary>
    fn record(&mut self, id: NotificationId, text: String) {
        self.messages
            .retain(|(old, _)| *old != id && self.engine.get(*old).is_some());
        self.messages.push((id, text));
        // 等待結果時可能沒有任何重繪。若目前只有這一則，從下一次顯示才開始倒數。
        if self.messages.len() == 1 {
            self.last_time = None;
        }
    }
    /// <summary>在整個畫面內容之後繪製。滑鼠懸停時展開，離開後繼續倒數。</summary>
    pub fn show(&mut self, ctx: &Context, t: Palette) {
        if self.is_empty() {
            self.last_time = None;
            return;
        }
        let (now, focus, mouse) = ctx.input(|i| (i.time, i.focused, i.pointer.hover_pos()));
        let size = ctx.content_rect();
        let edge = size.right_bottom() - vec2(16., 16.);
        let width = (size.width() - 32.).clamp(20., 336.);
        let height = if self.engine.is_expanded() { 58. } else { 14. };
        let bounds = Rect::from_min_max(
            edge - vec2(width, 48. + height * (self.len() - 1) as f32),
            edge,
        );
        let hover = mouse.is_some_and(|p| bounds.contains(p));
        self.engine.set_expanded(hover);
        self.engine.set_window_focused(focus);
        // 失焦或指向通知時不累加時間，離開後從當前幀重新計時。
        let dt = if focus && !hover {
            (now - self.last_time.replace(now).unwrap_or(now)).max(0.)
        } else {
            self.last_time = None;
            0.
        };
        self.engine.tick((dt * 1000.).round() as u32);
        self.messages
            .retain(|(id, _)| self.engine.get(*id).is_some());
        let mut stack = [ToastLayoutSlot::EMPTY; 3];
        let count = self.engine.compute_stack_layout(48, 10, &mut stack);
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("鏽磚通知"),
        ));
        for slot in stack[..count].iter().rev() {
            let Some((_, text)) = self.messages.iter().find(|(id, _)| *id == slot.id) else {
                continue;
            };
            let r = Rect::from_center_size(
                edge - vec2(width / 2., 24. - slot.offset_y_px as f32),
                vec2(width * slot.scale_permille as f32 / 1000., 48.),
            );
            painter.rect_filled(
                r,
                13,
                t.text.gamma_multiply(slot.opacity_permille as f32 / 1000.),
            );
            let mut job = egui::text::LayoutJob::simple_singleline(
                text.clone(),
                egui::FontId::proportional(14.),
                t.paper,
            );
            job.wrap.max_width = (r.width() - 20.).max(1.);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            let label = ctx.fonts_mut(|f| f.layout_job(job));
            painter.galley(r.center() - label.size() / 2., label, t.paper);
        }
        if self.is_empty() {
            self.last_time = None;
        } else if focus
            && !hover
            && self
                .messages
                .iter()
                .any(|(id, _)| self.engine.get(*id).is_some_and(|e| !e.promise_pending))
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}
