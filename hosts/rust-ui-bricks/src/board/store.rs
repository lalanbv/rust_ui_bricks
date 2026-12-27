//! 將可重用工作台連接到本機版面檔。只有明確呼叫 save 才會寫入磁碟。
use super::{Board, BricksError};
use bricks_workbench::BoardFile;
use std::path::Path;

/// <summary>持有一份成功讀回或儲存的版面。卡片鍵的文字必須唯一，且不受翻譯或列順序影響。</summary>
pub struct BoardStore<K: Copy, const Z: usize, const N: usize> {
    file: BoardFile,
    keys: [(K, String); N],
    saved: [(K, usize, bool); N],
    initial: [(K, usize, bool); N],
}

impl<K: Copy + Eq, const Z: usize, const N: usize> BoardStore<K, Z, N> {
    /// <summary>掛載個別資料夾。沒有舊檔時保留目前版面，載入成功後以此為復原起點。</summary>
    pub fn at(
        dir: impl AsRef<Path>,
        id: &str,
        board: &mut Board<K, Z, N>,
    ) -> Result<Self, BricksError>
    where
        K: ToString,
    {
        Self::with_keys(dir, id, board, |key| key.to_string())
    }

    /// <summary>用自訂轉換支援列舉等業務鍵。文字只在掛載時建立一次，顯示標題可以自由更名。</summary>
    pub fn with_keys(
        dir: impl AsRef<Path>,
        id: &str,
        board: &mut Board<K, Z, N>,
        mut encode: impl FnMut(K) -> String,
    ) -> Result<Self, BricksError> {
        let initial = board.layout();
        let keys = initial.map(|(key, _, _)| (key, encode(key)));
        for (i, (_, name)) in keys.iter().enumerate() {
            if name.trim().is_empty() || keys[..i].iter().any(|(_, other)| other == name) {
                return Err(BricksError::invalid("board.invalid_key"));
            }
        }
        let file = BoardFile::open(dir.as_ref(), id)?;
        let mut store = Self {
            file,
            keys,
            initial,
            saved: initial,
        };
        let layout = store.decode(&store.file)?;
        board.restore(layout)?;
        store.saved = board.layout();
        board.history.reset(store.saved);
        Ok(store)
    }

    /// <summary>只有完全相同的業務鍵集合可以重播。交由核心一次檢查重複鍵、欄號和置頂順序。</summary>
    fn decode(&self, file: &BoardFile) -> Result<[(K, usize, bool); N], BricksError> {
        let mut layout = self.initial;
        let Some(rows) = file.rows() else {
            return Ok(layout);
        };
        if rows.len() != N {
            return Err(BricksError::invalid("board.card_count"));
        }
        for (entry, (name, column, pinned)) in layout.iter_mut().zip(rows) {
            let (key, _) = self
                .keys
                .iter()
                .find(|(_, text)| text == name)
                .ok_or_else(|| BricksError::invalid("board.unknown_key"))?;
            *entry = (*key, *column, *pinned);
        }
        Ok(layout)
    }

    /// <summary>比較已提交的排列而非編輯次數。復原至已儲存位置時，不再顯示待儲存。</summary>
    pub fn changed(&self, board: &Board<K, Z, N>) -> bool {
        self.saved != board.layout()
    }

    /// <summary>明確儲存已放下的卡片。檔案已變更時保留本機排列及原有基準，以便使用者決定是否讀回。</summary>
    pub fn save(&mut self, board: &Board<K, Z, N>) -> Result<(), BricksError> {
        if board.moving().is_some() {
            return Err(BricksError::action_busy("board.moving"));
        }
        let rows = board.layout();
        let mut encoded = Vec::with_capacity(N);
        for (key, column, pinned) in rows {
            let (_, name) = self
                .keys
                .iter()
                .find(|(k, _)| *k == key)
                .ok_or_else(|| BricksError::invalid("board.unknown_key"))?;
            encoded.push((name.clone(), column, pinned));
        }
        self.file.save(&encoded)?;
        self.saved = rows;
        Ok(())
    }

    /// <summary>主動讀回的操作可復原。任何讀取或驗證失敗都不採用新檔案，也不改動使用者的版面。</summary>
    pub fn reload(&mut self, board: &mut Board<K, Z, N>) -> Result<bool, BricksError> {
        let next = self.file.reopen()?;
        let changed = board.restore(self.decode(&next)?)?;
        self.saved = board.layout();
        self.file = next;
        Ok(changed)
    }
}
