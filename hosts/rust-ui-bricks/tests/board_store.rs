//! 驗證外部應用使用的公開介面。所有讀寫只在各自的臨時目錄。
#![cfg(feature = "settings")]
use rust_ui_bricks::prelude::*;
use std::{error::Error, fs};

type Result = std::result::Result<(), Box<dyn Error>>;
type Columns = Board<&'static str, 2, 3>;

/// <summary>兩個卡片刻意使用同名標題，讀回只能依業務鍵。</summary>
fn columns() -> std::result::Result<Columns, Box<dyn Error>> {
    Ok(Board::new(
        ["左", "右"],
        [("河", "站點", 0), ("山", "站點", 1), ("海", "餐廳", 0)],
    )?)
}

/// <summary>首次載入不建立目錄，保存後重開依鍵還原，且不把上次啟動的編輯歷史帶回。</summary>
#[test]
fn explicit_save_roundtrip() -> Result {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("工作區");
    let mut original = columns()?;
    let mut store = BoardStore::at(&dir, "route", &mut original)?;
    original.move_to("海", 1, 1)?;
    original.pin("海", true)?;
    assert!(store.changed(&original));
    assert!(!dir.exists());
    store.save(&original)?;
    assert!(!store.changed(&original));
    assert!(!dir.join("settings.json").exists());
    let mut translated = Board::new(
        ["A", "B"],
        [("山", "Mall", 1), ("海", "Sea", 0), ("河", "River", 1)],
    )?;
    let handle = BoardStore::at(&dir, "route", &mut translated)?;
    assert_eq!(translated.layout(), original.layout());
    assert!(!translated.can_undo());
    assert!(!translated.can_redo());
    assert!(translated.reset());
    assert!(handle.changed(&translated));
    assert!(translated.undo());
    assert!(!handle.changed(&translated));
    Ok(())
}

/// <summary>兩個視窗先後儲存，後者必須明確讀回，再決定是否復原自己的版面。</summary>
#[test]
fn two_windows_and_reload() -> Result {
    let dir = tempfile::tempdir()?;
    let mut first = columns()?;
    let mut second = columns()?;
    let mut a = BoardStore::at(dir.path(), "trip", &mut first)?;
    let mut b = BoardStore::at(dir.path(), "trip", &mut second)?;
    first.pin("海", true)?;
    second.move_to("河", 1, 0)?;
    let local = second.layout();
    a.save(&first)?;
    let path = dir.path().join("board-trip.json");
    let before = fs::read(&path)?;
    assert!(matches!(b.save(&second), Err(e) if e.code == "storage.conflict"));
    assert_eq!(before, fs::read(&path)?);
    assert_eq!(second.layout(), local);
    assert!(b.changed(&second));
    assert!(b.reload(&mut second)?);
    assert_eq!(second.layout(), first.layout());
    assert!(second.undo());
    assert_eq!(second.layout(), local);
    b.save(&second)?;
    assert!(a.reload(&mut first)?);
    assert_eq!(first.layout(), local);
    fs::remove_file(path)?;
    assert!(matches!(a.save(&first), Err(e) if e.code == "storage.conflict"));
    assert!(a.reload(&mut first)?);
    assert_eq!(first.layout(), columns()?.layout());
    Ok(())
}

/// <summary>重複、缺漏、欄號越界、未知版本及損壞檔案全部保留既有版面、歷史及磁碟原文。</summary>
#[test]
fn invalid_input_keeps_state() -> Result {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("board-trip.json");
    let mut board = columns()?;
    let mut store = BoardStore::at(dir.path(), "trip", &mut board)?;
    board.pin("河", true)?;
    let layout = board.layout();
    let revision = board.revision();
    for doc in [
        r#"{"version":1,"cards":[["河",1,true],["山",0,false],["河",1,true]]}"#,
        r#"{"version":1,"cards":[["河",0,true]]}"#,
        r#"{"version":1,"cards":[["海",2,true],["山",0,false],["河",1,true]]}"#,
        r#"{"version":1,"cards":[["海",0,true],["山",0,false],["雲",1,true]]}"#,
        r#"{"version":2,"cards":[]}"#,
        r#"{"version":1,"other":[]}"#,
        "broken",
    ] {
        fs::write(&path, doc)?;
        assert!(store.reload(&mut board).is_err());
        assert!(BoardStore::at(dir.path(), "trip", &mut board).is_err());
        assert!(store.save(&board).is_err());
        assert_eq!(fs::read_to_string(&path)?, doc);
        assert_eq!(board.layout(), layout);
        assert_eq!(board.revision(), revision);
        assert!(board.can_undo());
        assert!(store.changed(&board));
    }
    fs::write(&path, vec![b' '; 256 * 1024 + 1])?;
    assert!(matches!(store.reload(&mut board),Err(e) if e.code=="board.too_large"));
    Ok(())
}

/// <summary>檔名與卡片鍵各自驗證，並允許使用專案自己的編碼規則。</summary>
#[test]
fn namespaces_and_custom_keys() -> Result {
    let dir = tempfile::tempdir()?;
    let mut board = columns()?;
    for invalid in ["", "../trip", "Trip", "a/b", "a.b"] {
        assert!(BoardStore::at(dir.path(), invalid, &mut board).is_err());
    }
    assert!(BoardStore::with_keys(dir.path(), "alpha", &mut board, |_| "same".into()).is_err());
    assert!(BoardStore::with_keys(dir.path(), "alpha", &mut board, |_| " ".into()).is_err());
    let encode = |key| format!("路線/{key}");
    let mut store = BoardStore::with_keys(dir.path(), "alpha", &mut board, encode)?;
    board.pin("山", true)?;
    store.save(&board)?;
    let mut other = columns()?;
    BoardStore::at(dir.path(), "beta", &mut other)?;
    assert_ne!(other.layout(), board.layout());
    BoardStore::with_keys(dir.path(), "alpha", &mut other, encode)?;
    assert_eq!(other.layout(), board.layout());
    Ok(())
}

/// <summary>鎖由另一個寫入端持有時不等待，不更改基準，釋放後同一個儲存物件可重試。</summary>
#[test]
fn busy_then_retry() -> Result {
    let dir = tempfile::tempdir()?;
    let mut board = columns()?;
    let mut store = BoardStore::at(dir.path(), "trip", &mut board)?;
    let lock = fs::File::create(dir.path().join("board-trip.json.lock"))?;
    lock.try_lock()?;
    board.pin("河", true)?;
    assert!(matches!(store.save(&board),Err(e) if e.code=="storage.busy"));
    assert!(store.changed(&board));
    assert!(!dir.path().join("board-trip.json").exists());
    drop(lock);
    store.save(&board)?;
    assert!(!store.changed(&board));
    Ok(())
}
