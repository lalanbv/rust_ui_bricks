//! 可搬移的多欄工作台。應用保留每張卡片的資料，版面只持有穩定鍵、標題與排序。
mod draw;
#[cfg(feature = "settings")]
mod store;
use crate::{
    behavior::{BlockKind, UndoRedoStack, ZoneLayoutEngine, ZoneSlot},
    skin::Palette,
    tokens::{BlockId, BricksError, LayoutRevision, ZoneId},
};
#[cfg(feature = "settings")]
pub use store::BoardStore;

#[derive(Clone, Copy)]
struct Lift<K> {
    key: K,
    pointer: bool,
    // 除去目前這張卡後，插入目標欄第幾個非置頂位置。
    target: Option<(usize, usize)>,
}

/// <summary>多欄版面。欄號從零開始，標題可重複，卡片鍵必須唯一。應在繪製回呼外建立並保留。</summary>
pub struct Board<K: Copy, const Z: usize, const N: usize> {
    zones: [ZoneId; Z],
    blocks: [BlockId; N],
    model: ZoneLayoutEngine<Z, N>,
    history: UndoRedoStack<[(K, usize, bool); N], 16>,
    labels: [String; Z],
    titles: [String; N],
    original: [(K, usize, bool); N],
    palettes: [Option<Palette>; Z],
    min_width: u16,
    lift: Option<Lift<K>>,
}

impl<K: Copy + Eq, const Z: usize, const N: usize> Board<K, Z, N> {
    /// <summary>傳入欄名和每張卡的業務鍵、標題與起始欄。顯示順序依欄號，同欄保留傳入順序。</summary>
    pub fn new(
        labels: [impl Into<String>; Z],
        cards: [(K, impl Into<String>, usize); N],
    ) -> Result<Self, BricksError> {
        if Z == 0 || N > u16::MAX as usize {
            return Err(BricksError::invalid("board.invalid_size"));
        }
        let mut model = ZoneLayoutEngine::new();
        let mut zones = [ZoneId::INVALID; Z];
        for zone in &mut zones {
            *zone = model.add_zone(ZoneSlot::Main, 1, (100 / Z).max(10) as u8, None)?;
        }
        let mut blocks = [BlockId::INVALID; N];
        for (i, (key, _, col)) in cards.iter().enumerate() {
            if cards[..i].iter().any(|(other, _, _)| other == key) {
                return Err(BricksError::invalid("board.duplicate_key"));
            }
            let zone = *zones
                .get(*col)
                .ok_or_else(|| BricksError::invalid("board.unknown_column"))?;
            blocks[i] = model.add_block(zone, BlockKind::ActionDeck, 1, 1, None, None)?;
        }
        let original = std::array::from_fn(|i| (cards[i].0, cards[i].2, false));
        let mut board = Self {
            zones,
            blocks,
            model,
            original,
            history: UndoRedoStack::new(original),
            labels: labels.map(Into::into),
            titles: cards.map(|(_, title, _)| title.into()),
            palettes: [None; Z],
            min_width: 270,
            lift: None,
        };
        board.reset();
        board.history.reset(board.layout());
        Ok(board)
    }

    /// <summary>縮窄時折行，不會改變欄號或儲存的順序。</summary>
    pub fn min_width(mut self, points: u16) -> Self {
        self.min_width = points.max(180);
        self
    }

    /// <summary>只在指定欄覆寫外觀，傳入 None 恢復繼承頁面主題。</summary>
    pub fn set_palette(
        &mut self,
        column: usize,
        palette: Option<Palette>,
    ) -> Result<(), BricksError> {
        let slot = self
            .palettes
            .get_mut(column)
            .ok_or_else(|| BricksError::invalid("board.unknown_column"))?;
        *slot = palette;
        Ok(())
    }

    /// <summary>回傳已提交的順序。每一筆依序是業務鍵、欄號和置頂狀態，不包含短暫的拖動預覽。</summary>
    pub fn layout(&self) -> [(K, usize, bool); N] {
        let mut rows = self.original;
        // 只有核心可更改排序，完整提交後的序號一定是 0..N 的排列。
        for (i, id) in self.blocks.iter().enumerate() {
            if let Some(b) = self.model.block(*id)
                && let Some(column) = self.zones.iter().position(|z| *z == b.zone)
            {
                rows[b.order as usize] = (self.original[i].0, column, b.pinned);
            }
        }
        rows
    }

    /// <summary>載入整份版面。每張卡須恰好出現一次。依欄分組並將置頂卡穩定排在前面，失敗時保留舊版面。</summary>
    pub fn restore(&mut self, mut rows: [(K, usize, bool); N]) -> Result<bool, BricksError> {
        rows.sort_by_key(|&(_, col, pinned)| (col, !pinned));
        let changed = self.apply(rows)?;
        if changed {
            self.history.push(rows, 0);
        }
        Ok(changed)
    }

    /// <summary>重播歷史時直接提交快照，避免把復原本身當成新編輯。</summary>
    fn apply(&mut self, rows: [(K, usize, bool); N]) -> Result<bool, BricksError> {
        let mut plan = [(BlockId::INVALID, ZoneId::INVALID, false); N];
        for (slot, (key, column, pinned)) in plan.iter_mut().zip(rows) {
            let i = self
                .index(key)
                .ok_or_else(|| BricksError::invalid("board.unknown_key"))?;
            let zone = *self
                .zones
                .get(column)
                .ok_or_else(|| BricksError::invalid("board.unknown_column"))?;
            *slot = (self.blocks[i], zone, pinned);
        }
        let changed = self.model.arrange_blocks(&plan)?;
        self.cancel();
        Ok(changed)
    }

    /// <summary>是否保留可復原的版面。包含目前版面在內最多保留十六份快照。</summary>
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// <summary>復原後有新操作時，會捨棄舊分支。</summary>
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// <summary>復原上一次版面調整，不回捲卡片內的業務資料。</summary>
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.history.undo() else {
            return false;
        };
        if let Ok(changed) = self.apply(previous) {
            return changed;
        }
        self.history.redo();
        false
    }

    /// <summary>重做上一次復原的版面調整。</summary>
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.history.redo() else {
            return false;
        };
        if let Ok(changed) = self.apply(next) {
            return changed;
        }
        self.history.undo();
        false
    }

    /// <summary>還原初始順序並解除置頂，保留業務資料及分區配色。</summary>
    pub fn reset(&mut self) -> bool {
        self.restore(self.original).unwrap_or(false)
    }

    /// <summary>僅在提交了不同版面時變更，外部可用來決定是否儲存。</summary>
    pub fn revision(&self) -> LayoutRevision {
        self.model.revision()
    }

    /// <summary>取消未放下的卡片。切換視窗頁面時可主動呼叫。</summary>
    pub fn cancel(&mut self) {
        self.lift = None;
    }

    /// <summary>目前被拿起的卡片鍵，拖離目標欄時仍保留至取消或放開。</summary>
    pub fn moving(&self) -> Option<K> {
        self.lift.map(|lift| lift.key)
    }

    /// <summary>置頂的卡片固定在原欄上方，解除後才可搬移。</summary>
    pub fn pin(&mut self, key: K, value: bool) -> Result<bool, BricksError> {
        let mut rows = self.layout();
        let row = rows
            .iter_mut()
            .find(|r| r.0 == key)
            .ok_or_else(|| BricksError::invalid("board.unknown_key"))?;
        row.2 = value;
        self.restore(rows)
    }

    /// <summary>搬至指定欄，位置以移除來源後的未置頂卡片計算。超出尾端時追加。</summary>
    pub fn move_to(&mut self, key: K, column: usize, position: usize) -> Result<bool, BricksError> {
        let mut rows = self.layout();
        let from = rows
            .iter()
            .position(|r| r.0 == key)
            .ok_or_else(|| BricksError::invalid("board.unknown_key"))?;
        if rows[from].2 {
            return Err(BricksError::invalid("board.pinned"));
        }
        rows[from..].rotate_left(1);
        let others = &rows[..rows.len() - 1];
        let start = others.partition_point(|&(_, col, pin)| col < column || (col == column && pin));
        let end = others.partition_point(|&(_, col, _)| col <= column);
        let to = start.saturating_add(position).min(end);
        rows[to..].rotate_right(1);
        rows[to] = (key, column, false);
        self.restore(rows)
    }

    /// <summary>業務鍵對應建立時的標題和識別，永遠不以顯示列號查詢。</summary>
    fn index(&self, key: K) -> Option<usize> {
        self.original.iter().position(|row| row.0 == key)
    }
}
