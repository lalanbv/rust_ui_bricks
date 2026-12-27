//! 使用單一相依開啟與展廳相同的原生紀錄頁。
use rust_ui_bricks::prelude::*;

/// <summary>只在確認後將選取的示範印件匯出到本機工作區。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_records()
}
