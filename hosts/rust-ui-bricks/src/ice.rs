//! iced 以邏輯像素定位，由上層傳入當下游標位置。
use crate::{Input, egui::pos2};
use iced::{
    Event, Point,
    advanced::input_method,
    mouse::{Button, Event as Mouse, ScrollDelta},
};
/// <summary>只讀取主鍵、指標、垂直捲動與已確認的文字。未提交的輸入由宿主管理。</summary>
pub fn input(event: Event, cursor: Point) -> Option<Input> {
    match event {
        Event::Mouse(Mouse::CursorMoved { position: p }) => Some(Input::Move(pos2(p.x, p.y))),
        Event::Mouse(
            e @ (Mouse::ButtonPressed(Button::Left) | Mouse::ButtonReleased(Button::Left)),
        ) => Some(Input::Button(
            pos2(cursor.x, cursor.y),
            matches!(e, Mouse::ButtonPressed(_)),
        )),
        Event::Mouse(Mouse::WheelScrolled { delta }) => Some(Input::Wheel(match delta {
            ScrollDelta::Pixels { y, .. } => y,
            ScrollDelta::Lines { y, .. } => y * 32.,
        })),
        Event::InputMethod(input_method::Event::Commit(text)) => Some(Input::Text(text)),
        _ => None,
    }
}
