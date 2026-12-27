//! 0GC 有界環狀復原／重做事務堆疊（Undo/Redo Transaction History）。
//!
//! 適用於表單草稿編輯、分區版面工坊、可排序清單與任何 `Copy` 狀態快照：
//! - 固定容量環狀緩衝區，零堆積配置、滿載時自動覆蓋最舊歷史而不 panic。
//! - 支援同 `coalesce_key` 連續編輯合併（例如滑桿連續拖曳或連續輸入僅保留單一復原點）。
//! - 在復原後進行新編輯時，確定性截斷已分岔的重做未來分支。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HistoryEntry<T: Copy> {
    value: T,
    coalesce_key: u64,
}

/// <summary>固定容量零配置復原／重做狀態歷史引擎（`CAP >= 2`）。</summary>
#[derive(Clone, Debug)]
pub struct UndoRedoStack<T: Copy, const CAP: usize> {
    entries: [Option<HistoryEntry<T>>; CAP],
    /// 邏輯上最舊項位於 `head`，總有效長度 `len`（含可重做未來），目前游標偏移 `cursor`（0..len）。
    head: usize,
    len: usize,
    cursor: usize,
}

impl<T: Copy, const CAP: usize> UndoRedoStack<T, CAP> {
    pub const fn new(initial: T) -> Self {
        let mut entries = [None; CAP];
        let len = if CAP > 0 {
            entries[0] = Some(HistoryEntry {
                value: initial,
                coalesce_key: 0,
            });
            1
        } else {
            0
        };
        Self {
            entries,
            head: 0,
            len,
            cursor: 0,
        }
    }

    pub fn current(&self) -> Option<T> {
        if self.len == 0 || CAP == 0 {
            return None;
        }
        let phys = (self.head + self.cursor) % CAP;
        self.entries[phys].map(|e| e.value)
    }

    pub const fn can_undo(&self) -> bool {
        self.len > 0 && self.cursor > 0
    }

    pub const fn can_redo(&self) -> bool {
        self.len > 0 && self.cursor + 1 < self.len
    }

    pub const fn undo_depth(&self) -> usize {
        self.cursor
    }

    pub const fn redo_depth(&self) -> usize {
        if self.len == 0 {
            0
        } else {
            self.len - 1 - self.cursor
        }
    }

    /// 推入新狀態快照：
    /// - 若 `coalesce_key != 0` 且與當前筆 `coalesce_key` 相同，則原地合併覆寫（並截斷 redo 未來）；
    /// - 否則推入新歷史項，滿載時自動推進 `head` 淘汰最舊紀錄（0GC）。
    pub fn push(&mut self, value: T, coalesce_key: u64) {
        if CAP == 0 {
            return;
        }
        if self.len == 0 {
            self.head = 0;
            self.len = 1;
            self.cursor = 0;
            self.entries[0] = Some(HistoryEntry {
                value,
                coalesce_key,
            });
            return;
        }

        // 截斷 cursor 之後的重做未來分支
        self.len = self.cursor + 1;

        let cur_phys = (self.head + self.cursor) % CAP;
        if coalesce_key != 0
            && let Some(existing) = self.entries[cur_phys]
            && existing.coalesce_key == coalesce_key
            && self.cursor > 0
        {
            self.entries[cur_phys] = Some(HistoryEntry {
                value,
                coalesce_key,
            });
            return;
        }

        if self.len < CAP {
            let next_phys = (self.head + self.len) % CAP;
            self.entries[next_phys] = Some(HistoryEntry {
                value,
                coalesce_key,
            });
            self.len += 1;
            self.cursor = self.len - 1;
        } else {
            // 環狀滿載：淘汰最舊 head，覆寫為最新尾項
            self.entries[self.head] = Some(HistoryEntry {
                value,
                coalesce_key,
            });
            self.head = (self.head + 1) % CAP;
            self.cursor = CAP - 1;
        }
    }

    /// 復原一步，回傳復原後的狀態快照。
    pub fn undo(&mut self) -> Option<T> {
        if !self.can_undo() {
            return None;
        }
        self.cursor -= 1;
        self.current()
    }

    /// 重做一步，回傳重做後的狀態快照。
    pub fn redo(&mut self) -> Option<T> {
        if !self.can_redo() {
            return None;
        }
        self.cursor += 1;
        self.current()
    }

    /// 清空歷史並以指定狀態作為新的唯一基準點。
    pub fn reset(&mut self, baseline: T) {
        self.entries.fill(None);
        if CAP > 0 {
            self.head = 0;
            self.len = 1;
            self.cursor = 0;
            self.entries[0] = Some(HistoryEntry {
                value: baseline,
                coalesce_key: 0,
            });
        } else {
            self.head = 0;
            self.len = 0;
            self.cursor = 0;
        }
    }
}
