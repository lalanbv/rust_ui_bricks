//! 自定義分區（Zone）與自定義區塊（Block）零配置（0GC）線性生命週期佈局引擎。
//!
//! 特性與不變量：
//! - 固定容量內聯陣列，所有增刪、移動、跨區搬移、縮放、重排與查詢皆為 **0GC**。
//! - 每次結構變更嚴格遞增 `LayoutRevision`（不回繞，INV-01）。
//! - 每個分區與每個區塊皆可獨立繫結 `ScopeId`（實現同一視窗內跨分區／跨區塊混搭賽博／漫畫／極簡風格）。
//! - 移除分區時必須明確選擇「原子遷移子區塊至目標分區」或「連同子區塊一併移除」，杜絕任何孤兒區塊參照。

use bricks_tokens::{
    BlockId, BricksError, IdAllocator, ImageLayerSpec, LayoutRevision, ScopeId, ZoneId,
};

/// <summary>分區結構槽位語義。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ZoneSlot {
    Header,
    Sidebar,
    Main,
    Inspector,
    Footer,
    FloatingHud,
}

/// <summary>內建版面分區範本。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayoutPreset {
    /// 標準桌面工作台（頁首 + 側欄 + 主區 + 檢視器）。
    Workspace,
    /// 遊戲 HUD 戰鬥視圖（頂部狀態列 + 浮動雷達 HUD + 主畫布 + 底部技能列）。
    GameHud,
    /// 漫畫分鏡展開頁（頁首 + 雙主分鏡欄 + 頁尾）。
    MangaSpread,
    /// 便當盒儀表板（主區 12 欄網格）。
    BentoGrid,
    /// 創作者雙分割工坊（側邊工具欄 + 主畫布 + 右側屬性檢視器）。
    StudioSplit,
}

/// <summary>單一自定義分區紀錄（Copy，固定佈局）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneRecord {
    pub id: ZoneId,
    pub slot: ZoneSlot,
    /// 分區內部網格欄數（1..=12）。
    pub columns: u8,
    /// 分區相對寬度百分比（10..=100）。
    pub width_pct: u8,
    pub min_width_px: u16,
    pub max_width_px: u16,
    pub order: u16,
    pub visible: bool,
    pub collapsed: bool,
    /// 可選獨立主題作用域（讓此分區擁有獨立品牌／材質／背景）。
    pub style_scope: Option<ScopeId>,
}

/// <summary>自定義區塊類型目錄。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockKind {
    MetricKpi,
    HeroBanner,
    MediaFrame,
    HudStatus,
    ActionDeck,
    QuickForm,
    MiniChart,
    QuestLog,
    InventoryGrid,
    DialogueBox,
    ComicPanel,
    Leaderboard,
    NoticeCallout,
    CustomImage,
}

/// <summary>單一自定義區塊紀錄（Copy，固定佈局）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockRecord {
    pub id: BlockId,
    pub zone: ZoneId,
    pub kind: BlockKind,
    /// 橫跨欄數（1..=12）。
    pub col_span: u8,
    /// 縱跨列數（1..=6）。
    pub row_span: u8,
    pub order: u16,
    pub visible: bool,
    pub pinned: bool,
    /// 可選區塊級獨立主題作用域。
    pub style_scope: Option<ScopeId>,
    /// 可選自定義圖片圖層。
    pub image: Option<ImageLayerSpec>,
}

/// <summary>固定容量零堆積配置分區與區塊佈局引擎。</summary>
#[derive(Clone, Debug)]
pub struct ZoneLayoutEngine<const Z: usize, const B: usize> {
    zones: [Option<ZoneRecord>; Z],
    zone_count: usize,
    blocks: [Option<BlockRecord>; B],
    block_count: usize,
    next_zone_order: u16,
    next_block_order: u16,
    zone_ids: IdAllocator,
    block_ids: IdAllocator,
    rev_alloc: IdAllocator,
    revision: LayoutRevision,
}

impl<const Z: usize, const B: usize> Default for ZoneLayoutEngine<Z, B> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const Z: usize, const B: usize> ZoneLayoutEngine<Z, B> {
    pub const fn new() -> Self {
        Self {
            zones: [None; Z],
            zone_count: 0,
            blocks: [None; B],
            block_count: 0,
            next_zone_order: 0,
            next_block_order: 0,
            zone_ids: IdAllocator::new(),
            block_ids: IdAllocator::new(),
            rev_alloc: IdAllocator::starting_at(2, u64::MAX - 1),
            revision: match LayoutRevision::from_raw(1) {
                Some(r) => r,
                None => LayoutRevision::INVALID,
            },
        }
    }

    pub const fn revision(&self) -> LayoutRevision {
        self.revision
    }

    pub const fn zone_count(&self) -> usize {
        self.zone_count
    }

    pub const fn block_count(&self) -> usize {
        self.block_count
    }

    fn bump_revision(&mut self) -> Result<LayoutRevision, BricksError> {
        let raw = self.rev_alloc.next_raw()?;
        let rev = LayoutRevision::from_raw(raw)
            .ok_or_else(|| BricksError::quota("layout.revision_exhausted"))?;
        self.revision = rev;
        Ok(rev)
    }

    fn find_zone_idx(&self, id: ZoneId) -> Option<usize> {
        let mut i = 0;
        while i < Z {
            if matches!(self.zones[i], Some(z) if z.id == id) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    fn find_block_idx(&self, id: BlockId) -> Option<usize> {
        let mut i = 0;
        while i < B {
            if matches!(self.blocks[i], Some(b) if b.id == id) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    pub fn zone(&self, id: ZoneId) -> Option<ZoneRecord> {
        self.find_zone_idx(id).and_then(|i| self.zones[i])
    }

    pub fn block(&self, id: BlockId) -> Option<BlockRecord> {
        self.find_block_idx(id).and_then(|i| self.blocks[i])
    }

    /// 新增自定義分區。
    pub fn add_zone(
        &mut self,
        slot: ZoneSlot,
        columns: u8,
        width_pct: u8,
        style_scope: Option<ScopeId>,
    ) -> Result<ZoneId, BricksError> {
        if !(1..=12).contains(&columns) || !(10..=100).contains(&width_pct) {
            return Err(BricksError::format("zone.invalid_geometry"));
        }
        if style_scope.is_some_and(|sc| !sc.is_valid()) {
            return Err(BricksError::invalid("zone.invalid_scope"));
        }
        let free_slot = self
            .zones
            .iter()
            .position(Option::is_none)
            .ok_or_else(|| BricksError::quota("zone.capacity_full"))?;
        if self.rev_alloc.is_exhausted() {
            return Err(BricksError::quota("layout.revision_exhausted"));
        }
        let id = self.zone_ids.next_id::<ZoneId>()?;
        let order = self.next_zone_order;
        self.next_zone_order = self.next_zone_order.saturating_add(1);
        self.zones[free_slot] = Some(ZoneRecord {
            id,
            slot,
            columns,
            width_pct,
            min_width_px: 200,
            max_width_px: 1920,
            order,
            visible: true,
            collapsed: false,
            style_scope,
        });
        self.zone_count += 1;
        self.bump_revision()?;
        Ok(id)
    }

    /// 移除分區；若有指定 `migrate_blocks_to`，將原本屬於此分區的區塊原子遷移至目標分區並配發不碰撞新序號；
    /// 否則一併清理（若包含 `pinned` 置頂區塊，必須先遷移或解除置頂，防誤刪）。
    pub fn remove_zone(
        &mut self,
        id: ZoneId,
        migrate_blocks_to: Option<ZoneId>,
    ) -> Result<usize, BricksError> {
        let idx = self
            .find_zone_idx(id)
            .ok_or_else(|| BricksError::stale("zone.not_found"))?;
        if let Some(target) = migrate_blocks_to {
            if target == id || self.find_zone_idx(target).is_none() {
                return Err(BricksError::invalid("zone.invalid_migration_target"));
            }
        } else if self
            .blocks
            .iter()
            .flatten()
            .any(|b| b.zone == id && b.pinned)
        {
            return Err(BricksError::invalid("zone.contains_pinned_blocks"));
        }
        if self.rev_alloc.is_exhausted() {
            return Err(BricksError::quota("layout.revision_exhausted"));
        }
        self.zones[idx] = None;
        self.zone_count -= 1;

        let mut affected = 0usize;
        for slot in &mut self.blocks {
            if let Some(mut blk) = slot.filter(|blk| blk.zone == id) {
                affected += 1;
                if let Some(target) = migrate_blocks_to {
                    blk.zone = target;
                    blk.order = self.next_block_order;
                    self.next_block_order = self.next_block_order.saturating_add(1);
                    *slot = Some(blk);
                } else {
                    *slot = None;
                    self.block_count -= 1;
                }
            }
        }
        self.bump_revision()?;
        Ok(affected)
    }

    /// 切換分區可見性。
    pub fn set_zone_visible(&mut self, id: ZoneId, visible: bool) -> Result<(), BricksError> {
        let idx = self
            .find_zone_idx(id)
            .ok_or_else(|| BricksError::stale("zone.not_found"))?;
        if let Some(z) = self.zones[idx].as_mut() {
            z.visible = visible;
        }
        self.bump_revision()?;
        Ok(())
    }

    /// 切換分區收合狀態。
    pub fn set_zone_collapsed(&mut self, id: ZoneId, collapsed: bool) -> Result<(), BricksError> {
        let idx = self
            .find_zone_idx(id)
            .ok_or_else(|| BricksError::stale("zone.not_found"))?;
        if let Some(z) = self.zones[idx].as_mut() {
            z.collapsed = collapsed;
        }
        self.bump_revision()?;
        Ok(())
    }

    /// 調整分區寬度百分比（嚴格驗證 10..=100）與網格欄數（1..=12）。
    pub fn resize_zone(
        &mut self,
        id: ZoneId,
        columns: u8,
        width_pct: u8,
    ) -> Result<(), BricksError> {
        if !(1..=12).contains(&columns) || !(10..=100).contains(&width_pct) {
            return Err(BricksError::format("zone.invalid_geometry"));
        }
        if self.rev_alloc.is_exhausted() {
            return Err(BricksError::quota("layout.revision_exhausted"));
        }
        let idx = self
            .find_zone_idx(id)
            .ok_or_else(|| BricksError::stale("zone.not_found"))?;
        if let Some(z) = self.zones[idx].as_mut() {
            z.columns = columns;
            z.width_pct = width_pct;
        }
        self.bump_revision()?;
        Ok(())
    }

    /// 為分區指派獨立主題作用域。
    pub fn set_zone_scope(
        &mut self,
        id: ZoneId,
        scope: Option<ScopeId>,
    ) -> Result<(), BricksError> {
        if scope.is_some_and(|sc| !sc.is_valid()) {
            return Err(BricksError::invalid("zone.invalid_scope"));
        }
        let idx = self
            .find_zone_idx(id)
            .ok_or_else(|| BricksError::stale("zone.not_found"))?;
        if let Some(z) = self.zones[idx].as_mut() {
            z.style_scope = scope;
        }
        self.bump_revision()?;
        Ok(())
    }

    /// 交換兩個分區的排序位置。
    pub fn swap_zone_order(&mut self, a: ZoneId, b: ZoneId) -> Result<(), BricksError> {
        let ia = self
            .find_zone_idx(a)
            .ok_or_else(|| BricksError::stale("zone.not_found"))?;
        let ib = self
            .find_zone_idx(b)
            .ok_or_else(|| BricksError::stale("zone.not_found"))?;
        if ia == ib {
            return Ok(());
        }
        let oa = self.zones[ia].map_or(0, |z| z.order);
        let ob = self.zones[ib].map_or(0, |z| z.order);
        if let Some(za) = self.zones[ia].as_mut() {
            za.order = ob;
        }
        if let Some(zb) = self.zones[ib].as_mut() {
            zb.order = oa;
        }
        self.bump_revision()?;
        Ok(())
    }

    /// 新增自定義區塊至指定分區。
    pub fn add_block(
        &mut self,
        zone: ZoneId,
        kind: BlockKind,
        col_span: u8,
        row_span: u8,
        style_scope: Option<ScopeId>,
        image: Option<ImageLayerSpec>,
    ) -> Result<BlockId, BricksError> {
        if self.find_zone_idx(zone).is_none() {
            return Err(BricksError::stale("zone.not_found"));
        }
        if !(1..=12).contains(&col_span) || !(1..=6).contains(&row_span) {
            return Err(BricksError::format("block.invalid_span"));
        }
        if style_scope.is_some_and(|sc| !sc.is_valid()) {
            return Err(BricksError::invalid("block.invalid_scope"));
        }
        if let Some(img) = image {
            img.validate()?;
        }
        let free_slot = self
            .blocks
            .iter()
            .position(Option::is_none)
            .ok_or_else(|| BricksError::quota("block.capacity_full"))?;
        if self.rev_alloc.is_exhausted() {
            return Err(BricksError::quota("layout.revision_exhausted"));
        }
        let id = self.block_ids.next_id::<BlockId>()?;
        let order = self.next_block_order;
        self.next_block_order = self.next_block_order.saturating_add(1);
        self.blocks[free_slot] = Some(BlockRecord {
            id,
            zone,
            kind,
            col_span,
            row_span,
            order,
            visible: true,
            pinned: false,
            style_scope,
            image,
        });
        self.block_count += 1;
        self.bump_revision()?;
        Ok(id)
    }

    /// 移除指定區塊（固定置頂區塊須先解除置頂，防誤刪）。
    pub fn remove_block(&mut self, id: BlockId) -> Result<(), BricksError> {
        let idx = self
            .find_block_idx(id)
            .ok_or_else(|| BricksError::stale("block.not_found"))?;
        if self.blocks[idx].is_some_and(|b| b.pinned) {
            return Err(BricksError::invalid("block.pinned_cannot_remove"));
        }
        if self.rev_alloc.is_exhausted() {
            return Err(BricksError::quota("layout.revision_exhausted"));
        }
        self.blocks[idx] = None;
        self.block_count -= 1;
        self.bump_revision()?;
        Ok(())
    }

    /// 跨分區搬移區塊（配發單調遞增不碰撞新序號）。
    pub fn move_block_to_zone(
        &mut self,
        id: BlockId,
        target_zone: ZoneId,
    ) -> Result<(), BricksError> {
        if self.find_zone_idx(target_zone).is_none() {
            return Err(BricksError::stale("zone.not_found"));
        }
        let idx = self
            .find_block_idx(id)
            .ok_or_else(|| BricksError::stale("block.not_found"))?;
        if self.rev_alloc.is_exhausted() {
            return Err(BricksError::quota("layout.revision_exhausted"));
        }
        let next_order = self.next_block_order;
        self.next_block_order = self.next_block_order.saturating_add(1);
        if let Some(blk) = self.blocks[idx].as_mut() {
            blk.zone = target_zone;
            blk.order = next_order;
        }
        self.bump_revision()?;
        Ok(())
    }

    /// <summary>以一個版本提交所有區塊的分區、順序和置頂狀態，保留識別、尺寸和外觀。清單須包含隱藏的區塊。</summary>
    pub fn arrange_blocks(
        &mut self,
        entries: &[(BlockId, ZoneId, bool)],
    ) -> Result<bool, BricksError> {
        if entries.len() != self.block_count {
            return Err(BricksError::invalid("layout.incomplete_order"));
        }
        let next = u16::try_from(entries.len())
            .map_err(|_| BricksError::quota("layout.order_exhausted"))?;
        // 先把業務順序轉為內部槽位。任何重複、過期識別或版本耗盡都不能留下半次移動。
        let mut pending = [None; B];
        let mut changed = false;
        for (position, &(id, zone, pinned)) in entries.iter().enumerate() {
            if self.find_zone_idx(zone).is_none() {
                return Err(BricksError::stale("zone.not_found"));
            }
            let idx = self
                .find_block_idx(id)
                .ok_or_else(|| BricksError::stale("block.not_found"))?;
            if pending[idx].is_some() {
                return Err(BricksError::invalid("layout.duplicate_block_id"));
            }
            let order = position as u16;
            pending[idx] = Some((zone, order, pinned));
            changed |= self.blocks[idx]
                .is_some_and(|b| (b.zone, b.order, b.pinned) != (zone, order, pinned));
        }
        if !changed {
            return Ok(false);
        }
        self.bump_revision()?;
        for (slot, update) in self.blocks.iter_mut().zip(pending) {
            if let (Some(block), Some((zone, order, pinned))) = (slot, update) {
                block.zone = zone;
                block.order = order;
                block.pinned = pinned;
            }
        }
        self.next_block_order = next;
        Ok(true)
    }

    /// 調整區塊跨欄／跨列尺寸。
    pub fn resize_block_span(
        &mut self,
        id: BlockId,
        col_span: u8,
        row_span: u8,
    ) -> Result<(), BricksError> {
        if !(1..=12).contains(&col_span) || !(1..=6).contains(&row_span) {
            return Err(BricksError::format("block.invalid_span"));
        }
        let idx = self
            .find_block_idx(id)
            .ok_or_else(|| BricksError::stale("block.not_found"))?;
        if let Some(blk) = self.blocks[idx].as_mut() {
            blk.col_span = col_span;
            blk.row_span = row_span;
        }
        self.bump_revision()?;
        Ok(())
    }

    /// 更新區塊獨立主題作用域。
    pub fn set_block_scope(
        &mut self,
        id: BlockId,
        scope: Option<ScopeId>,
    ) -> Result<(), BricksError> {
        if scope.is_some_and(|sc| !sc.is_valid()) {
            return Err(BricksError::invalid("block.invalid_scope"));
        }
        let idx = self
            .find_block_idx(id)
            .ok_or_else(|| BricksError::stale("block.not_found"))?;
        if let Some(blk) = self.blocks[idx].as_mut() {
            blk.style_scope = scope;
        }
        self.bump_revision()?;
        Ok(())
    }

    /// 更新區塊自定義圖片圖層。
    pub fn set_block_image(
        &mut self,
        id: BlockId,
        image: Option<ImageLayerSpec>,
    ) -> Result<(), BricksError> {
        if let Some(img) = image {
            img.validate()?;
        }
        let idx = self
            .find_block_idx(id)
            .ok_or_else(|| BricksError::stale("block.not_found"))?;
        if let Some(blk) = self.blocks[idx].as_mut() {
            blk.image = image;
        }
        self.bump_revision()?;
        Ok(())
    }

    /// 切換區塊置頂保護狀態。
    pub fn set_block_pinned(&mut self, id: BlockId, pinned: bool) -> Result<(), BricksError> {
        let idx = self
            .find_block_idx(id)
            .ok_or_else(|| BricksError::stale("block.not_found"))?;
        if let Some(blk) = self.blocks[idx].as_mut() {
            blk.pinned = pinned;
        }
        self.bump_revision()?;
        Ok(())
    }

    /// 切換區塊可見性。
    pub fn set_block_visible(&mut self, id: BlockId, visible: bool) -> Result<(), BricksError> {
        let idx = self
            .find_block_idx(id)
            .ok_or_else(|| BricksError::stale("block.not_found"))?;
        if let Some(blk) = self.blocks[idx].as_mut() {
            blk.visible = visible;
        }
        self.bump_revision()?;
        Ok(())
    }

    /// 計算指定分區內的區塊數（0GC）。
    pub fn count_blocks_in_zone(&self, zone: ZoneId) -> usize {
        let mut n = 0usize;
        for blk in self.blocks.iter().flatten() {
            if blk.zone == zone {
                n += 1;
            }
        }
        n
    }

    /// 零堆積查詢：維護 Top-K 有序寫入（依 `order` 遞增），絕不因緩衝滿而遺漏後方低序號區塊。
    pub fn query_zone_blocks(&self, zone: ZoneId, out: &mut [BlockRecord]) -> usize {
        let cap = out.len();
        if cap == 0 {
            return 0;
        }
        let mut count = 0usize;
        for blk in self.blocks.iter().flatten() {
            if blk.zone != zone || !blk.visible {
                continue;
            }
            if count < cap {
                let mut pos = count;
                while pos > 0 && out[pos - 1].order > blk.order {
                    out[pos] = out[pos - 1];
                    pos -= 1;
                }
                out[pos] = *blk;
                count += 1;
            } else if blk.order < out[cap - 1].order {
                let mut pos = cap - 1;
                while pos > 0 && out[pos - 1].order > blk.order {
                    out[pos] = out[pos - 1];
                    pos -= 1;
                }
                out[pos] = *blk;
            }
        }
        count
    }

    /// 套用內建版面分區範本：先原子檢驗容量與 ID 配額再清空重建，失敗不破壞既有拓撲（INV-10）。
    pub fn apply_preset(&mut self, preset: LayoutPreset) -> Result<usize, BricksError> {
        let (need_z, need_b) = match preset {
            LayoutPreset::Workspace => (4usize, 2usize),
            LayoutPreset::GameHud => (4, 4),
            LayoutPreset::MangaSpread => (3, 2),
            LayoutPreset::BentoGrid => (1, 3),
            LayoutPreset::StudioSplit => (3, 3),
        };
        if need_z > Z {
            return Err(BricksError::quota("zone.capacity_full"));
        }
        if need_b > B {
            return Err(BricksError::quota("block.capacity_full"));
        }
        if self.zone_ids.remaining() < need_z as u64 {
            return Err(BricksError::quota("zone.id_exhausted"));
        }
        if self.block_ids.remaining() < need_b as u64 {
            return Err(BricksError::quota("block.id_exhausted"));
        }
        if self.rev_alloc.remaining() < (need_z + need_b) as u64 {
            return Err(BricksError::quota("layout.revision_exhausted"));
        }
        self.zones.fill(None);
        self.zone_count = 0;
        self.blocks.fill(None);
        self.block_count = 0;

        let created = match preset {
            LayoutPreset::Workspace => {
                let _ = self.add_zone(ZoneSlot::Header, 12, 100, None)?;
                let _ = self.add_zone(ZoneSlot::Sidebar, 1, 24, None)?;
                let main = self.add_zone(ZoneSlot::Main, 3, 56, None)?;
                let _ = self.add_zone(ZoneSlot::Inspector, 1, 20, None)?;
                let _ = self.add_block(main, BlockKind::MetricKpi, 1, 1, None, None)?;
                let _ = self.add_block(main, BlockKind::QuickForm, 2, 1, None, None)?;
                4
            }
            LayoutPreset::GameHud => {
                let top = self.add_zone(ZoneSlot::Header, 3, 100, None)?;
                let hud = self.add_zone(ZoneSlot::FloatingHud, 2, 30, None)?;
                let main = self.add_zone(ZoneSlot::Main, 2, 70, None)?;
                let foot = self.add_zone(ZoneSlot::Footer, 1, 100, None)?;
                let _ = self.add_block(top, BlockKind::HudStatus, 2, 1, None, None)?;
                let _ = self.add_block(hud, BlockKind::QuestLog, 2, 1, None, None)?;
                let _ = self.add_block(main, BlockKind::DialogueBox, 2, 1, None, None)?;
                let _ = self.add_block(foot, BlockKind::InventoryGrid, 1, 1, None, None)?;
                4
            }
            LayoutPreset::MangaSpread => {
                let _ = self.add_zone(ZoneSlot::Header, 1, 100, None)?;
                let main = self.add_zone(ZoneSlot::Main, 2, 100, None)?;
                let _ = self.add_zone(ZoneSlot::Footer, 1, 100, None)?;
                let _ = self.add_block(main, BlockKind::ComicPanel, 1, 2, None, None)?;
                let _ = self.add_block(main, BlockKind::ComicPanel, 1, 1, None, None)?;
                3
            }
            LayoutPreset::BentoGrid => {
                let main = self.add_zone(ZoneSlot::Main, 4, 100, None)?;
                let _ = self.add_block(main, BlockKind::HeroBanner, 2, 1, None, None)?;
                let _ = self.add_block(main, BlockKind::MetricKpi, 1, 1, None, None)?;
                let _ = self.add_block(main, BlockKind::CustomImage, 1, 1, None, None)?;
                1
            }
            LayoutPreset::StudioSplit => {
                let side = self.add_zone(ZoneSlot::Sidebar, 1, 28, None)?;
                let main = self.add_zone(ZoneSlot::Main, 2, 48, None)?;
                let insp = self.add_zone(ZoneSlot::Inspector, 1, 24, None)?;
                let _ = self.add_block(side, BlockKind::ActionDeck, 1, 1, None, None)?;
                let _ = self.add_block(main, BlockKind::MediaFrame, 2, 1, None, None)?;
                let _ = self.add_block(insp, BlockKind::NoticeCallout, 1, 1, None, None)?;
                3
            }
        };
        Ok(created)
    }

    /// 驗證分區與區塊完整拓撲不變量（零孤兒參照、無重複 ID、合法幾何）。
    pub fn verify_integrity(&self) -> Result<(), BricksError> {
        let mut actual_zones = 0usize;
        for (i, z_opt) in self.zones.iter().enumerate() {
            if let Some(z) = z_opt {
                actual_zones += 1;
                if !z.id.is_valid()
                    || !(1..=12).contains(&z.columns)
                    || !(10..=100).contains(&z.width_pct)
                {
                    return Err(BricksError::invalid("layout.corrupt_zone"));
                }
                for other in self.zones[..i].iter().flatten() {
                    if other.id == z.id {
                        return Err(BricksError::invalid("layout.duplicate_zone_id"));
                    }
                }
            }
        }
        if actual_zones != self.zone_count {
            return Err(BricksError::invalid("layout.zone_count_mismatch"));
        }

        let mut actual_blocks = 0usize;
        for (i, b_opt) in self.blocks.iter().enumerate() {
            if let Some(b) = b_opt {
                actual_blocks += 1;
                if !b.id.is_valid()
                    || !(1..=12).contains(&b.col_span)
                    || !(1..=6).contains(&b.row_span)
                {
                    return Err(BricksError::invalid("layout.corrupt_block"));
                }
                if self.find_zone_idx(b.zone).is_none() {
                    return Err(BricksError::invalid("layout.orphan_block"));
                }
                if let Some(img) = b.image {
                    img.validate()?;
                }
                for other in self.blocks[..i].iter().flatten() {
                    if other.id == b.id {
                        return Err(BricksError::invalid("layout.duplicate_block_id"));
                    }
                }
            }
        }
        if actual_blocks != self.block_count {
            return Err(BricksError::invalid("layout.block_count_mismatch"));
        }
        Ok(())
    }
}
