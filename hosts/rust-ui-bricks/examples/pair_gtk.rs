//! 將測試指標送入 GTK4 真實控制器訊號，並在繪製回合驗證紋理接收。
use gtk4::{glib, prelude::*};
use rust_ui_bricks::{
    acceptance::{HEIGHT, Input, Suite, WIDTH},
    gtk::{Controllers, texture},
};
use std::{cell::RefCell, rc::Rc};
/// <summary>使用同一個控制器和資料回呼，不經測試專用的寫入器。</summary>
fn signal(c: &Controllers, input: Input) {
    match input {
        Input::Move(p) => c
            .motion
            .emit_by_name::<()>("motion", &[&f64::from(p.x), &f64::from(p.y)]),
        Input::Button(p, down) => c.click.emit_by_name::<()>(
            if down { "pressed" } else { "released" },
            &[&1i32, &f64::from(p.x), &f64::from(p.y)],
        ),
        Input::Text(t) => c.ime.emit_by_name::<()>("commit", &[&t]),
        Input::Wheel(delta) => {
            c.scroll
                .emit_by_name::<bool>("scroll", &[&0f64, &(-f64::from(delta) / 32.)]);
        }
    }
}
/// <summary>只有畫面真的掛入視窗後才開始驗收，關閉視窗即停止。</summary>
fn main() -> Result<(), String> {
    let suite = RefCell::new(Suite::new("Gtk4")?);
    gtk4::init().map_err(|e| e.to_string())?;
    let picture = gtk4::Picture::new();
    let window = gtk4::Window::builder()
        .title("鏽磚 · GTK4")
        .child(&picture)
        .default_width(WIDTH as i32)
        .default_height(HEIGHT as i32)
        .build();
    let inbox = Rc::new(RefCell::new(None));
    let slot = inbox.clone();
    let c = Controllers::attach(&picture, move |e| {
        slot.replace(Some(e));
    });
    let main_loop = glib::MainLoop::new(None, false);
    let handle = main_loop.clone();
    window.connect_close_request(move |_| {
        handle.quit();
        glib::Propagation::Proceed
    });
    let handle = main_loop.clone();
    picture.add_tick_callback(move |view, _| {
        match suite.borrow_mut().paint_next(|input| {
            signal(&c, input);
            inbox.take().ok_or_else(|| "控制器未收到輸入".to_string())
        }) {
            Ok(Some(pixels)) => {
                let tex = texture(WIDTH as i32, HEIGHT as i32, pixels);
                view.set_paintable(Some(&tex));
                if view.paintable().as_ref() != Some(tex.upcast_ref()) {
                    std::process::exit(1);
                }
                glib::ControlFlow::Continue
            }
            Ok(None) => {
                handle.quit();
                glib::ControlFlow::Break
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    });
    window.present();
    main_loop.run();
    Ok(())
}
