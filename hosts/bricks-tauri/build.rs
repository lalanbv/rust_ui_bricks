/// <summary>只授權本機工作台所需的兩個應用命令。</summary>
fn main() {
    let commands = tauri_build::AppManifest::new().commands(&["begin", "send"]);
    let attributes = tauri_build::Attributes::new().app_manifest(commands);
    if let Err(e) = tauri_build::try_build(attributes) {
        eprintln!("無法建置本機命令權限 {e}");
        std::process::exit(1);
    }
}
