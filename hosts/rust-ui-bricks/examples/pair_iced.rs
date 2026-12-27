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
    Frame,
    Deliver(Event),
}
struct Desk {
    suite: Suite,
    picture: Handle,
    cursor: Point,
    waiting: bool,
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
    }
}
/// <summary>訊息送達前拒絕重複的繪圖通知，避免提前確認尚未處理的事件。</summary>
fn update(app: &mut Desk, msg: Msg) -> Task<Msg> {
    let reply = match msg {
        Msg::Frame if app.waiting => return Task::none(),
        Msg::Frame => None,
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
        .subscription(|_| iced::window::frames().map(|_| Msg::Frame))
        .run()
}
