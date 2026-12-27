use crate::egui::{self, Event, Pos2, vec2};
/// <summary>離散事件保留座標與文字，用來經過不同宿主的輸入介面後再送給元件。</summary>
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Move(Pos2),
    Button(Pos2, bool),
    Text(String),
    Wheel(f32),
}
impl Input {
    /// <summary>把宿主邏輯座標轉回元件畫布的指標、鍵入及滾輪事件。</summary>
    pub fn event(self) -> Event {
        match self {
            Self::Move(p) => Event::PointerMoved(p),
            Self::Button(pos, pressed) => Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            },
            Self::Text(t) => Event::Text(t),
            Self::Wheel(y) => Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., y),
                modifiers: egui::Modifiers::NONE,
            },
        }
    }
}
