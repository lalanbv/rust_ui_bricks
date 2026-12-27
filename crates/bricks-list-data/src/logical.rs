//! 平面與大型資料共用按需取得的列語義。大型資料持有不可變鍵序和反查表的借用，不依賴目前掛載範圍。
use super::{
    ContentStatus, ListFocus, ListStore, RowEntry, SelectedKey, VirtualRange,
    compute_virtual_range, next_revision,
};
use bricks_tokens::BricksError;
use core::{fmt, hash::Hash};

impl<K: Copy + Ord + Hash> fmt::Debug for RowEntry<K> {
    /// <summary>只提供世代與資格。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RowEntry")
            .field("incarnation", &self.incarnation)
            .field("eligible", &self.eligible)
            .finish_non_exhaustive()
    }
}
impl<K: Copy + Ord + Hash> fmt::Debug for SelectedKey<K> {
    /// <summary>已選列鍵也要遮蔽。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SelectedKey")
            .field("incarnation", &self.incarnation)
            .finish_non_exhaustive()
    }
}
impl<K: Copy + Ord + Hash, const N: usize> fmt::Debug for ListStore<K, N> {
    /// <summary>只記錄數量與版本，避免順序、錨點、墓碑或動作資料輸出原始鍵。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ListStore")
            .field("rows", &self.row_len)
            .field("selected", &self.selected_len)
            .field("data", &self.collection_revision)
            .field("order", &self.order_revision)
            .field("selection", &self.selection_revision)
            .field("condition", &self.condition_revision)
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

/// <summary>語義位置從一開始。可見、選取、停用與焦點互不取代，與列安裝在哪一個圖形框架無關。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowSemantics {
    pub position: usize,
    pub total: usize,
    pub active: bool,
    pub focused: bool,
    pub selected: bool,
    pub disabled: bool,
    pub mixed: bool,
    pub incomplete: bool,
    pub loading: bool,
    pub error: bool,
}
impl<K: Copy + Ord + Hash, const N: usize> ListStore<K, N> {
    /// <summary>以已發布的全導覽順序計算位置。取得語義不引發選取、捲動或新查詢。</summary>
    pub fn row_semantics(&self, key: K) -> Option<RowSemantics> {
        if self.closed {
            return None;
        }
        let row = self.find_row(key)?;
        let state = self.query_state();
        Some(RowSemantics {
            position: self.order_index(key)? + 1,
            total: self.order_len,
            active: self.current_row == Some(key),
            focused: self.focus == ListFocus::Row(key),
            selected: self.is_selected(key),
            disabled: !row.eligible,
            mixed: false,
            incomplete: false,
            loading: state.loading.is_some(),
            error: matches!(state.content, ContentStatus::Failed | ContentStatus::Stale),
        })
    }
}

/// <summary>只有能對完整集合提供鍵盤與讀屏操作的宿主才能明確選用虛擬化。其他宿主提供有界分頁。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAccess {
    Paged { size: usize },
    Virtual { height: u32, overscan: usize },
}

/// <summary>實際工作集。分頁模式沒有虛擬占位，位置仍相對於完整集合。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowWindow {
    pub range: VirtualRange,
    pub revision: u64,
}

/// <summary>單次量測由原工作集簽發。測量結果僅供當前宿主定位，不能寫入不同視口或掛載。</summary>
#[derive(Debug)]
#[must_use]
pub struct RowMeasurement {
    owner: u64,
    revision: u64,
    index: usize,
    serial: u64,
}

/// <summary>一份不可變的邏輯資料快照。反查表由呼叫端預留，核取索引只需按選取配額配置。資料變更須重建並明確核對原選取。</summary>
pub struct LogicalRows<'a, K, const S: usize> {
    owner: u64,
    keys: &'a [K],
    lookup: &'a [usize],
    selected: [usize; S],
    count: usize,
    selection_revision: u64,
    focus: Option<usize>,
    access: RowAccess,
    window: RowWindow,
    offset: u32,
    height: u32,
    measure_serial: u64,
    pending: Option<u64>,
    measured: Option<(usize, u32)>,
}

impl<K, const S: usize> fmt::Debug for LogicalRows<'_, K, S> {
    /// <summary>不輸出已選或已聚焦的業務鍵。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LogicalRows")
            .field("total", &self.keys.len())
            .field("checked", &self.count)
            .field("window", &self.window)
            .finish_non_exhaustive()
    }
}

impl<'a, K: Copy + Ord, const S: usize> LogicalRows<'a, K, S> {
    /// <summary>冷建立反查索引並檢查重複鍵。高度超出可表達範圍時應改用分頁，避免最後一列不可達。</summary>
    pub fn new(
        keys: &'a [K],
        scratch: &'a mut [usize],
        access: RowAccess,
    ) -> Result<Self, BricksError> {
        match access {
            RowAccess::Paged { size: 0 } | RowAccess::Virtual { height: 0, .. } => {
                return Err(BricksError::invalid("list.page_size"));
            }
            RowAccess::Virtual { height, .. } if keys.len() > (u32::MAX / height) as usize => {
                return Err(BricksError::quota("list.virtual_height"));
            }
            _ => {}
        }
        let lookup = scratch
            .get_mut(..keys.len())
            .ok_or_else(|| BricksError::quota("list.index_capacity"))?;
        for (i, pos) in lookup.iter_mut().enumerate() {
            *pos = i;
        }
        lookup.sort_unstable_by_key(|&i| keys[i]);
        if lookup.windows(2).any(|w| keys[w[0]] == keys[w[1]]) {
            return Err(BricksError::invalid("list.duplicate_row_key"));
        }
        let owner = super::query::next_owner()?;
        let end = match access {
            RowAccess::Paged { size } => size.min(keys.len()),
            RowAccess::Virtual { .. } => 0,
        };
        Ok(Self {
            owner,
            keys,
            lookup,
            selected: [0; S],
            count: 0,
            selection_revision: 1,
            focus: None,
            access,
            window: RowWindow {
                revision: 1,
                range: VirtualRange {
                    start_index: 0,
                    end_index_exclusive: end,
                    top_spacer_px: 0,
                    bottom_spacer_px: 0,
                },
            },
            offset: 0,
            height: 0,
            measure_serial: 0,
            pending: None,
            measured: None,
        })
    }
    /// <summary>從已驗證的反查表尋找完整導覽位置，未掛載列同樣可被找到。</summary>
    fn position(&self, key: K) -> Result<usize, BricksError> {
        self.lookup
            .binary_search_by_key(&key, |&i| self.keys[i])
            .map(|pos| self.lookup[pos])
            .map_err(|_| BricksError::invalid("list.order_key_missing"))
    }
    /// <summary>完整導覽順序不因捲動或量測變更。</summary>
    pub fn keys(&self) -> &[K] {
        self.keys
    }
    /// <summary>取得目前視口。</summary>
    pub fn window(&self) -> RowWindow {
        self.window
    }
    /// <summary>只在核取集合改變時推進。</summary>
    pub fn selection_revision(&self) -> u64 {
        self.selection_revision
    }
    /// <summary>由上層已驗證的可選集合建立稀疏核取。禁用或尚未核對的資料應由一般列表的資格模型處理。</summary>
    pub fn set_checked(&mut self, key: K, checked: bool) -> Result<(), BricksError> {
        let index = self.position(key)?;
        match (self.selected[..self.count].binary_search(&index), checked) {
            (Ok(i), false) => {
                self.selection_revision = next_revision(self.selection_revision)?;
                self.selected.copy_within(i + 1..self.count, i);
                self.count -= 1;
            }
            (Err(i), true) => {
                if self.count == S {
                    return Err(BricksError::quota("list.max_selected"));
                }
                self.selection_revision = next_revision(self.selection_revision)?;
                self.selected.copy_within(i..self.count, i + 1);
                self.selected[i] = index;
                self.count += 1;
            }
            _ => {}
        }
        Ok(())
    }
    /// <summary>完整集合的任意位置均可按需取得語義。列的可操作性在建立前已由應用確認。</summary>
    pub fn at(&self, index: usize) -> Option<(K, RowSemantics)> {
        let key = *self.keys.get(index)?;
        Some((
            key,
            RowSemantics {
                position: index + 1,
                total: self.keys.len(),
                active: false,
                focused: self.focus == Some(index),
                selected: self.selected[..self.count].binary_search(&index).is_ok(),
                disabled: false,
                mixed: false,
                incomplete: false,
                loading: false,
                error: false,
            },
        ))
    }
    /// <summary>位置或視窗高度變更時只撤銷幾何與待回覆量測，保持選取、焦點和順序。</summary>
    fn move_window(
        &mut self,
        range: VirtualRange,
        offset: u32,
        height: u32,
    ) -> Result<RowWindow, BricksError> {
        if self.window.range != range || self.offset != offset || self.height != height {
            self.window = RowWindow {
                revision: next_revision(self.window.revision)?,
                range,
            };
            self.offset = offset;
            self.height = height;
            self.pending = None;
            self.measured = None;
        }
        Ok(self.window)
    }
    /// <summary>視口以像素計算，越界捲動夾回有效位置。分頁模式拒絕虛擬捲動。</summary>
    pub fn scroll(&mut self, offset: u32, viewport: u32) -> Result<RowWindow, BricksError> {
        let RowAccess::Virtual { height, overscan } = self.access else {
            return Err(BricksError::invalid("list.paged_only"));
        };
        let offset = offset.min((self.keys.len() as u32 * height).saturating_sub(viewport));
        let range = compute_virtual_range(self.keys.len(), height, offset, viewport, overscan);
        self.move_window(range, offset, viewport)
    }
    /// <summary>以穩定鍵導覽到未掛載列。分頁模式改到該頁，虛擬模式只做讓整列可見所需的最小移動。</summary>
    pub fn focus_key(&mut self, key: K) -> Result<RowWindow, BricksError> {
        let index = self.position(key)?;
        let window = match self.access {
            RowAccess::Paged { size } => {
                let start_index = index / size * size;
                self.move_window(
                    VirtualRange {
                        start_index,
                        end_index_exclusive: start_index.saturating_add(size).min(self.keys.len()),
                        top_spacer_px: 0,
                        bottom_spacer_px: 0,
                    },
                    0,
                    0,
                )?
            }
            RowAccess::Virtual { height, .. } => {
                if self.height == 0 {
                    return Err(BricksError::invalid("list.empty_viewport"));
                }
                let top = index as u32 * height;
                let min = (top + height).saturating_sub(self.height).min(top);
                self.scroll(self.offset.clamp(min, top), self.height)?
            }
        };
        self.focus = Some(index);
        Ok(window)
    }
    /// <summary>只預留一個在途量測槽。較新的量測或換頁撤回舊權限。</summary>
    pub fn measure(&mut self, index: usize) -> Result<RowMeasurement, BricksError> {
        let range = self.window.range;
        if !(range.start_index..range.end_index_exclusive).contains(&index) {
            return Err(BricksError::invalid("list.row_unmounted"));
        }
        self.measure_serial = next_revision(self.measure_serial)?;
        self.pending = Some(self.measure_serial);
        Ok(RowMeasurement {
            owner: self.owner,
            revision: self.window.revision,
            index,
            serial: self.measure_serial,
        })
    }
    /// <summary>讀取最近一次已核對的列位置及像素量測。</summary>
    pub fn measured(&self) -> Option<(usize, u32)> {
        self.measured
    }
    /// <summary>量測只寫入目前視窗的幾何快取，不會改寫固定列高契約。</summary>
    pub fn accept_measurement(&mut self, ticket: RowMeasurement, height: u32) -> bool {
        if self.owner != ticket.owner
            || self.window.revision != ticket.revision
            || self.pending != Some(ticket.serial)
        {
            return false;
        }
        self.pending = None;
        if height == 0 {
            return false;
        }
        self.measured = Some((ticket.index, height));
        true
    }
}
