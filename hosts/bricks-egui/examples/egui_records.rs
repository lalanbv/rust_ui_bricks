use rust_ui_bricks::desktop as common;

/// <summary>以獨立宿主程序開啟參考應用。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    common::run(bricks_workbench::Screen::Records)
}
