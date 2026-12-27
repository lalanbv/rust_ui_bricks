//! 新專案只引用目前的原生套件，與圖鑑複製、批次輸出共用同一份程式。
use crate::catalog_ui::{COMPONENT_REGISTRY, sample};
use std::{
    fs,
    io::{self, ErrorKind, Write},
    path::{Component, Path, PathBuf},
};

/// <summary>完整展廳保留可編輯的業務模組及互動測試。圖鑑直接連到套件中同一份公開實作。</summary>
const GALLERY: &[(&str, &str)] = &[
    ("catalog_ui.rs", include_str!("exports.rs")),
    ("bento/mod.rs", include_str!("../bento/mod.rs")),
    ("bento/board.rs", include_str!("../bento/board.rs")),
    ("bento/content.rs", include_str!("../bento/content.rs")),
    ("bento/art.rs", include_str!("../bento/art.rs")),
    ("bento/nav.rs", include_str!("../bento/nav.rs")),
    ("bento/tools.rs", include_str!("../bento/tools.rs")),
    ("bento/trip.rs", include_str!("../bento/trip.rs")),
    ("bento/tests.rs", include_str!("../bento/tests.rs")),
];

/// <summary>每個範本連同需要的功能一起選擇，防止在單元件專案引入整套工作台或圖鑑。</summary>
struct Template {
    main: String,
    features: &'static str,
    modules: &'static [(&'static str, &'static str)],
}

/// <summary>需要完整工作區的範本才開啟設定功能。先找出原文，避免不存在的鍵建立空專案。</summary>
fn template(id: &str) -> io::Result<Template> {
    let lean = ", default-features = false";
    let (code, features) = match id {
        "quick-start" => (include_str!("../quick_start.rs"), lean),
        "bento-start" => (include_str!("../bento_start.rs"), lean),
        "surfaces" => (include_str!("../surfaces.rs"), lean),
        "dates" => (include_str!("../dates.rs"), lean),
        "preferences" => (include_str!("../preferences.rs"), lean),
        "workspace" => (include_str!("../workspace.rs"), ""),
        "board" => (include_str!("../board.rs"), ""),
        "settings" => (include_str!("../settings.rs"), ""),
        "records" => (include_str!("../records.rs"), ""),
        "catalog" => (
            include_str!("embedded.rs"),
            ", default-features = false, features = [\"catalog\"]",
        ),
        "bento" => (
            include_str!("../egui_bento.rs"),
            ", features = [\"catalog\"]",
        ),
        _ => {
            let item = COMPONENT_REGISTRY
                .iter()
                .find(|item| item.id == id)
                .ok_or_else(|| {
                    io::Error::new(ErrorKind::InvalidInput, "找不到指定的範本或元件鍵")
                })?;
            let example = sample(item.kind)
                .ok_or_else(|| io::Error::new(ErrorKind::Unsupported, "此元件目前僅有規格"))?;
            return Ok(Template {
                main: example.program(),
                features: lean,
                modules: &[],
            });
        }
    };
    Ok(Template {
        main: code.to_owned(),
        features,
        modules: if id == "bento" { GALLERY } else { &[] },
    })
}

/// <summary>以專案根目錄為起點建立相對路徑。Windows 跨磁碟時才需要完整路徑。</summary>
fn dependency_path(project: &Path, kit: &Path) -> io::Result<String> {
    let common = project
        .components()
        .zip(kit.components())
        .take_while(|(a, b)| a == b)
        .count();
    let mut relative = PathBuf::new();
    if common == 0 {
        relative.push(kit);
    } else {
        for part in project.components().skip(common) {
            if matches!(part, Component::Normal(_)) {
                relative.push("..");
            }
        }
        relative.extend(kit.components().skip(common));
    }
    let raw = relative
        .to_str()
        .filter(|s| !s.chars().any(char::is_control))
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "無法將套件路徑寫入清單"))?;
    // TOML 基本字串僅需要對反斜線及引號跳脫，中文和空白原樣保留。
    Ok(raw.replace('\\', "\\\\").replace('"', "\\\""))
}

/// <summary>只寫入剛建立的檔案，避免覆蓋原來的程式。</summary>
fn write_new(path: &Path, content: &str) -> io::Result<()> {
    fs::File::create_new(path)?.write_all(content.as_bytes())
}

/// <summary>取得本次啟動的元件庫。相同來源共用編譯快取時，編譯時的目錄可能已搬移或屬於另一份副本。</summary>
fn current_kit() -> io::Result<PathBuf> {
    let module = Path::new("examples/catalog_ui/project.rs");
    let root = if let Some(directory) = std::env::var_os("CARGO_MANIFEST_DIR") {
        // cargo run 會按本次 --manifest-path 提供目錄，不受呼叫端的工作目錄影響。
        PathBuf::from(directory)
    } else if module.is_file() {
        // 直接執行已編譯的圖鑑時，優先接受目前開啟的套件目錄。
        std::env::current_dir()?
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    };
    if !root.join(module).is_file() || !root.join("Cargo.toml").is_file() {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            "請從目前的套件重新執行圖鑑",
        ));
    }
    root.canonicalize()
}

/// <summary>區分共用建置目錄中的不同範本及同一範本的不同專案。搬移上層目錄不會影響輸出檔名。</summary>
fn package_name(id: &str, directory: &std::ffi::OsStr) -> String {
    // 只接受已由 template 驗證的內建識別。限制目錄片段，避免空格、引號或非 Unicode 路徑進入清單。
    let kind = id.strip_prefix("bricks.").unwrap_or(id).replace('_', "-");
    let suffix = match directory.to_str() {
        Some(s) if s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') => {
            s.to_owned()
        }
        _ => {
            // 中文目錄採用短識別。只使用末層名稱，讓同一份起始工程從不同暫存路徑產生相同清單。
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hash = DefaultHasher::new();
            directory.as_encoded_bytes().hash(&mut hash);
            format!("{:016x}", hash.finish())
        }
    };
    format!("bricks-{kind}-{suffix}")
}

/// <summary>建立獨立 Cargo 專案。路徑必須是新目錄，工具不執行產生的程式或下載相依。</summary>
pub fn create(id: &str, dir: &Path) -> io::Result<()> {
    let template = template(id)?;
    let kit = current_kit()?;
    // 開發包和完整工程都以同一名稱引用。從目前解壓副本定位，不能回退至編譯時的舊路徑。
    if !kit.join("Cargo.toml").is_file() {
        return Err(io::Error::new(ErrorKind::NotFound, "缺少鏽磚套件"));
    }
    let name = dir
        .file_name()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "請指定新專案的目錄名稱"))?;
    let parent = dir
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let project = parent.join(name);
    let path = dependency_path(&project, &kit)?;
    let features = template.features;
    let package = package_name(id, name);
    let manifest = format!(
        "[package]\nname = \"{package}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrust-ui-bricks = {{ path = \"{path}\"{features} }}\n\n[workspace]\n"
    );
    fs::create_dir(&project)?;
    fs::create_dir(project.join("src"))?;
    let source = project.join("src");
    write_new(&source.join("main.rs"), &template.main)?;
    for (module, text) in template.modules {
        let file = source.join(module);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        write_new(&file, text)?;
    }
    write_new(&project.join("Cargo.toml"), &manifest)?;
    write_new(&project.join(".gitignore"), "/target/\n")?;
    Ok(())
}
