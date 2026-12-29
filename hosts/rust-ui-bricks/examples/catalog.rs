//! 原生元件圖鑑可單獨啟動，不需要設定工作台。
#[path = "review/geometry.rs"]
mod geometry;
// 命令列工具直接使用元件庫的圖鑑實作，關閉預設功能時也能建立完整專案。
#[path = "../src/catalog.rs"]
pub mod catalog_ui;
#[path = "catalog_ui/check.rs"]
mod check;
#[path = "catalog_ui/project.rs"]
mod project;
#[path = "catalog_ui/search_previews.rs"]
mod search_previews;
use catalog_ui::Catalog;
use rust_ui_bricks::prelude::*;

/// <summary>預覽、實機擷取和批次輸出使用同一份範例登記。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut catalog = Catalog::new(false);
    let mut capture = None;
    let mut args = std::env::args_os().skip(1);
    if let Some(flag) = args.next() {
        if flag == "--new" && args.len() == 2 {
            let id = args
                .next()
                .and_then(|id| id.into_string().ok())
                .ok_or("請指定元件鍵或範本")?;
            let dir = std::path::PathBuf::from(args.next().ok_or("請指定新目錄")?);
            project::create(&id, &dir)?;
            println!(
                "已建立 {}，進入目錄後執行 cargo run 即可開窗。",
                dir.display()
            );
            return Ok(());
        }
        if flag == "--check" && args.len() == 0 {
            return check::verify();
        }
        if flag == "--search-previews" && args.len() == 1 {
            let dir = std::path::PathBuf::from(args.next().ok_or("請指定新目錄")?);
            return search_previews::render(&dir);
        }
        let id = if flag == "--export" && args.len() == 1 {
            let path = std::path::PathBuf::from(args.next().ok_or("請指定新路徑")?);
            return Ok(catalog_ui::export(&path)?);
        } else if flag == "--capture" && (1..=2).contains(&args.len()) {
            capture = args.next().map(std::path::PathBuf::from);
            args.next()
        } else if flag == "--open" && args.len() == 1 {
            args.next()
        } else {
            return Err(
                "請使用 --new 範本 新目錄、--check、--export 目錄、--open 元件鍵、--search-previews 新目錄 或 --capture 圖片路徑 [元件鍵]"
                    .into(),
            );
        };
        if let Some(id) = id
            && !catalog.focus(id.to_str().ok_or("元件鍵格式錯誤")?)
        {
            return Err(format!("找不到元件 {}", id.to_string_lossy()).into());
        }
    }
    let draw = move |ui: &mut View<'_>| {
        let _ = catalog.draw(ui);
    };
    if let Some(path) = capture {
        return rust_ui_bricks::snapshot(path, [1120, 820], draw);
    }
    run("鏽磚 · 元件圖鑑", draw)?;
    Ok(())
}

/// <summary>重播全部登錄項的實際搜尋、剪貼簿命令和寬窄版面。</summary>
#[test]
fn all_entries() -> Result<(), Box<dyn std::error::Error>> {
    check::verify()
}

/// <summary>驗證主題切換、狀態隔離、收合與清除篩選。</summary>
#[test]
fn filters_and_reset() -> Result<(), Box<dyn std::error::Error>> {
    check::interactions()
}

/// <summary>新目錄才允許寫入。重複輸出不得覆蓋既有範例。</summary>
#[test]
fn export_is_exclusive() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let bins = dir.path().join("bin");
    catalog_ui::export(&bins)?;
    let slide = bins.join("slides.rs");
    assert!(std::fs::read_to_string(&slide)?.contains("run(\"鏽磚\", demo())"));
    std::fs::write(&slide, "已編輯")?;
    assert!(
        matches!(catalog_ui::export(&bins), Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists)
    );
    assert_eq!(std::fs::read_to_string(&slide)?, "已編輯");
    Ok(())
}

/// <summary>圖鑑、複製與新專案使用相同程式。無效鍵與拼錯的登錄名稱不可在磁碟留下目錄。</summary>
#[test]
fn project_is_standalone() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("我的 行程");
    assert!(project::create("not-a-component", &root).is_err());
    assert!(project::create("bricks.missing", &root).is_err());
    assert!(!root.exists());
    let bins = tmp.path().join("examples");
    catalog_ui::export(&bins)?;
    project::create("bricks.combobox", &root)?;
    let read = std::fs::read_to_string(root.join("Cargo.toml"))?;
    assert!(read.contains("default-features = false"));
    // 暫存目錄與套件可能只共用根目錄。核對路徑語義，避免將相對路徑的後綴誤認為完整路徑。
    let path = read
        .split_once("path = \"")
        .and_then(|(_, v)| v.split_once('"'))
        .map(|(v, _)| v)
        .ok_or("缺少相依路徑")?;
    let kit = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize()?;
    assert!(read.contains("rust-ui-bricks = { path = "));
    if root.canonicalize()?.components().next() == kit.components().next() {
        assert!(std::path::Path::new(path).is_relative());
    }
    assert_eq!(root.join(path).canonicalize()?, kit);
    assert_eq!(
        std::fs::read(root.join("src/main.rs"))?,
        std::fs::read(bins.join("combo.rs"))?
    );
    std::fs::write(root.join("src/main.rs"), "我的檔案")?;
    assert!(
        matches!(project::create("settings",&root),Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists)
    );
    assert_eq!(
        std::fs::read_to_string(root.join("src/main.rs"))?,
        "我的檔案"
    );
    // 每個範本都以相同的末層名稱建立一次，驗證共用建置快取時不可能互相覆蓋執行檔。
    let mut packages = std::collections::BTreeSet::new();
    for template in [
        "quick-start",
        "dates",
        "preferences",
        "remote",
        "bento-start",
        "settings",
        "records",
        "workspace",
        "board",
    ] {
        let parent = tmp.path().join(template);
        std::fs::create_dir(&parent)?;
        let app = parent.join("my-app");
        project::create(template, &app)?;
        let manifest = std::fs::read_to_string(app.join("Cargo.toml"))?;
        let package = manifest
            .lines()
            .find_map(|line| line.strip_prefix("name = "))
            .ok_or("缺少名稱")?;
        assert!(
            packages.insert(package.to_owned()),
            "範本輸出檔名重複 {template}"
        );
        assert_eq!(
            manifest.contains("default-features = false"),
            matches!(
                template,
                "quick-start" | "dates" | "preferences" | "remote" | "bento-start"
            )
        );
    }
    // 同一個目錄名搭配不同的單件或組合鍵，產生的套件名稱都必須合法且唯一。
    for entry in catalog_ui::entries() {
        let parent = tmp.path().join(entry.id);
        std::fs::create_dir(&parent)?;
        let app = parent.join("my-app");
        project::create(entry.id, &app)?;
        let manifest = std::fs::read_to_string(app.join("Cargo.toml"))?;
        let package = manifest
            .lines()
            .find_map(|line| line.strip_prefix("name = "))
            .ok_or("缺少元件套件名稱")?;
        let name = package.trim_matches('"');
        assert!(name.starts_with("bricks-") && name.ends_with("-my-app"));
        assert!(
            name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
            "{name}"
        );
        assert!(
            packages.insert(package.to_owned()),
            "元件輸出檔名重複 {name}"
        );
    }
    // 同一範本建立多份中文目錄時也必須保留各自的輸出。
    for name in ["海岸 設計", "山景 設計"] {
        let app = tmp.path().join(name);
        project::create("preferences", &app)?;
        let text = std::fs::read_to_string(app.join("Cargo.toml"))?;
        let package = text
            .lines()
            .find_map(|line| line.strip_prefix("name = "))
            .ok_or("缺少名稱")?;
        assert!(packages.insert(package.to_owned()));
    }
    Ok(())
}

/// <summary>完整展廳需附上所有可編輯的業務模組，並透過相依取得公開圖鑑。重建不可改寫已修改的資料。</summary>
#[test]
fn gallery_project() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    for key in ["bento", "catalog"] {
        let project = temp.path().join(key);
        project::create(key, &project)?;
        let read = std::fs::read_to_string(project.join("Cargo.toml"))?;
        assert!(read.contains("features = [\"catalog\"]"));
        assert_eq!(read.contains("default-features = false"), key == "catalog");
        let src = project.join("src");
        if key == "bento" {
            assert_eq!(
                std::fs::read_to_string(src.join("main.rs"))?,
                include_str!("egui_bento.rs")
            );
            assert_eq!(
                std::fs::read_to_string(src.join("bento/board.rs"))?,
                include_str!("bento/board.rs")
            );
            let data = src.join("bento/content.rs");
            assert_eq!(
                std::fs::read_to_string(&data)?,
                include_str!("bento/content.rs")
            );
            assert!(src.join("bento/tests.rs").is_file());
            assert!(
                std::fs::read_to_string(src.join("catalog_ui.rs"))?
                    .contains("rust_ui_bricks::catalog")
            );
            std::fs::write(&data, "自己的行程")?;
            assert!(project::create(key, &project).is_err());
            assert_eq!(std::fs::read_to_string(data)?, "自己的行程");
        } else {
            assert_eq!(std::fs::read_dir(src)?.count(), 1);
        }
    }
    Ok(())
}
