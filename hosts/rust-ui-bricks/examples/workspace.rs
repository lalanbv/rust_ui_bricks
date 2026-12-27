//! 複製到應用的 src/main.rs 即可使用內建設定頁與持久化外觀。
use rust_ui_bricks::prelude::*;

/// <summary>表單狀態在切頁時保留，重開程式會恢復已儲存的工作區外觀。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let center = SettingsCenter::open()?;
    let mut guests = 3;
    let mut reminder = true;
    Workspace::new(center)
        .with_records()?
        .run("鏽磚", move |page| {
            page.heading("空間預約");
            page.grid(2, 260., |index, column| {
                column.card(index, |ui| {
                    if index == 0 {
                        ui.section(Icon::Office, "雪山廳");
                        ui.stepper("出席人數", &mut guests, 1..=12);
                        ui.switch("會前提醒", &mut reminder);
                    } else {
                        ui.section(Icon::Calendar, "預約摘要");
                        ui.metric(&format!("{guests} 位"));
                        ui.note(if reminder {
                            "已開啟會前提醒"
                        } else {
                            "未開啟會前提醒"
                        });
                    }
                });
            });
        })?;
    Ok(())
}
