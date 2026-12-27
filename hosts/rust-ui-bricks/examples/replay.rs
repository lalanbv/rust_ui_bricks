//! 離屏重播供開發定位，完整配對證據只接收五個實際框架。
use rust_ui_bricks::acceptance::Suite;
/// <summary>共用離屏參考畫布，用於確認宿主輸出未改動原生繪製。</summary>
fn main() -> Result<(), String> {
    let mut app = Suite::new("Canvas")?;
    while app.paint_next(Ok)?.is_some() {}
    Ok(())
}
