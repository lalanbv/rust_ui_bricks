//! 葉欄代理線。只在放開並接受後更新正式欄寬和凍結偏移。
use super::{BricksError, ColumnDef, ColumnLayoutEngine, ColumnPin};
use bricks_tokens::{ManipulationId, ResizeTicket, SizeLimits};

/// <summary>與資料表的欄位識別共用數值，欄位重排後仍用同一鍵。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ColumnKey(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeMode {
    ShiftNeighbour,
    GrowTotal,
    FixedNeighbour,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockedColumn {
    Skip,
    Block,
}

/// <summary>自動選擇時只有已溢出的表格可單獨增減總寬。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResizePolicy {
    pub mode: ResizeMode,
    pub locked: LockedColumn,
    pub min_px: u32,
}

/// <summary>代理線相對按下邊界的位移。與欄寬方向分開，右側固定時正負相反。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResizePreview {
    pub offset_px: i64,
    pub width_px: u32,
    pub min_px: u32,
    pub max_px: u32,
}

/// <summary>交付純值，宿主不需要保留指標事件或視窗引用。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnResized {
    pub key: ColumnKey,
    pub manipulation: ManipulationId,
    pub old_px: u32,
    pub new_px: u32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Session {
    ticket: ResizeTicket,
    index: usize,
    neighbour: Option<usize>,
    preview: ResizePreview,
    submitted: bool,
}

impl ColumnDef {
    /// <summary>以表格當前可用寬度解出單位。容器改變時由應用重建新量測，舊票隨舊表失效。</summary>
    pub fn sized(
        key: ColumnKey,
        width_px: u32,
        limits: SizeLimits,
        available: u32,
        pin: ColumnPin,
        resizable: bool,
    ) -> Result<Self, BricksError> {
        let (min, max) = limits.resolve(available)?;
        let min = min.max(1);
        let max = max.max(min);
        Ok(Self {
            id: key.0,
            width_px: width_px.clamp(min, max),
            min_width_px: min,
            max_width_px: max,
            pin,
            resizable,
        })
    }
    /// <summary>只有葉子欄位在有效邊界八點內可命中。右側凍結欄改測左邊界。</summary>
    pub fn resize_hit(self, leaf: bool, local_x: i64) -> bool {
        let edge = if self.pin == ColumnPin::Right {
            0
        } else {
            i64::from(self.width_px)
        };
        leaf && self.resizable && self.width_px > 12 && local_x.abs_diff(edge) <= 8
    }
}

/// <summary>以兩欄總和反推相鄰欄的上下界。先檢查交集，避免不可行輸入使裁切發生錯誤。</summary>
pub(super) fn bounds(
    current: ColumnDef,
    neighbour: Option<ColumnDef>,
    minimum: u32,
) -> Result<(u32, u32), BricksError> {
    let mut lo = i64::from(current.min_width_px.max(minimum));
    let mut hi = i64::from(current.max_width_px);
    if let Some(other) = neighbour {
        let total = i64::from(current.width_px) + i64::from(other.width_px);
        lo = lo.max(total - i64::from(other.max_width_px));
        hi = hi.min(total - i64::from(other.min_width_px.max(minimum)));
    }
    if lo > hi || !(lo..=hi).contains(&i64::from(current.width_px)) {
        return Err(BricksError::invalid("columns.incompatible_minimum"));
    }
    Ok((lo as u32, hi as u32))
}

impl<const N: usize> ColumnLayoutEngine<N> {
    /// <summary>正式欄寬的完整總和。即使個別欄寬已達 u32 上限，仍能判定溢出。</summary>
    pub fn content_width(&self) -> u64 {
        self.cols[..self.len]
            .iter()
            .map(|col| u64::from(col.width_px))
            .sum()
    }

    /// <summary>溢出決定此次拖曳的補償模式，移動中不因代理線位置而更換。</summary>
    pub fn resize_policy(&self, available: u32, min_px: u32) -> ResizePolicy {
        ResizePolicy {
            min_px,
            locked: LockedColumn::Block,
            mode: if self.content_width() > u64::from(available) {
                ResizeMode::GrowTotal
            } else {
                ResizeMode::ShiftNeighbour
            },
        }
    }

    /// <summary>以欄鍵找一次來源與相鄰欄。固定相鄰模式永遠不可越過鎖定欄。</summary>
    pub fn begin_resize(
        &mut self,
        key: ColumnKey,
        policy: ResizePolicy,
    ) -> Result<ResizeTicket, BricksError> {
        if self.resizing.is_some() {
            return Err(BricksError::invalid("columns.resize_busy"));
        }
        let index = self.cols[..self.len]
            .iter()
            .position(|c| c.id == key.0)
            .ok_or_else(|| BricksError::stale("columns.unknown_id"))?;
        let current = self.cols[index];
        if !current.resizable {
            return Err(BricksError::invalid("columns.locked"));
        }
        let mut neighbour = None;
        if policy.mode != ResizeMode::GrowTotal {
            let direction = if current.pin == ColumnPin::Right {
                -1
            } else {
                1
            };
            let mut i = index;
            while let Some(next) = i.checked_add_signed(direction).filter(|n| *n < self.len) {
                if self.cols[next].resizable {
                    neighbour = Some(next);
                    break;
                }
                if policy.locked == LockedColumn::Block || policy.mode == ResizeMode::FixedNeighbour
                {
                    break;
                }
                i = next;
            }
            if neighbour.is_none() {
                return Err(BricksError::invalid("columns.no_neighbour"));
            }
        }
        let (min_px, max_px) = bounds(current, neighbour.map(|i| self.cols[i]), policy.min_px)?;
        let ticket = ResizeTicket::issue()?;
        self.resizing = Some(Session {
            ticket,
            index,
            neighbour,
            submitted: false,
            preview: ResizePreview {
                offset_px: 0,
                width_px: current.width_px,
                min_px,
                max_px,
            },
        });
        Ok(ticket)
    }

    /// <summary>以按下時的累計位移計算代理線，每次只讀固定兩欄，不寫正式資料。</summary>
    pub fn preview_resize(
        &mut self,
        ticket: ResizeTicket,
        delta_px: i32,
    ) -> Result<ResizePreview, BricksError> {
        let active = self
            .resizing
            .as_mut()
            .filter(|s| s.ticket == ticket && !s.submitted)
            .ok_or_else(|| BricksError::stale("columns.stale_resize"))?;
        let current = self.cols[active.index];
        let sign = if current.pin == ColumnPin::Right {
            -1
        } else {
            1
        };
        let preview = &mut active.preview;
        let old = i64::from(current.width_px);
        let new = (old + sign * i64::from(delta_px))
            .clamp(i64::from(preview.min_px), i64::from(preview.max_px));
        preview.width_px = new as u32;
        preview.offset_px = sign * (new - old);
        Ok(*preview)
    }

    /// <summary>放開撤除代理線，正式欄寬不變。無位移直接結案，不等待外部確認。</summary>
    pub fn propose_resize(
        &mut self,
        ticket: ResizeTicket,
    ) -> Result<Option<ColumnResized>, BricksError> {
        let active = self
            .resizing
            .as_mut()
            .filter(|s| s.ticket == ticket && !s.submitted)
            .ok_or_else(|| BricksError::stale("columns.stale_resize"))?;
        let col = self.cols[active.index];
        if active.preview.width_px == col.width_px {
            self.resizing = None;
            return Ok(None);
        }
        active.submitted = true;
        Ok(Some(ColumnResized {
            key: ColumnKey(col.id),
            manipulation: ticket.manipulation(),
            old_px: col.width_px,
            new_px: active.preview.width_px,
        }))
    }

    /// <summary>單次確認只採用內部保存的值，不讓外部修改回呼內容繞過約束。</summary>
    pub fn resolve_resize(
        &mut self,
        ticket: ResizeTicket,
        accept: bool,
    ) -> Result<(), BricksError> {
        let active = self
            .resizing
            .filter(|s| s.ticket == ticket && s.submitted)
            .ok_or_else(|| BricksError::stale("columns.stale_proposal"))?;
        self.resizing = None;
        if accept {
            self.publish_width(active.index, active.neighbour, active.preview.width_px)?;
        }
        Ok(())
    }

    /// <summary>同步使用者沿用相同的提議與確認規則。</summary>
    pub fn finish_resize(
        &mut self,
        ticket: ResizeTicket,
    ) -> Result<Option<ColumnResized>, BricksError> {
        let event = self.propose_resize(ticket)?;
        if event.is_some() {
            self.resolve_resize(ticket, true)?;
        }
        Ok(event)
    }

    /// <summary>已取消的操作不能影響新的拖曳，等候期間也可安全退出。</summary>
    pub fn cancel_resize(&mut self, ticket: ResizeTicket) -> bool {
        if self.resizing.is_some_and(|s| s.ticket == ticket) {
            self.resizing = None;
            true
        } else {
            false
        }
    }

    /// <summary>所有失敗點均在寫入之前，兩欄只推進一次幾何版次。</summary>
    pub(super) fn publish_width(
        &mut self,
        index: usize,
        neighbour: Option<usize>,
        width: u32,
    ) -> Result<(), BricksError> {
        let previous = self.cols[index].width_px;
        if width == previous {
            return Ok(());
        }
        let revision = crate::next_revision(self.geometry_revision)?;
        if let Some(i) = neighbour {
            let amount = i64::from(self.cols[i].width_px) + i64::from(previous) - i64::from(width);
            self.cols[i].width_px =
                u32::try_from(amount).map_err(|_| BricksError::invalid("columns.width"))?;
        }
        self.cols[index].width_px = width;
        self.geometry_revision = revision;
        self.resizing = None;
        Ok(())
    }
}
