//! 對兩份已封裝的套件編譯相同外部程式，交叉讀取結果。完全不讀寫使用者的工作區。
use bricks_resolve::{
    CatalogCoveragePolicy, CatalogVersion, SnapshotBuildOptions, ThemeSpec, decode_binary_snapshot,
    encode_binary_snapshot,
};
use std::{error::Error, fs, path::Path};

/// <summary>一個程序寫入，另一個程序用自己的型別和目錄政策還原。保留少數未知位址的診斷。</summary>
fn theme(directory: &Path, write: bool, additive: bool) -> Result<(), Box<dyn Error>> {
    let file = directory.join(if additive {
        "additive.bin"
    } else {
        "plain.bin"
    });
    let mut options = SnapshotBuildOptions::default_for("bricks.preview");
    if additive {
        options.catalog_components = CatalogVersion::new(1, 2)?;
        options.additive_unknown_component_address = Some("components.timeline_v2.dot");
    }
    let (data, ids) = encode_binary_snapshot(&ThemeSpec::default(), options)?;
    if write {
        fs::write(&file, &data)?;
    }
    let prior = fs::read(file)?;
    let loaded = decode_binary_snapshot(&prior, CatalogCoveragePolicy::AllowAdditiveCatalog)?;
    assert_eq!(loaded.ids, ids);
    assert_eq!(loaded.theme_id, "bricks.preview");
    assert_eq!(prior, data);
    assert_eq!(loaded.uncovered_addresses.len(), usize::from(additive));
    if additive {
        assert_eq!(loaded.uncovered_addresses[0], "components.timeline_v2.dot");
    }
    let strict = decode_binary_snapshot(&prior, CatalogCoveragePolicy::RequireFullCatalog);
    assert_eq!(strict.is_err(), additive);
    Ok(())
}

/// <summary>工作台用鍵值及固定狀態還原，避免把新的顯示名稱或預設順序當作使用者配置。</summary>
#[cfg(feature = "desktop")]
fn layout(dir: &Path, write: bool) -> Result<(), Box<dyn Error>> {
    use rust_ui_bricks::prelude::*;
    let mut expected = Board::new(["左", "右"], [("河", "北岸", 0), ("海", "港口", 0)])?;
    expected.move_to("海", 1, 0)?;
    expected.pin("海", true)?;
    if write {
        let mut blank = Board::new(["左", "右"], [("河", "北岸", 0), ("海", "港口", 0)])?;
        let mut store = BoardStore::at(dir, "bridge", &mut blank)?;
        store.save(&expected)?;
    }
    let mut restored = Board::new(["甲", "乙"], [("海", "碼頭", 0), ("河", "橋", 1)])?;
    let store = BoardStore::at(dir, "bridge", &mut restored)?;
    assert!(!store.changed(&restored));
    assert_eq!(restored.layout(), expected.layout());
    assert!(!restored.can_undo());
    Ok(())
}

/// <summary>每次只執行明確指定的讀取或寫入模式，交付物由外層的獨立程序核對。</summary>
fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().ok_or("缺少隔離目錄")?;
    let dir = Path::new(&path);
    let action = args.next().ok_or("缺少操作")?;
    let write = action == "write";
    if !write && action != "read" {
        return Err("未知操作".into());
    }
    theme(dir, write, false)?;
    theme(dir, write, true)?;
    #[cfg(feature = "desktop")]
    layout(dir, write)?;
    Ok(())
}
