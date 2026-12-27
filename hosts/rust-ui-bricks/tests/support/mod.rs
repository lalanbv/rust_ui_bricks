//! 用實際應用入口與可及性節點重播獨立元件操作。
use rust_ui_bricks::{
    egui::{self, Event, Key, Modifiers, Pos2, Rect, pos2, vec2},
    prelude::*,
    skin,
};
use std::error::Error;
pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub struct Window<S> {
    pub ctx: egui::Context,
    pub state: S,
    pub width: f32,
    pub time: f64,
    draw: fn(&mut S, &mut View<'_>),
}
impl<S> Window<S> {
    /// <summary>安裝實際字型、輔助介面並先完成量測。</summary>
    pub fn new(state: S, draw: fn(&mut S, &mut View<'_>)) -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        skin::fonts(&ctx);
        let mut window = Self {
            ctx,
            state,
            draw,
            width: 420.,
            time: 0.,
        };
        window.frame(vec![]);
        window.frame(vec![]);
        window
    }
    /// <summary>一次原生繪製回合。以可控時鐘重播鍵盤、滑鼠與延遲開關。</summary>
    pub fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        self.time += 0.016;
        self.ctx.run(
            egui::RawInput {
                time: Some(self.time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.width, 820.))),
                events,
                ..Default::default()
            },
            |ctx| {
                show(ctx, &mut Theme::Frost, |ui| {
                    (self.draw)(&mut self.state, ui)
                });
            },
        )
    }
    /// <summary>每次操作前重新從輔助節點找出位置，避免動態換行使舊的座標失效。</summary>
    pub fn rect(&mut self, name: &str) -> Result<Rect> {
        self.frame(vec![]);
        let f = self.frame(vec![]);
        let tree = f.platform_output.accesskit_update.ok_or("缺少節點")?;
        let b = tree
            .nodes
            .iter()
            .find_map(|(_, n)| {
                if n.label() == Some(name) {
                    n.bounds()
                } else {
                    None
                }
            })
            .ok_or_else(|| format!("找不到 {name}"))?;
        Ok(Rect::from_min_max(
            pos2(b.x0 as f32, b.y0 as f32),
            pos2(b.x1 as f32, b.y1 as f32),
        ))
    }
    /// <summary>完整按下、移動與放開。</summary>
    pub fn drag(&mut self, start: Pos2, end: Pos2) {
        self.interrupted_drag(start, end, egui::PointerButton::Primary, Vec::new());
    }
    /// <summary>從實際畫面坐標出發，可在放開當幀插入焦點或裝置事件。</summary>
    pub fn interrupted_drag(
        &mut self,
        start: Pos2,
        end: Pos2,
        button: egui::PointerButton,
        mut before_up: Vec<Event>,
    ) {
        let event = |pos, pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(start)]);
        self.frame(vec![event(start, true)]);
        self.frame(vec![Event::PointerMoved(end)]);
        before_up.push(event(end, false));
        self.frame(before_up);
        self.frame(vec![]);
    }
    /// <summary>點選已排版的控制項中央。</summary>
    pub fn click(&mut self, label: &str) -> Result<()> {
        let pos = self.rect(label)?.center();
        self.drag(pos, pos);
        Ok(())
    }
    /// <summary>產生單次鍵盤事件以支援與組字合併重播。</summary>
    pub fn key(key: Key, pressed: bool) -> Event {
        Event::Key {
            key,
            pressed,
            physical_key: None,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }
    /// <summary>按下放開分成不同繪製回合。</summary>
    pub fn press(&mut self, key: Key) {
        self.frame(vec![Self::key(key, true)]);
        self.frame(vec![Self::key(key, false)]);
    }
}
