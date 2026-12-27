//! 本機視窗交換離散事件及 RGBA 畫面，元件狀態與所有繪製都在 Rust。
use rust_ui_bricks::{
    acceptance::{HEIGHT, Input, Step, Suite, WIDTH},
    egui::pos2,
};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder, ipc::Response};

thread_local! {
    static SESSION:RefCell<Option<Suite>>=const{RefCell::new(None)};
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind")]
enum Message {
    Move { x: f32, y: f32 },
    Button { x: f32, y: f32, down: bool },
    Wheel { delta: f32 },
    Text { value: String },
}
impl From<Message> for Input {
    /// <summary>收到網頁本機畫布的事件後才向元件提交操作。</summary>
    fn from(msg: Message) -> Self {
        match msg {
            Message::Move { x, y } => Self::Move(pos2(x, y)),
            Message::Button { x, y, down } => Self::Button(pos2(x, y), down),
            Message::Wheel { delta } => Self::Wheel(delta),
            Message::Text { value } => Self::Text(value),
        }
    }
}
impl From<Input> for Message {
    /// <summary>輸出劇本時保留小數座標，避免系統顯示倍率造成誤差。</summary>
    fn from(input: Input) -> Self {
        match input {
            Input::Move(p) => Self::Move { x: p.x, y: p.y },
            Input::Button(p, down) => Self::Button {
                x: p.x,
                y: p.y,
                down,
            },
            Input::Wheel(delta) => Self::Wheel { delta },
            Input::Text(value) => Self::Text { value },
        }
    }
}
/// <summary>本機頁面載入後，每次開啟一個全新的驗收回合。</summary>
#[tauri::command]
fn begin() -> Result<(), String> {
    SESSION.with(|s| {
        s.replace(Some(Suite::new("Tauri")?));
        Ok(())
    })
}
/// <summary>同一條主執行緒持有元件狀態。影像依長度辨認，短訊息是下一個語意事件。</summary>
#[tauri::command]
fn send(
    app: AppHandle,
    event: Option<Message>,
    failure: Option<String>,
) -> Result<Response, String> {
    if let Some(message) = failure {
        eprintln!("{message}");
        app.exit(1);
        return Ok(Response::new(Vec::new()));
    }
    SESSION.with(|s| {
        let mut state = s.borrow_mut();
        let suite = state.as_mut().ok_or("尚未開始驗收")?;
        let bytes = match suite.advance(event.map(Into::into))? {
            Step::Send(input) => {
                serde_json::to_vec(&Message::from(input)).map_err(|e| e.to_string())?
            }
            Step::Draw(rgba) => rgba,
            Step::Done => {
                app.exit(0);
                Vec::new()
            }
        };
        Ok(Response::new(bytes))
    })
}
/// <summary>沿用既有主視窗的本機內容和命令權限。</summary>
fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![begin, send])
        .setup(|app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("pairs.html".into()))
                .title("鏽磚 · Tauri")
                .inner_size(WIDTH as f64, HEIGHT as f64)
                .resizable(false)
                // 僅驗收視窗需要在受遮擋時繼續處理有限次的畫布讀回。一般工作台維持系統節流。
                .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
}
