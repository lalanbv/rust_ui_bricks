//! 可儲存的雙欄工作台。外觀和版面共用設定目錄，各自獨立確認寫入。
use rust_ui_bricks::prelude::*;

/// <summary>卡片模型、版面與儲存物件各建立一次，關閉視窗後只還原曾明確保存的內容。</summary>
pub(crate) fn content(
    center: &SettingsCenter,
) -> Result<impl FnMut(&mut View<'_>) + 'static, Box<dyn std::error::Error>> {
    let mut board = Board::new(
        ["行前準備", "旅程摘要"],
        [
            ("passengers", "同行旅客", 0),
            ("reminder", "出發提醒", 0),
            ("place", "目的地", 1),
            ("budget", "車票小計", 1),
        ],
    )?;
    let mut store = center.board_store("tickets", &mut board)?;
    let mut people = 2;
    let mut reminder = true;
    let mut notices = Notices::default();
    Ok(move |page: &mut View<'_>| {
        page.heading("雪山之旅");
        page.note(if store.changed(&board) {
            "版面尚未儲存。讀回後可按復原找回本次排列。"
        } else {
            "拖動標題調整卡片，儲存後下次開啟會沿用排列。"
        });
        page.board("tickets", &mut board, |key, card| match key {
            "passengers" => {
                card.stepper("人數", &mut people, 1..=9);
            }
            "reminder" => {
                card.switch("出發前一天提醒", &mut reminder);
            }
            "place" => {
                card.cover_card(&Slide::new(Cover::Snow, "雪山", "6 天 5 晚"));
            }
            _ => {
                card.metric(&format!("¥{}", 560 * people));
            }
        });
        page.grid(3, 126., |i, ui| {
            let result = match i {
                0 if ui.button("儲存版面") => store.save(&board).map(|_| "版面已儲存"),
                1 if ui.button("讀回版面") => store.reload(&mut board).map(|_| "已讀回版面"),
                2 if ui.button("復原") => Ok(if board.undo() {
                    "已復原"
                } else {
                    "沒有可復原的操作"
                }),
                _ => return,
            };
            match result {
                Ok(message) => {
                    notices.push(message);
                }
                Err(error) if error.code == "storage.conflict" => {
                    notices.push("其他視窗已更新版面，請先讀回");
                }
                Err(error) => {
                    notices.push(format!("版面未變更 · {}", error.code));
                }
            }
        });
        page.notices(&mut notices);
    })
}

/// <summary>視窗和外觀比對共用同一份頁面，範本可單獨執行。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let center = SettingsCenter::open()?;
    let draw = content(&center)?;
    Workspace::new(center).run("鏽磚", draw)?;
    Ok(())
}
