//! 參考應用的本機資料，只有使用者確認才寫入。

use bricks_components::apps::{RECORD_FIXTURES, STATIONS, WorkspaceSettings};
use bricks_list_data::SelectionActionTicket;
use bricks_tokens::{BricksError, GlassStyle};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
mod board;
#[cfg(test)]
mod interruption;
mod staging;
pub use board::BoardFile;

/// <summary>將檔案錯誤收斂為穩定代碼，避免把輸入內容帶入診斷。</summary>
fn io_error(_: std::io::Error) -> BricksError {
    BricksError::host_failure("storage.io")
}

/// <summary>載入有上限的本機設定，損壞或未知格式保持原檔。</summary>
pub fn load(dir: &Path) -> Result<Option<WorkspaceSettings>, BricksError> {
    let file = match File::open(dir.join("settings.json")) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(e) => {
            return Err(io_error(e));
        }
    };
    let invalid = BricksError::format("storage.invalid_settings");
    let mut bytes = Vec::new();
    file.take(8193).read_to_end(&mut bytes).map_err(io_error)?;
    if bytes.len() > 8192 {
        return Err(invalid);
    }
    let v: Value = serde_json::from_slice(&bytes).map_err(|_| invalid)?;
    let string = |key: &str| v[key].as_str().ok_or(invalid);
    let name = string("name")?;
    let station_id = v["station"].as_u64().ok_or(invalid)?;
    if v["version"] != 1
        || WorkspaceSettings::validate_name(name).is_err()
        || !STATIONS.iter().any(|s| s.enabled && s.id == station_id)
    {
        return Err(invalid);
    }
    // 舊版沒有此欄位。只有缺欄才使用預設值，損壞的自訂資料不可靜默覆寫。
    let glass = if let Some(g) = v.get("glass") {
        let percent = |key: &str| {
            g[key]
                .as_u64()
                .filter(|n| *n <= 100)
                .map(|n| n as u8)
                .ok_or(invalid)
        };
        GlassStyle {
            opacity: percent("opacity")?,
            blur: percent("blur")?,
            refraction: percent("refraction")?,
            tint: percent("tint")?,
            highlight: percent("highlight")?,
            reduce_transparency: g["reduceTransparency"].as_bool().ok_or(invalid)?,
        }
    } else {
        GlassStyle::default()
    };
    Ok(Some(WorkspaceSettings {
        name: name.into(),
        station_id,
        mode: string("mode")?.parse()?,
        brand: string("brand")?.parse()?,
        surface: string("surface")?.parse()?,
        glass,
        radius: string("radius")?.parse()?,
        density: string("density")?.parse()?,
    }))
}

/// <summary>由呼叫端持有鎖至正式檔案替換完成。設定與各工作台使用不同的鎖。</summary>
fn lock_file(dir: &Path, name: &str) -> Result<File, BricksError> {
    fs::create_dir_all(dir).map_err(io_error)?;
    let path = dir.join(name);
    staging::check_lock(&path, None).map_err(io_error)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
        .map_err(io_error)?;
    lock.try_lock().map_err(|error| match error {
        fs::TryLockError::WouldBlock => BricksError::action_busy("storage.busy"),
        fs::TryLockError::Error(error) => io_error(error),
    })?;
    staging::check_lock(&path, Some(&lock)).map_err(io_error)?;
    Ok(lock)
}

/// <summary>先同步同目錄的暫存檔，只有完整寫入後才替換正式資料。</summary>
fn replace_file(dir: &Path, name: &str, bytes: &[u8], lock: &File) -> Result<(), BricksError> {
    let mut temp = staging::begin(dir, name, lock).map_err(io_error)?;
    #[cfg(test)]
    interruption::before_write(&mut temp, bytes)?;
    temp.write_all(bytes).map_err(io_error)?;
    temp.as_file().sync_all().map_err(io_error)?;
    #[cfg(test)]
    interruption::at("synced");
    temp.persist(dir.join(name))
        .map_err(|e| io_error(e.error))?;
    #[cfg(test)]
    interruption::at("published");
    Ok(())
}

/// <summary>在跨程序檔案鎖內檢查基準，同目錄暫存完成後才原子替換。</summary>
pub fn save(
    dir: &Path,
    baseline: Option<&WorkspaceSettings>,
    next: &WorkspaceSettings,
) -> Result<(), BricksError> {
    let lock = lock_file(dir, "settings.lock")?;
    // 未建立檔案的預設外觀可由應用提供。缺檔和明確存過預設值也必須視為不同版本。
    if load(dir)?.as_ref() != baseline {
        return Err(BricksError::stale("storage.conflict"));
    }
    let mut doc = json!({"version": 1, "name": next.name, "station": next.station_id,
        "mode": next.mode.as_str(), "brand": next.brand.as_str(), "surface": next.surface.as_str(),
        "radius": next.radius.as_str(), "density": next.density.as_str()});
    let g = next.glass;
    if g != g.normalized() {
        return Err(BricksError::format("storage.invalid_settings"));
    }
    if g != GlassStyle::default() {
        doc["glass"] = json!({
            "opacity": g.opacity, "blur": g.blur, "refraction": g.refraction,
            "tint": g.tint, "highlight": g.highlight, "reduceTransparency": g.reduce_transparency
        });
    }
    replace_file(dir, "settings.json", format!("{doc}\n").as_bytes(), &lock)
}

/// <summary>只匯出確認時凍結的可操作列，檔名由系統生成，不覆寫舊檔。</summary>
pub fn export(dir: &Path, ticket: &SelectionActionTicket<u32, 32>) -> Result<PathBuf, BricksError> {
    fs::create_dir_all(dir).map_err(io_error)?;
    // 途中若有無效資料或寫入失敗，暫存檔的名稱不能被 records-*.csv 匹配。
    let mut file = NamedTempFile::new_in(dir).map_err(io_error)?;
    file.write_all("\u{feff}編號,印件,負責人,取件站,預約時間,狀態\r\n".as_bytes())
        .map_err(io_error)?;
    for item in ticket.ready_slice().iter().flatten() {
        let row = RECORD_FIXTURES
            .iter()
            .find(|r| r.id == item.key && r.eligible)
            .ok_or_else(|| BricksError::stale("records.stale_row"))?;
        let info = row
            .info()
            .ok_or_else(|| BricksError::stale("records.stale_detail"))?;
        let escape = |s: &str| s.replace('"', "\"\"");
        write!(
            file,
            "{},\"{}\",\"{}\",{},\"{}\",{}\r\n",
            row.id,
            escape(row.title),
            escape(row.owner),
            row.station_id,
            info.appointment,
            info.status.label()
        )
        .map_err(io_error)?;
    }
    let suffix = file
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| BricksError::host_failure("storage.io"))?
        .trim_start_matches('.');
    let path = dir.join(format!("records-{suffix}.csv"));
    publish_export(file, path)
}

/// <summary>先同步完整資料，再於同目錄建立正式名稱。目標已存在時不覆寫任何既有匯出。</summary>
fn publish_export(file: NamedTempFile, path: PathBuf) -> Result<PathBuf, BricksError> {
    file.as_file().sync_all().map_err(io_error)?;
    file.persist_noclobber(&path)
        .map_err(|e| io_error(e.error))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    /// <summary>最後一步名稱衝突時保留舊檔並清理暫存，完整資料只在發布成功後可見。</summary>
    #[test]
    fn collision_preserves_existing_export() -> Result<(), Box<dyn Error>> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("records-test.csv");
        let mut staged = NamedTempFile::new_in(directory.path())?;
        writeln!(staged, "新資料")?;
        assert!(!path.exists());
        fs::write(&path, "舊資料")?;
        assert!(publish_export(staged, path.clone()).is_err());
        assert_eq!(fs::read_to_string(&path)?, "舊資料");
        assert_eq!(fs::read_dir(directory.path())?.count(), 1);
        Ok(())
    }

    /// <summary>先寫了一列才發現離開集合的第二列時，目錄不留下部分匯出。</summary>
    #[test]
    fn stale_tail_leaves_no_partial_file() -> Result<(), Box<dyn Error>> {
        let directory = tempfile::tempdir()?;
        let mut list =
            bricks_list_data::ListStore::<u32, 32>::new(bricks_tokens::CollectionId::try_from(1)?);
        list.publish_collection(&[(2418, true), (9999, true)])?;
        list.publish_order(&[2418, 9999])?;
        assert!(list.toggle_row(2418, false));
        assert!(list.toggle_row(9999, false));
        let ticket = list.prepare_action_ticket(&[2418, 9999]);
        assert!(matches!(export(directory.path(),&ticket),Err(e) if e.code=="records.stale_row"));
        assert_eq!(fs::read_dir(directory.path())?.count(), 0);
        Ok(())
    }
}
