//! 複製到應用的 src/main.rs 即可使用內建設定頁與持久化外觀。
use rust_ui_bricks::prelude::*;

/// <summary>表單狀態在切頁時保留，重開程式會恢復已儲存的工作區外觀。</summary>
pub(crate) fn content() -> impl FnMut(&mut View<'_>) + 'static {
    let mut guests = 3;
    let mut reminder = true;
    move |page: &mut View<'_>| {
        page.centered_column(820., |page| {
            page.intro("會議室", "空間預約", "調整會議選項後，預約摘要會同步更新。");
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
        });
    }
}

/// <summary>視窗和外觀比對共用同一份頁面，範本可單獨執行。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let center = SettingsCenter::open()?;
    let draw = content();
    Workspace::new(center).run("鏽磚", draw)?;
    Ok(())
}
