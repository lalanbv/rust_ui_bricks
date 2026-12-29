//! 一個套件就能建立可操作的原生表單。
use rust_ui_bricks::prelude::*;

/// <summary>讓應用保留表單狀態，按鈕和通知與展廳共用同一份實作。</summary>
pub(crate) fn content() -> impl FnMut(&mut View<'_>) + 'static {
    let mut reminder = true;
    let mut guests = 3;
    let mut notices = Notices::default();
    move |page: &mut View<'_>| {
        page.centered_column(516., |page| {
            page.intro(
                "會議室",
                "空間預約",
                "設定出席人數與提醒，確認後會顯示本次選擇。",
            );
            page.card("booking", |ui| {
                ui.section(Icon::Office, "雪山廳");
                ui.stepper("出席人數", &mut guests, 1..=12);
                ui.switch("會前提醒", &mut reminder);
                if ui.button("確認人數") {
                    let state = if reminder {
                        "已開啟提醒"
                    } else {
                        "未開啟提醒"
                    };
                    notices.push(format!("已選 {guests} 人 · {state}"));
                }
            });
            page.note("切換頁面配色");
            page.themes();
        });
        page.notices(&mut notices);
    }
}

/// <summary>視窗和外觀比對共用同一份頁面，範本可單獨執行。</summary>
fn main() -> AppResult {
    run("空間預約", content())
}
