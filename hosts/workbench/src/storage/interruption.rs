//! 直接經過設定與版面的正式儲存路徑。只有測試版能指定離開位置，所有寫入都在隔離資料夾。
use super::*;
use crate::{Action, Screen, Workbench};
use std::{cell::Cell, env, error::Error, process};

const STEP: &str = "BRICKS_TEST_INTERRUPTED_WRITE";
const EXIT: i32 = 86;
type Test = Result<(), Box<dyn Error>>;
thread_local! {
    static PHASE: Cell<&'static str> = const { Cell::new("") };
}

/// <summary>略過 Rust 解構與正常回覆，交由作業系統收回程序的檔案鎖。</summary>
pub(super) fn at(point: &str) {
    if PHASE.get() == point {
        process::exit(EXIT);
    }
}

/// <summary>只有離開的子程序將資料寫到一半。一般儲存仍使用原來的一次寫入。</summary>
pub(super) fn before_write(temp: &mut NamedTempFile, bytes: &[u8]) -> Result<(), BricksError> {
    at("created");
    if PHASE.get() == "partial" {
        temp.write_all(&bytes[..bytes.len() / 2])
            .map_err(io_error)?;
        at("partial");
    }
    Ok(())
}

/// <summary>兩種文件均走使用者實際會使用的儲存入口。</summary>
fn commit(dir: &Path, target: &str, value: &str) -> Test {
    if target == "settings" {
        let mut page = Workbench::at(Screen::Settings, dir.into())?;
        page.edit(value);
        page.dispatch(Action::Save);
        assert!(!page.error && !page.settings.is_dirty());
    } else {
        BoardFile::open(dir, "journey")?.save(&[(value.to_owned(), 1, true)])?;
    }
    Ok(())
}

/// <summary>正式檔案的讀取者不載入尚未發布的完整暫存或半份資料。</summary>
fn check(dir: &Path, target: &str, value: Option<&str>) -> Test {
    if target == "settings" {
        assert_eq!(load(dir)?.as_ref().map(|s| s.name.as_str()), value);
        let page = Workbench::at(Screen::Settings, dir.into())?;
        assert!(!page.settings.is_dirty());
        if let Some(name) = value {
            assert_eq!(page.text(), name);
        }
    } else {
        let file = BoardFile::open(dir, "journey")?;
        assert_eq!(
            file.rows(),
            value.map(|s| vec![(s.to_owned(), 1, true)]).as_deref()
        );
    }
    Ok(())
}

/// <summary>首次建立及更新各測空檔、寫到一半、同步完成及已替換未回覆。逐一等候獨立程序退出後才再次開啟。</summary>
#[test]
fn restart_after_interrupted_publication() -> Test {
    let phases = ["created", "partial", "synced", "published"];
    if let Ok(spec) = env::var(STEP) {
        let dir = env::current_dir()?;
        let (target, phase) = spec.split_once('/').ok_or("缺少時機")?;
        assert!(matches!(target, "settings" | "board"));
        assert_eq!(fs::read_to_string(dir.join(".interruption-test"))?, spec);
        PHASE.set(phases.into_iter().find(|s| *s == phase).ok_or("未知時機")?);
        commit(&dir, target, "新版本")?;
        return Err("未經指定的儲存時機".into());
    }
    for (target, filename) in [
        ("settings", "settings.json"),
        ("board", "board-journey.json"),
    ] {
        let reference = tempfile::tempdir()?;
        commit(reference.path(), target, "新版本")?;
        let complete = fs::read(reference.path().join(filename))?;
        for existed in [false, true] {
            for phase in phases {
                let temp = tempfile::tempdir()?;
                let dir = temp.path();
                let path = dir.join(filename);
                let spec = format!("{target}/{phase}");
                fs::write(dir.join(".interruption-test"), &spec)?;
                fs::write(dir.join(".tmp-other"), "其他應用")?;
                if existed {
                    commit(dir, target, "原版本")?;
                }
                let old = fs::read(&path).ok();
                let stale_settings = load(dir)?;
                let mut stale_board = BoardFile::open(dir, "journey")?;
                let result = process::Command::new(env::current_exe()?)
                    .args([
                        "--exact",
                        "storage::interruption::restart_after_interrupted_publication",
                        "--nocapture",
                        "--test-threads=1",
                    ])
                    .current_dir(dir)
                    .env(STEP, &spec)
                    .output()?;
                assert_eq!(
                    result.status.code(),
                    Some(EXIT),
                    "{}",
                    String::from_utf8_lossy(&result.stderr)
                );
                let version = if phase == "published" {
                    assert_eq!(fs::read(&path)?, complete);
                    // 即使沒有收到提交回覆，其他視窗也不能沿用舊基準再次覆寫。
                    if target == "settings" {
                        let current = load(dir)?.ok_or("缺少剛提交的設定")?;
                        assert!(save(dir, stale_settings.as_ref(), &current).is_err());
                    } else {
                        assert!(stale_board.save(&[]).is_err());
                    }
                    assert_eq!(fs::read(&path)?, complete);
                    Some("新版本")
                } else {
                    assert_eq!(fs::read(&path).ok(), old);
                    existed.then_some("原版本")
                };
                check(dir, target, version)?;
                if phase != "published" {
                    // 唯讀重開後驗證當時留下的實際位元組，不能以沒寫入來冒充恢復成功。
                    let prefix = format!(".rust-ui-bricks-{filename}-");
                    let pending = fs::read_dir(dir)?
                        .collect::<Result<Vec<_>, _>>()?
                        .into_iter()
                        .find(|e| e.file_name().to_string_lossy().starts_with(&prefix))
                        .ok_or("未留下指定階段的暫存")?;
                    let len = match phase {
                        "created" => 0,
                        "partial" => complete.len() / 2,
                        _ => complete.len(),
                    };
                    assert_eq!(fs::read(pending.path())?, &complete[..len]);
                }
                commit(dir, target, "重開後確認")?;
                check(dir, target, Some("重開後確認"))?;
                assert_eq!(fs::read_to_string(dir.join(".tmp-other"))?, "其他應用");
                let names: Vec<_> = fs::read_dir(dir)?
                    .map(|e| e.map(|item| item.file_name()))
                    .collect::<Result<_, _>>()?;
                assert_eq!(names.len(), 4, "{spec} 遺留檔案 {names:?}");
                println!(
                    "中斷重開 {target} 原檔={} {phase} 讀回={} 再存成功 殘留=0",
                    u8::from(existed),
                    version.unwrap_or("缺檔")
                );
            }
        }
    }
    Ok(())
}

/// <summary>兩份未結案暫存只由各自的儲存操作取回。相同前綴的其他檔案不參與回收。</summary>
#[test]
fn cleanup_is_per_document_and_requires_current_baseline() -> Test {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    commit(dir, "settings", "現有設定")?;
    let stale = dir.join(".rust-ui-bricks-settings.json-abcdefghijklmnopqrstuvwx");
    fs::write(&stale, "其他檔案")?;
    let stage = |name: &str, lock_name: &str| -> Result<PathBuf, Box<dyn Error>> {
        let lock = lock_file(dir, lock_name)?;
        let pending = staging::begin(dir, name, &lock)?;
        let (_, path) = pending.keep()?;
        Ok(path)
    };
    let settings = stage("settings.json", "settings.lock")?;
    let board = stage("board-journey.json", "board-journey.json.lock")?;
    let current = load(dir)?.ok_or("缺少原檔")?;
    assert!(save(dir, None, &current).is_err());
    assert!(settings.exists() && board.exists());
    commit(dir, "board", "新卡片")?;
    assert!(settings.exists() && !board.exists());
    commit(dir, "settings", "新設定")?;
    assert!(!settings.exists());
    assert_eq!(fs::read_to_string(stale)?, "其他檔案");
    Ok(())
}

/// <summary>陌生、截斷及夾有路徑片段的鎖檔不能授權刪除，也不得覆寫原設定與識別。</summary>
#[test]
fn invalid_receipts_preserve_published_file() -> Test {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    commit(dir, "settings", "已確認")?;
    let lock = dir.join("settings.lock");
    let current = load(dir)?.ok_or("缺少原檔")?;
    let valid = fs::read(&lock)?;
    let mut invalid = valid.clone();
    invalid[b"rust-ui-bricks/v1/".len()] = b'/';
    for bytes in [
        invalid,
        vec![0; valid.len()],
        valid[..valid.len() - 1].to_vec(),
        vec![0; 1024],
    ] {
        fs::write(&lock, &bytes)?;
        assert!(save(dir, Some(&current), &current).is_err());
        assert_eq!(fs::read(&lock)?, bytes);
        check(dir, "settings", Some("已確認"))?;
    }
    fs::write(lock, [])?;
    commit(dir, "settings", "舊式空鎖可用")?;
    Ok(())
}

/// <summary>檔名相同但指向其他資料的暫存或鎖檔一律保留，驗證軟連結、硬連結及同名替換。</summary>
#[cfg(unix)]
#[test]
fn replaced_paths_never_authorize_recovery() -> Test {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let other = dir.join("other");
    fs::write(&other, [])?;
    let locked = dir.join("settings.lock");
    let lock = lock_file(dir, "settings.lock")?;
    let pending = staging::begin(dir, "settings.json", &lock)?;
    let (file, path) = pending.keep()?;
    drop(lock);
    fs::rename(&path, dir.join("moved"))?;
    drop(file);
    fs::write(&path, "保留")?;
    let attempt = || -> Test {
        let lock = lock_file(dir, "settings.lock")?;
        assert!(staging::begin(dir, "settings.json", &lock).is_err());
        Ok(())
    };
    attempt()?;
    assert_eq!(fs::read_to_string(&path)?, "保留");
    fs::remove_file(&path)?;
    symlink(&other, &path)?;
    attempt()?;
    assert!(path.is_symlink());
    fs::remove_file(locked.as_path())?;
    symlink(&other, &locked)?;
    assert!(lock_file(dir, "settings.lock").is_err());
    fs::remove_file(&locked)?;
    fs::hard_link(&other, &locked)?;
    assert!(lock_file(dir, "settings.lock").is_err());
    assert_eq!(fs::metadata(other)?.len(), 0);
    Ok(())
}
