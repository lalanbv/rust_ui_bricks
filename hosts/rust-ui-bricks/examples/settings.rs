//! 原生設定中心。獨立應用和展廳由同一個套件提供畫面。
use rust_ui_bricks::prelude::*;

/// <summary>使用套件內建的設定檔、輸入與命令處理。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_settings()
}
