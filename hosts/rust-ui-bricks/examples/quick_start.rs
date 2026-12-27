//! 一個套件就能建立可操作的原生表單。
use rust_ui_bricks::prelude::*;

/// <summary>讓應用保留表單狀態，按鈕和通知與展廳共用同一份實作。</summary>
fn main() -> AppResult {
    let mut reminder = true;
    let mut guests = 3;
    let mut notices = Notices::default();
    run("空間預約", move |page| {
        page.heading("空間預約");
        page.themes();
        page.card("booking", |ui| {
            ui.title("雪山廳");
            ui.stepper("出席人數", &mut guests, 1..=12);
            ui.switch("會前提醒", &mut reminder);
            if ui.button("確認人數") {
                notices.push(format!("已選 {guests} 人"));
            }
        });
        page.notices(&mut notices);
    })
}
