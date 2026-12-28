//! 工作台只儲存卡片排列，不接觸設定草稿、顯示標題或卡片業務內容。
use super::{BricksError, File, Path, PathBuf, Read, io_error, json, lock_file, replace_file};
use serde_json::Value;

const MAX_BYTES: u64 = 256 * 1024;
type Row = (String, usize, bool);

/// <summary>跨宿主的具名版面檔案。保留上次成功讀取的原文，用於偵測其他視窗的修改。</summary>
pub struct BoardFile {
    dir: PathBuf,
    name: String,
    baseline: Option<Vec<u8>>,
    rows: Option<Vec<Row>>,
}

impl BoardFile {
    /// <summary>限制檔名為單層穩定識別，避免大小寫相異的識別在部分檔案系統共用同一檔案。</summary>
    pub fn open(dir: &Path, id: &str) -> Result<Self, BricksError> {
        if id.is_empty()
            || id.len() > 64
            || !id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
        {
            return Err(BricksError::invalid("board.invalid_name"));
        }
        Self::load(dir, format!("board-{id}.json"))
    }

    /// <summary>同一份原文同時用於解析與比對，避免兩次開檔間來源被更換。</summary>
    fn load(dir: &Path, name: String) -> Result<Self, BricksError> {
        let baseline = read(&dir.join(&name))?;
        let rows = baseline.as_deref().map(parse).transpose()?;
        Ok(Self {
            dir: dir.to_owned(),
            name,
            baseline,
            rows,
        })
    }

    /// <summary>讀取開啟時的快照。前端確認所有業務鍵與欄號有效後才替換原有模型。</summary>
    pub fn rows(&self) -> Option<&[Row]> {
        self.rows.as_deref()
    }

    /// <summary>重新開啟同一來源，舊基準在呼叫端驗證新快照前保持可用。</summary>
    pub fn reopen(&self) -> Result<Self, BricksError> {
        Self::load(&self.dir, self.name.clone())
    }

    /// <summary>依序保留業務鍵、欄號及置頂狀態。在鎖內比較讀取基準，拒絕覆蓋新檔或復活已刪除的版面。</summary>
    pub fn save(&mut self, rows: &[Row]) -> Result<(), BricksError> {
        let bytes = format!("{}\n", json!({"version": 1, "cards": rows})).into_bytes();
        if bytes.len() as u64 > MAX_BYTES {
            return Err(BricksError::invalid("board.too_large"));
        }
        let lock = lock_file(&self.dir, &format!("{}.lock", self.name))?;
        if read(&self.dir.join(&self.name))? != self.baseline {
            return Err(BricksError::stale("storage.conflict"));
        }
        replace_file(&self.dir, &self.name, &bytes, &lock)?;
        self.baseline = Some(bytes);
        self.rows = Some(rows.to_vec());
        Ok(())
    }
}

/// <summary>查詢不建立資料夾。超出大小上限即停止讀取，只有檔案不存在才視為首次使用。</summary>
fn read(path: &Path) -> Result<Option<Vec<u8>>, BricksError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io_error(error)),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(BricksError::format("board.too_large"));
    }
    Ok(Some(bytes))
}

/// <summary>嚴格檢查結構和版本，不將未支援的格式當成空白版面。</summary>
fn parse(bytes: &[u8]) -> Result<Vec<Row>, BricksError> {
    let invalid = BricksError::format("board.invalid_file");
    let mut doc: Value = serde_json::from_slice(bytes).map_err(|_| invalid)?;
    if doc["version"] != 1
        || doc.get("cards").is_none()
        || doc.as_object().is_none_or(|object| object.len() != 2)
    {
        return Err(invalid);
    }
    serde_json::from_value(doc["cards"].take()).map_err(|_| invalid)
}
