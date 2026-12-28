//! 將測試指標送入 GTK4 真實控制器訊號，並在繪製回合驗證紋理接收。
use gtk4::{glib, prelude::*};
use rust_ui_bricks::{
    acceptance::{HEIGHT, Input, Suite, WIDTH},
    gtk::{Controllers, texture},
};
use std::{cell::RefCell, rc::Rc};
/// <summary>在下一次時鐘回呼讀取已佈局的圖片節點，交由這個視窗的 GSK 繪製器光柵化。</summary>
fn capture(
    view: &gtk4::Picture,
    widget: &gtk4::WidgetPaintable,
    suite: &mut Suite,
) -> Result<(), String> {
    let scale = view.scale_factor();
    if !view.is_mapped()
        || view.width() != WIDTH as i32
        || view.height() != HEIGHT as i32
        || !matches!(scale, 1 | 2)
    {
        return Err(format!(
            "圖片尚未顯示或尺寸不符 {}×{} @{scale}",
            view.width(),
            view.height()
        ));
    }
    let renderer = view
        .native()
        .and_then(|native| native.renderer())
        .ok_or("視窗繪製器不存在")?;
    let snapshot = gtk4::Snapshot::new();
    snapshot.scale(scale as f32, scale as f32);
    widget.snapshot(&snapshot, WIDTH as f64, HEIGHT as f64);
    let node = snapshot.to_node().ok_or("圖片未產生繪製節點")?;
    let w = view.width() * scale;
    let h = view.height() * scale;
    let bounds = gtk4::graphene::Rect::new(0., 0., w as f32, h as f32);
    let texture = renderer.render_texture(&node, Some(&bounds));
    if texture.width() != w || texture.height() != h {
        return Err("實際紋理尺寸異常".into());
    }
    let mut pixels = vec![0; (w * h * 4) as usize];
    texture.download(&mut pixels, w as usize * 4);
    // GDK 的預設下載格式是原生位元序的預乘 ARGB，透明缺口交給共用檢查拒收。
    for pixel in pixels.as_chunks_mut::<4>().0 {
        *pixel = u32::from_ne_bytes(*pixel).rotate_left(8).to_be_bytes();
    }
    suite.confirm_frame([w as usize, h as usize], scale as f32, &pixels)
}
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
    let widget = suite
        .borrow()
        .capturing()
        .then(|| gtk4::WidgetPaintable::new(Some(&picture)));
    picture.add_tick_callback(move |view, _| {
        let mut suite = suite.borrow_mut();
        if let Some(widget) = &widget
            && suite.pending_frame().is_some()
            && let Err(e) = capture(view, widget, &mut suite)
        {
            eprintln!("{e}");
            std::process::exit(1);
        }
        match suite.paint_next(|input| {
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
