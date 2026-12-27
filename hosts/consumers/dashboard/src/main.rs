//! 只需一個直接相依。應用決定資料與行為，元件庫負責字型、鍵盤、色盤、佈局和繪製。
#![forbid(unsafe_code)]
use rust_ui_bricks::prelude::*;

use rust_ui_bricks::catalog::booking;
/// <summary>獨立消費端啟用自己的導覽，鏽磚內嵌頁則使用工作區導覽。</summary>
fn workspace() -> impl FnMut(&mut View<'_>) {
    booking::workspace(false)
}
/// <summary>無參數時開啟原生應用。預覽參數由交付驗證使用。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_deref().and_then(|v| v.to_str()) {
        Some("--capture") => {
            rust_ui_bricks::snapshot(args.next().ok_or("缺少圖檔路徑")?, [1120, 760], workspace())?
        }
        Some("--check") => check::verify()?,
        None => run("鏽磚 · 空間預約", workspace())?,
        _ => return Err("無法識別的參數".into()),
    }
    Ok(())
}
mod check;
