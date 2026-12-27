//! GPUI 接入共用的邏輯座標及畫布。
use crate::{
    Input,
    egui::{Pos2, pos2},
};
use gpui::{MouseButton, Pixels, PlatformInput, Point, RenderImage, ScrollDelta};
pub use gpui_platform::application;
use std::sync::Arc;
/// <summary>移除像素單位包裝，不受實體螢幕倍率影響。</summary>
fn position(p: Point<Pixels>) -> Pos2 {
    pos2(p.x.into(), p.y.into())
}
/// <summary>接收視窗事件。快捷鍵和預編輯留給原本的編輯器。</summary>
pub fn input(event: PlatformInput) -> Option<Input> {
    match event {
        PlatformInput::MouseMove(e) => Some(Input::Move(position(e.position))),
        PlatformInput::MouseDown(e) if e.button == MouseButton::Left => {
            Some(Input::Button(position(e.position), true))
        }
        PlatformInput::MouseUp(e) if e.button == MouseButton::Left => {
            Some(Input::Button(position(e.position), false))
        }
        PlatformInput::Scroll(e) => Some(Input::Wheel(match e.delta {
            ScrollDelta::Pixels(d) => d.y.into(),
            ScrollDelta::Lines(d) => d.y * 32.,
        })),
        PlatformInput::KeyDown(e)
            if !e.keystroke.modifiers.platform && !e.keystroke.modifiers.control =>
        {
            e.keystroke.key_char.map(Input::Text)
        }
        _ => None,
    }
}
/// <summary>GPUI 的原始紋理使用藍綠紅順序，轉換時保持透明度不變。</summary>
pub fn texture(width: u32, height: u32, mut pixels: Vec<u8>) -> Option<Arc<RenderImage>> {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let img = image::RgbaImage::from_raw(width, height, pixels)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(img)])))
}
