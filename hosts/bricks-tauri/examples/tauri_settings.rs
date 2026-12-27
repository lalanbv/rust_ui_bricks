/// <summary>開啟本機封裝的參考應用。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    bricks_tauri::run(bricks_workbench::Screen::Settings)
}
