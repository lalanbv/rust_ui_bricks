//! 只需鏽磚一個相依。將取件日期及往返區間分開掛載，兩者跟隨整頁配色。
use rust_ui_bricks::{prelude::*, tokens::IdAllocator};

/// <summary>範例只在初次建立時設定日期。後續換色、寬度改變及重繪不會清掉草稿。</summary>
pub(crate) fn dates() -> Result<impl FnMut(&mut View<'_>), rust_ui_bricks::tokens::BricksError> {
    let mut ids = IdAllocator::new();
    let pickup = CivilDate::new(2026, 12, 22)?;
    let mut day = CalendarEngine::new(CalendarMode::Single, pickup);
    day.disabled_weekday_mask = 1;
    day.select(pickup)?;
    let mut day = DateState::new(ids.next_id()?, day)?;
    let depart = pickup.add_days(2);
    let mut trip = CalendarEngine::new(CalendarMode::Range, depart);
    trip.min_range_days = Some(1);
    trip.max_range_days = Some(14);
    trip.select(depart)?;
    trip.select(depart.add_days(4))?;
    let mut trip = DateRangeState::new(ids.next_id()?, trip)?;
    Ok(move |page: &mut View<'_>| {
        page.intro(
            "鏽磚  /  旅程安排",
            "選擇日期",
            "用方向鍵移動，按確認鍵選取。換頁鍵切月，按住上檔鍵換年。",
        );
        page.weighted_grid("dates", &[1, 1], 246, |index, col| {
            if index == 0 {
                col.section(Icon::Calendar, "取件日期");
                if col.date_picker("取件日期", &mut day).is_err() {
                    col.note("請重新選擇取件日期");
                }
                if let Some((date, _)) = day.confirmed() {
                    col.label(&format!("{} 月 {} 日取件", date.month, date.day));
                }
                col.note("取件站每週日休息");
            } else {
                col.section(Icon::Ticket, "往返日期");
                if col.date_range_picker("往返日期", &mut trip).is_err() {
                    col.note("請重新選擇往返日期");
                }
                if let Some((a, b)) = trip.confirmed() {
                    col.label(&format!(
                        "{}/{}  –  {}/{}　共 {} 晚",
                        a.month,
                        a.day,
                        b.month,
                        b.day,
                        b.to_epoch_days() - a.to_epoch_days()
                    ));
                }
                col.note(if trip.pending().is_some() {
                    "請選回程日，按退出鍵取消暫選"
                } else {
                    "可選 1 至 14 晚，支援跨月"
                });
            }
        });
    })
}

/// <summary>獨立視窗和可重播的擷取使用同一份介面。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    if let Some(flag) = args.next() {
        if flag != "--capture" || args.len() != 1 {
            return Err("請使用 --capture 和未使用的 PNG 路徑".into());
        }
        return rust_ui_bricks::snapshot(args.next().ok_or("缺少路徑")?, [696, 568], dates()?);
    }
    run("鏽磚 · 選擇日期", dates()?)?;
    Ok(())
}
