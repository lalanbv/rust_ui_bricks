//! 同一資料目錄內的合作寫入者共用目標鎖。鎖檔只記暫存識別，不含草稿或外部路徑。
use std::{
    fs::{self, File, Metadata},
    io::{self, ErrorKind, Read, Seek, Write},
    path::Path,
};
use tempfile::{Builder, NamedTempFile};

const SIGNATURE: &[u8] = b"rust-ui-bricks/v1/";
const TOKEN: usize = 24;
const SIZE: usize = SIGNATURE.len() + TOKEN + 16;

/// <summary>限制為一般檔案。Unix 另核對裝置、檔案編號與連結數，保留已被替換的同名檔。</summary>
fn identity(meta: &Metadata) -> io::Result<[u8; 16]> {
    if !meta.is_file() {
        return Err(ErrorKind::InvalidData.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() != 1 {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut id = [0; 16];
        id[..8].copy_from_slice(&meta.dev().to_le_bytes());
        id[8..].copy_from_slice(&meta.ino().to_le_bytes());
        Ok(id)
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // 只讀一般檔案，避免沿重解析點變更其他資料。建立時間在寫入內容後仍保持不變。
        const REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & REPARSE_POINT != 0 {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut id = [0; 16];
        id[..8].copy_from_slice(&meta.creation_time().to_le_bytes());
        Ok(id)
    }
    #[cfg(not(any(unix, windows)))]
    {
        Err(ErrorKind::Unsupported.into())
    }
}

/// <summary>建立前排除特殊路徑，取鎖後再核對已開啟的檔案，避免向連結目標寫入識別。</summary>
pub(super) fn check_lock(path: &Path, opened: Option<&File>) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound && opened.is_none() => Ok(()),
        Err(e) => Err(e),
        Ok(meta) => {
            let id = identity(&meta)?;
            if let Some(file) = opened
                && identity(&file.metadata()?)? != id
            {
                return Err(ErrorKind::InvalidData.into());
            }
            Ok(())
        }
    }
}

/// <summary>只處理鎖檔指定的單一隨機檔名。名稱前綴由已驗證的目標產生，不信任鎖檔中的路徑。</summary>
fn recover(dir: &Path, prefix: &str, receipt: &[u8]) -> io::Result<()> {
    let body = receipt
        .strip_prefix(SIGNATURE)
        .ok_or(ErrorKind::InvalidData)?;
    let (token, expected) = body.split_at(TOKEN);
    if !token.iter().all(u8::is_ascii_alphanumeric) {
        return Err(ErrorKind::InvalidData.into());
    }
    let token = std::str::from_utf8(token).map_err(|_| ErrorKind::InvalidData)?;
    let path = dir.join(format!("{prefix}{token}"));
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(meta) if identity(&meta)? == expected => fs::remove_file(path),
        Ok(_) => Err(ErrorKind::InvalidData.into()),
    }
}

/// <summary>僅在持有目標鎖且基準一致時開始。先記錄建立成功的空檔，再讓呼叫者寫入內容。</summary>
pub(super) fn begin(dir: &Path, name: &str, mut lock: &File) -> io::Result<NamedTempFile> {
    let prefix = format!(".rust-ui-bricks-{name}-");
    let mut receipt = [0; SIZE];
    match lock.metadata()?.len() {
        0 => {}
        n if n == SIZE as u64 => {
            lock.read_exact(&mut receipt)?;
            recover(dir, &prefix, &receipt)?;
            lock.rewind()?;
        }
        _ => return Err(ErrorKind::InvalidData.into()),
    }
    let temp = Builder::new()
        .prefix(&prefix)
        .rand_bytes(TOKEN)
        .tempfile_in(dir)?;
    let token = temp
        .path()
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix(&prefix))
        .filter(|s| s.len() == TOKEN && s.bytes().all(|b| b.is_ascii_alphanumeric()))
        .ok_or(ErrorKind::InvalidData)?;
    let (tag, body) = receipt.split_at_mut(SIGNATURE.len());
    tag.copy_from_slice(SIGNATURE);
    body[..TOKEN].copy_from_slice(token.as_bytes());
    body[TOKEN..].copy_from_slice(&identity(&temp.as_file().metadata()?)?);
    if let Err(error) = lock.write_all(&receipt) {
        // 此時已回收舊暫存，新檔仍空白。短寫失敗要允許下次重試，不保留半份識別。
        let _ = lock.set_len(0);
        return Err(error);
    }
    Ok(temp)
}
