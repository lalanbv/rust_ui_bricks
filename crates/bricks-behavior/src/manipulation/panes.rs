//! 多面板分割。配置和尺寸由應用掌握，只有拖曳的相鄰兩欄需要保留回復點。
use bricks_tokens::{BricksError, GeometryRevision, ResizeTicket, SizeLimits};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PaneKey(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SeparatorKey(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaneSpec {
    pub key: PaneKey,
    pub initial_px: u32,
    pub limits: SizeLimits,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Separator {
    pub key: SeparatorKey,
    pub thickness_px: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitMode {
    Immediate,
    Lazy,
}

/// <summary>與排列方向無關的兩側尺寸，負偏移表示縮小前側面板。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitPreview {
    pub before_px: u32,
    pub after_px: u32,
    pub offset_px: i64,
}

#[derive(Clone, Copy, Debug)]
struct Panel {
    key: PaneKey,
    separator: Option<SeparatorKey>,
    width: u32,
    saved: Option<u32>,
    min: u32,
    max: u32,
}
#[derive(Clone, Copy, Debug)]
struct Split {
    ticket: ResizeTicket,
    index: usize,
    initial: u32,
    total: u32,
    low: u32,
    high: u32,
    preview: SplitPreview,
}

/// <summary>固定面板數量，重排與重測沿用同鍵尺寸，不複製未完成手勢。</summary>
#[derive(Debug)]
pub struct PaneGroup<const N: usize> {
    revision: GeometryRevision,
    available: u32,
    panels: [Panel; N],
    mode: SplitMode,
    active: Option<Split>,
}
impl<const N: usize> PaneGroup<N> {
    /// <summary>把手由宿主量測。面板總可用空間扣除全部把手，各鍵必須唯一。</summary>
    pub fn new(
        revision: GeometryRevision,
        total: u32,
        panes: [PaneSpec; N],
        bars: &[Separator],
        mode: SplitMode,
    ) -> Result<Self, BricksError> {
        if !revision.is_valid() || N < 2 || bars.len() != N - 1 {
            return Err(BricksError::invalid("panes.geometry"));
        }
        let mut available = total;
        for (i, bar) in bars.iter().enumerate() {
            if bars[..i].iter().any(|b| b.key == bar.key) {
                return Err(BricksError::invalid("panes.duplicate_separator"));
            }
            available = available
                .checked_sub(bar.thickness_px)
                .ok_or_else(|| BricksError::invalid("panes.handles_exceed_space"))?;
        }
        let mut panels = panes.map(|p| Panel {
            key: p.key,
            separator: None,
            width: p.initial_px,
            saved: None,
            min: 0,
            max: 0,
        });
        for (i, p) in panes.iter().enumerate() {
            if panes[..i].iter().any(|other| other.key == p.key) {
                return Err(BricksError::invalid("panes.duplicate_key"));
            }
            let slot = &mut panels[i];
            slot.separator = bars.get(i).map(|s| s.key);
            (slot.min, slot.max) = p.limits.resolve(available)?;
        }
        let mut group = Self {
            revision,
            available,
            panels,
            mode,
            active: None,
        };
        group.fit(None);
        Ok(group)
    }

    /// <summary>先驗證一整組新幾何，再撤回舊預覽。失敗保持前一版本與操作可用。</summary>
    pub fn remeasure(
        &mut self,
        revision: GeometryRevision,
        total: u32,
        panes: [PaneSpec; N],
        bars: &[Separator],
    ) -> Result<(), BricksError> {
        if revision <= self.revision {
            return Err(BricksError::stale("panes.old_revision"));
        }
        let mut next = Self::new(revision, total, panes, bars, self.mode)?;
        self.rollback();
        for p in &mut next.panels {
            if let Some(old) = self.panels.iter().find(|old| old.key == p.key) {
                p.width = old.width;
                p.saved = old.saved;
            }
        }
        // 替換了唯一展開的面板時，新的面板已由初始尺寸展開。
        next.fit(None);
        *self = next;
        Ok(())
    }

    /// <summary>當最小尺寸總和無法放進容器，以累積比例取整，保證末尾無多出或遺失的像素。</summary>
    fn fit(&mut self, preferred: Option<usize>) {
        let min_sum: u128 = self
            .panels
            .iter()
            .filter(|p| p.saved.is_none())
            .map(|p| u128::from(p.min))
            .sum();
        if min_sum > u128::from(self.available) {
            let (mut sum, mut last) = (0u128, 0u32);
            for p in &mut self.panels {
                if p.saved.is_none() {
                    sum += u128::from(p.min);
                }
                let edge = (sum * u128::from(self.available) / min_sum) as u32;
                p.width = edge - last;
                last = edge;
            }
            return;
        }
        let mut remaining = i128::from(self.available);
        for p in &mut self.panels {
            p.width = if p.saved.is_some() {
                0
            } else {
                p.width.clamp(p.min, p.max)
            };
            remaining -= i128::from(p.width);
        }
        // 末側依序吸收差額，恢復中的欄最後才讓位。若所有最大值合計不足，尾部保留空白。
        for i in (0..N)
            .rev()
            .filter(|&i| Some(i) != preferred)
            .chain(preferred)
        {
            if remaining == 0 {
                break;
            }
            let p = &mut self.panels[i];
            if p.saved.is_some() {
                continue;
            }
            let old = i128::from(p.width);
            p.width = (old + remaining).clamp(i128::from(p.min), i128::from(p.max)) as u32;
            remaining += old - i128::from(p.width);
        }
    }

    /// <summary>以穩定鍵讀取當前排版寬度，延遲模式不讀代理值。</summary>
    pub fn width(&self, key: PaneKey) -> Option<u32> {
        self.panels.iter().find(|p| p.key == key).map(|p| p.width)
    }

    /// <summary>禁止收合最後一個展開面板。舊寬度只保存一次，恢復前重新套用當前限制。</summary>
    pub fn set_collapsed(&mut self, key: PaneKey, collapsed: bool) -> Result<bool, BricksError> {
        let i = self
            .panels
            .iter()
            .position(|p| p.key == key)
            .ok_or_else(|| BricksError::stale("panes.unknown"))?;
        if self.panels[i].saved.is_some() == collapsed {
            return Ok(false);
        }
        if collapsed && self.panels.iter().filter(|p| p.saved.is_none()).count() == 1 {
            return Err(BricksError::invalid("panes.last_open"));
        }
        self.rollback();
        let panel = &mut self.panels[i];
        if let Some(old) = panel.saved.take() {
            panel.width = old;
        } else {
            panel.saved = Some(panel.width);
        }
        self.fit(Some(i));
        Ok(true)
    }

    /// <summary>切換模式先還原當次即時預覽，必須重新按下才能繼續調整。</summary>
    pub fn set_mode(&mut self, mode: SplitMode) {
        if mode != self.mode {
            self.rollback();
            self.mode = mode;
        }
    }

    /// <summary>一次計算相鄰面板限制交集。空間不足以滿足最低寬度時不允許繼續壓縮。</summary>
    pub fn begin(
        &mut self,
        key: SeparatorKey,
        revision: GeometryRevision,
    ) -> Result<ResizeTicket, BricksError> {
        if self.revision != revision {
            return Err(BricksError::stale("panes.old_revision"));
        }
        if self.active.is_some() {
            return Err(BricksError::invalid("panes.busy"));
        }
        let index = self
            .panels
            .iter()
            .position(|p| p.separator == Some(key))
            .ok_or_else(|| BricksError::stale("panes.separator"))?;
        let (a, b) = (self.panels[index], self.panels[index + 1]);
        if a.saved.is_some() || b.saved.is_some() || a.width < a.min || b.width < b.min {
            return Err(BricksError::invalid("panes.unavailable"));
        }
        let total = a.width + b.width;
        let low = a.min.max(total.saturating_sub(b.max));
        let high = a.max.min(total - b.min);
        let ticket = ResizeTicket::issue()?;
        let preview = SplitPreview {
            before_px: a.width,
            after_px: b.width,
            offset_px: 0,
        };
        self.active = Some(Split {
            ticket,
            index,
            initial: a.width,
            total,
            low,
            high,
            preview,
        });
        Ok(ticket)
    }

    /// <summary>只改變兩側面板。使用累積偏移，來回移動越過限制後仍可精確復原。</summary>
    pub fn preview(
        &mut self,
        ticket: ResizeTicket,
        delta: i32,
    ) -> Result<SplitPreview, BricksError> {
        let s = self
            .active
            .as_mut()
            .filter(|s| s.ticket == ticket)
            .ok_or_else(|| BricksError::stale("panes.old_drag"))?;
        let width = (i64::from(s.initial) + i64::from(delta))
            .clamp(i64::from(s.low), i64::from(s.high)) as u32;
        s.preview = SplitPreview {
            before_px: width,
            after_px: s.total - width,
            offset_px: i64::from(width) - i64::from(s.initial),
        };
        if self.mode == SplitMode::Immediate {
            self.panels[s.index].width = width;
            self.panels[s.index + 1].width = s.total - width;
        }
        Ok(s.preview)
    }

    /// <summary>鍵盤和拖動共用同一套限制。取消時兩種模式均回復到開始值。</summary>
    pub fn finish(&mut self, ticket: ResizeTicket, accept: bool) -> Result<bool, BricksError> {
        let s = self
            .active
            .filter(|s| s.ticket == ticket)
            .ok_or_else(|| BricksError::stale("panes.old_drag"))?;
        if !accept {
            self.rollback();
            return Ok(false);
        }
        self.panels[s.index].width = s.preview.before_px;
        self.panels[s.index + 1].width = s.preview.after_px;
        self.active = None;
        Ok(s.preview.offset_px != 0)
    }

    /// <summary>僅還原此次操作實際涉及的兩側，沒有操作時不改資料。</summary>
    fn rollback(&mut self) {
        if let Some(s) = self.active.take() {
            self.panels[s.index].width = s.initial;
            self.panels[s.index + 1].width = s.total - s.initial;
        }
    }
}
