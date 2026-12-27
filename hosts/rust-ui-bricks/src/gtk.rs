//! GTK4 的圖像和輸入橋接。控制器掛在呼叫端提供的元件上。
use crate::{Input, egui::pos2};
use gtk4::{gdk, glib, prelude::*};
use std::rc::Rc;

/// <summary>原生輸入控制器由視窗與應用共同持有。文字經輸入法確認後才送出。</summary>
pub struct Controllers {
    pub motion: gtk4::EventControllerMotion,
    pub click: gtk4::GestureClick,
    pub scroll: gtk4::EventControllerScroll,
    pub ime: gtk4::IMMulticontext,
}
impl Controllers {
    /// <summary>所有指標位置都相對於畫布，傳入一對一顯示的圖像元件。</summary>
    pub fn attach(widget: &impl IsA<gtk4::Widget>, receive: impl Fn(Input) + 'static) -> Self {
        let sink = Rc::new(receive);
        let motion = gtk4::EventControllerMotion::new();
        let click = gtk4::GestureClick::new();
        click.set_button(1);
        let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
        let ime = gtk4::IMMulticontext::new();
        let key = gtk4::EventControllerKey::new();
        key.set_im_context(Some(&ime));
        widget.set_focusable(true);
        let f = sink.clone();
        motion.connect_motion(move |_, x, y| f(Input::Move(pos2(x as f32, y as f32))));
        let f = sink.clone();
        click.connect_pressed(move |g, _, x, y| {
            if let Some(w) = g.widget() {
                w.grab_focus();
            }
            f(Input::Button(pos2(x as f32, y as f32), true));
        });
        let f = sink.clone();
        click.connect_released(move |_, _, x, y| f(Input::Button(pos2(x as f32, y as f32), false)));
        let f = sink.clone();
        scroll.connect_scroll(move |_, _, y| {
            f(Input::Wheel(-y as f32 * 32.));
            glib::Propagation::Stop
        });
        ime.connect_commit(move |_, t| sink(Input::Text(t.to_string())));
        widget.add_controller(motion.clone());
        widget.add_controller(click.clone());
        widget.add_controller(scroll.clone());
        widget.add_controller(key);
        Self {
            motion,
            click,
            scroll,
            ime,
        }
    }
}
/// <summary>以託管記憶體建立紋理，原生回呼結束後位元組仍然有效。</summary>
pub fn texture(width: i32, height: i32, rgba: Vec<u8>) -> gdk::MemoryTexture {
    gdk::MemoryTexture::new(
        width,
        height,
        gdk::MemoryFormat::R8g8b8a8,
        &glib::Bytes::from_owned(rgba),
        width as usize * 4,
    )
}
