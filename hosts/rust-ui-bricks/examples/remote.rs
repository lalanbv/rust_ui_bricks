//! 只依賴鏽磚原生套件。示範服務首次套用條件才建立本機連線。
use rust_ui_bricks::{AppResult, remote::RemoteBooking, run};

/// <summary>一個視窗持有一份預約狀態。接入應用服務時改用 RemoteBooking::with_service。</summary>
fn main() -> AppResult {
    let mut booking = RemoteBooking::default();
    run("遠端預約", move |page| {
        booking.show(page);
    })
}
