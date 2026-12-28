//! 透過 iced 訊息佇列逐次取得輸入，下一幀才確認上一幀的影像。
use iced::{
    Element, Event, Point, Task,
    advanced::input_method,
    mouse::{Button, Event as Mouse, ScrollDelta},
    widget::{image, image::Handle},
};
use rust_ui_bricks::{
    acceptance::{HEIGHT, Input, Step, Suite, WIDTH},
    ice,
};

#[derive(Debug, Clone)]
enum Msg {
    Frame(iced::time::Instant),
    Deliver(Event),
    Captured((&'static str, &'static str, u64), iced::window::Screenshot),
}
struct Desk {
    suite: Suite,
    picture: Handle,
    cursor: Point,
    waiting: bool,
    posted: Option<iced::time::Instant>,
}
/// <summary>轉成宿主訊息後，按鈕必須配合前一次游標事件才能定位。</summary>
fn event(input: Input) -> Event {
    match input {
        Input::Move(p) => Event::Mouse(Mouse::CursorMoved {
            position: Point::new(p.x, p.y),
        }),
        Input::Button(_, true) => Event::Mouse(Mouse::ButtonPressed(Button::Left)),
        Input::Button(_, false) => Event::Mouse(Mouse::ButtonReleased(Button::Left)),
        Input::Text(t) => Event::InputMethod(input_method::Event::Commit(t)),
        Input::Wheel(y) => Event::Mouse(Mouse::WheelScrolled {
            delta: ScrollDelta::Pixels { x: 0., y },
        }),
    }
}
/// <summary>錯誤退出讓外層能區分視窗中斷和全部完成。</summary>
fn fail(err: String) -> ! {
    eprintln!("{err}");
    std::process::exit(1)
}
/// <summary>初始化後由第一個繪製回合啟動。</summary>
fn boot() -> Desk {
    Desk {
        suite: Suite::new("Iced").unwrap_or_else(|e| fail(e)),
        picture: Handle::from_rgba(1, 1, vec![255; 4]),
        cursor: Point::ORIGIN,
        waiting: false,
        posted: None,
    }
}
/// <summary>訊息送達前拒絕重複的繪圖通知，避免提前確認尚未處理的事件。</summary>
fn update(app: &mut Desk, msg: Msg) -> Task<Msg> {
    let reply = match msg {
        // 佇列可能還有換圖前的重繪通知，以實際開始重繪的時間隔離前一幀。
        Msg::Frame(at) if app.waiting || app.posted.is_some_and(|posted| at <= posted) => {
            return Task::none();
        }
        Msg::Frame(_) if app.suite.capturing() && app.suite.pending_frame().is_some() => {
            // 先讓新的影像參與一次繪製，再透過同一個視窗的軟體繪製器取回實體像素。
            let Some(ticket) = app.suite.pending_frame() else {
                fail("截圖缺少畫布".into());
            };
            app.waiting = true;
            return iced::window::oldest().then(move |id| {
                let Some(id) = id else {
                    fail("視窗已關閉".into())
                };
                iced::window::screenshot(id).map(move |shot| Msg::Captured(ticket, shot))
            });
        }
        Msg::Captured(ticket, image) => {
            if !app.waiting || app.suite.pending_frame() != Some(ticket) {
                fail("截圖與待驗畫布不符".into());
            }
            let size = [image.size.width as usize, image.size.height as usize];
            if let Err(e) = app
                .suite
                .confirm_frame(size, image.scale_factor, &image.rgba)
            {
                fail(e);
            }
            app.waiting = false;
            None
        }
        Msg::Frame(_) => None,
        Msg::Deliver(event) => {
            if let Event::Mouse(Mouse::CursorMoved { position }) = &event {
                app.cursor = *position;
            }
            ice::input(event, app.cursor)
        }
    };
    match app.suite.advance(reply) {
        Ok(Step::Send(input)) => {
            app.waiting = true;
            Task::done(Msg::Deliver(event(input)))
        }
        Ok(Step::Draw(pixels)) => {
            app.waiting = false;
            app.picture = Handle::from_rgba(WIDTH as u32, HEIGHT as u32, pixels);
            app.posted = Some(iced::time::Instant::now());
            Task::none()
        }
        Ok(Step::Done) => iced::exit(),
        Err(err) => fail(err),
    }
}
/// <summary>以一對一的邏輯尺寸呈現元件。</summary>
fn view(app: &Desk) -> Element<'_, Msg> {
    image(app.picture.clone()).into()
}
/// <summary>啟動軟體繪製後端，和一般 iced 視窗共用更新週期。</summary>
fn main() -> iced::Result {
    iced::application(boot, update, view)
        .title("鏽磚 · iced")
        .window_size([WIDTH as f32, HEIGHT as f32])
        .subscription(|_| iced::window::frames().map(Msg::Frame))
        .run()
}

/// <summary>在第一次交圖後刻意插入早到和同時刻的重繪訊息，只有較新的重繪能交付下一次操作。</summary>
#[test]
fn queued_frame_cannot_acknowledge_new_pixels() -> Result<(), String> {
    let mut desk = boot();
    desk.suite = Suite::new("驗收")?;
    let first = iced::time::Instant::now();
    let _ = update(&mut desk, Msg::Frame(first));
    let posted = desk.posted.ok_or("未交圖")?;
    for instant in [first, posted] {
        let _ = update(&mut desk, Msg::Frame(instant));
        assert!(desk.suite.pending_frame().is_some());
        assert!(!desk.waiting);
    }
    let _ = update(
        &mut desk,
        Msg::Frame(posted + std::time::Duration::from_millis(1)),
    );
    assert!(desk.waiting);
    assert!(desk.suite.pending_frame().is_none());
    Ok(())
}
