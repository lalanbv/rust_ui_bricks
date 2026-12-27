//! 在 GPUI 逐幀收取平台事件，將同一份元件畫布交給原生影像元件。
use gpui::{prelude::*, *};
use rust_ui_bricks::{
    acceptance::{HEIGHT, Input, Suite, WIDTH},
    zed,
};
use std::{cell::RefCell, rc::Rc, sync::Arc};
type Slot = Rc<RefCell<Option<Input>>>;
struct Desk {
    suite: Suite,
    slot: Slot,
    focus: FocusHandle,
    picture: Option<Arc<RenderImage>>,
}
/// <summary>產生與一般 GPUI 回呼相同的鍵入及指標事件。</summary>
fn event(input: Input) -> PlatformInput {
    let at = |p: rust_ui_bricks::egui::Pos2| point(px(p.x), px(p.y));
    match input {
        Input::Move(p) => MouseMoveEvent {
            position: at(p),
            ..Default::default()
        }
        .to_platform_input(),
        Input::Button(p, true) => MouseDownEvent {
            position: at(p),
            click_count: 1,
            ..Default::default()
        }
        .to_platform_input(),
        Input::Button(p, false) => MouseUpEvent {
            position: at(p),
            click_count: 1,
            ..Default::default()
        }
        .to_platform_input(),
        Input::Wheel(y) => ScrollEvent {
            delta: ScrollDelta::Pixels(point(px(0.), px(y))),
            ..Default::default()
        }
        .to_platform_input(),
        Input::Text(t) => KeyDownEvent {
            keystroke: Keystroke {
                key_char: Some(t),
                ..Default::default()
            },
            is_held: false,
            prefer_character_input: true,
        }
        .to_platform_input(),
    }
}
impl Render for Desk {
    /// <summary>每次繪製都從事件轉換取得實際輸入，影像持有到下一次繪製。</summary>
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let slot = self.slot.clone();
        match self.suite.paint_next(|e| {
            slot.take();
            window.dispatch_event(event(e), cx);
            let value = slot.take();
            value.ok_or_else(|| "遺失 GPUI 事件".to_string())
        }) {
            Ok(Some(pixels)) => {
                self.picture = zed::texture(WIDTH as u32, HEIGHT as u32, pixels);
                if self.picture.is_none() {
                    std::process::exit(1);
                }
                // 配對核對的是宿主取得的畫布與事件。視窗被遮住時，平台可能停止動畫時鐘。
                // 讓本次繪製先退出，再執行下一次命中測試與繪製。逐輪歸還暫存區，避免遞迴。
                window.defer(cx, |window, cx| {
                    window.refresh();
                    window.draw(cx).clear(cx);
                });
            }
            Ok(None) => cx.quit(),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        // 指標和按鍵必須由實際命中的元件取回，禁止迴送原始劇本。
        let motion = self.slot.clone();
        let down = self.slot.clone();
        let up = self.slot.clone();
        let wheel = self.slot.clone();
        let key = self.slot.clone();
        div()
            .size_full()
            .track_focus(&self.focus)
            .on_mouse_move(move |e, _, _| {
                motion.replace(zed::input(e.clone().to_platform_input()));
            })
            .on_mouse_down(MouseButton::Left, move |e, _, _| {
                down.replace(zed::input(e.clone().to_platform_input()));
            })
            .on_mouse_up(MouseButton::Left, move |e, _, _| {
                up.replace(zed::input(e.clone().to_platform_input()));
            })
            .on_scroll(move |e, _, _| {
                wheel.replace(zed::input(e.clone().to_platform_input()));
            })
            .on_key_down(move |e, _, _| {
                key.replace(zed::input(e.clone().to_platform_input()));
            })
            .children(self.picture.clone().map(|p| img(p).size_full()))
    }
}
/// <summary>只啟動一個 GPUI 視窗，結束時和其他宿主一樣由結果列判定完整性。</summary>
fn main() -> Result<(), String> {
    let suite = Suite::new("Gpui")?;
    zed::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(WIDTH as f32), px(HEIGHT as f32)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    focus.focus(window, cx);
                    Desk {
                        suite,
                        picture: None,
                        focus,
                        slot: Default::default(),
                    }
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    Ok(())
}
