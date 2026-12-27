//! 導覽與回饋元件 0GC 狀態機群組（Tabs、Accordion、Menu 漫遊與前置輸入搜尋、Toast 佇列）。
//!
//! 整合 AntD / Element Plus / Naive UI / Arco / TDesign / Vuetify / MUI / shadcn 的
//! WAI-ARIA APG 鍵盤互動、RTL 鏡射、停用跳過、可關閉分頁焦點轉移與懸停暫停通知契約。

#[cfg(any(feature = "tabs", feature = "accordion", feature = "toast"))]
use bricks_tokens::BricksError;
#[cfg(feature = "toast")]
use bricks_tokens::{IdAllocator, NotificationId};

/* ==========================================================================
1. TabsEngine（支援自動／手動啟動、水平／垂直方向、RTL 鏡射、可關閉分頁）
========================================================================== */

#[cfg(feature = "orientation")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

#[cfg(feature = "tabs")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabActivation {
    Automatic,
    Manual,
}

#[cfg(feature = "tabs")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavKey {
    Prev,
    Next,
    Home,
    End,
    Activate,
}

#[cfg(feature = "tabs")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabSlot {
    pub id: u64,
    pub disabled: bool,
    pub closable: bool,
    pub alive: bool,
}

#[cfg(feature = "tabs")]
impl TabSlot {
    const EMPTY: Self = Self {
        id: 0,
        disabled: false,
        closable: false,
        alive: false,
    };
}

#[cfg(feature = "tabs")]
#[derive(Clone, Debug)]
pub struct TabsEngine<const MAX_TABS: usize> {
    slots: [TabSlot; MAX_TABS],
    len: usize,
    active_index: usize,
    focused_index: usize,
    pub orientation: Orientation,
    pub activation: TabActivation,
    pub rtl: bool,
}

#[cfg(feature = "tabs")]
impl<const MAX_TABS: usize> TabsEngine<MAX_TABS> {
    pub const fn new(orientation: Orientation, activation: TabActivation) -> Self {
        Self {
            slots: [TabSlot::EMPTY; MAX_TABS],
            len: 0,
            active_index: 0,
            focused_index: 0,
            orientation,
            activation,
            rtl: false,
        }
    }

    pub fn add_tab(
        &mut self,
        id: u64,
        disabled: bool,
        closable: bool,
    ) -> Result<usize, BricksError> {
        if self.slots[..self.len].iter().any(|s| s.alive && s.id == id) {
            return Err(BricksError::invalid("tabs.duplicate_id"));
        }
        // 優先重用已關閉分頁槽位，避免反覆開關耗盡 MAX_TABS
        let idx = if let Some(dead) = self.slots[..self.len].iter().position(|s| !s.alive) {
            dead
        } else {
            if self.len >= MAX_TABS {
                return Err(BricksError::quota("tabs.capacity_exceeded"));
            }
            let next = self.len;
            self.len += 1;
            next
        };
        self.slots[idx] = TabSlot {
            id,
            disabled,
            closable,
            alive: true,
        };
        // 若先前 active/focused 尚未指向可用分頁（例如首頁停用），自動對齊第一個可用分頁
        if !disabled && !self.is_usable(self.active_index) {
            self.active_index = idx;
            self.focused_index = idx;
        }
        Ok(idx)
    }

    /// 指標直接點選指定分頁（停用或已關閉則不變動）。
    pub fn select_tab(&mut self, index: usize) -> bool {
        if !self.is_usable(index) {
            return false;
        }
        self.active_index = index;
        self.focused_index = index;
        true
    }

    pub const fn active_index(&self) -> usize {
        self.active_index
    }

    pub const fn focused_index(&self) -> usize {
        self.focused_index
    }

    /// 方向鍵漫遊焦點（自動跳過停用與已關閉分頁，RTL 水平自動鏡射）。
    pub fn handle_key(&mut self, key: NavKey) -> usize {
        let effective = if self.rtl && self.orientation == Orientation::Horizontal {
            match key {
                NavKey::Prev => NavKey::Next,
                NavKey::Next => NavKey::Prev,
                other => other,
            }
        } else {
            key
        };

        match effective {
            NavKey::Activate => {
                if self.is_usable(self.focused_index) {
                    self.active_index = self.focused_index;
                }
            }
            NavKey::Home => {
                if let Some(i) = (0..self.len).find(|&i| self.is_usable(i)) {
                    self.focused_index = i;
                }
            }
            NavKey::End => {
                if let Some(i) = (0..self.len).rev().find(|&i| self.is_usable(i)) {
                    self.focused_index = i;
                }
            }
            NavKey::Next => {
                if let Some(next) = self.step_usable(self.focused_index, 1) {
                    self.focused_index = next;
                }
            }
            NavKey::Prev => {
                if let Some(prev) = self.step_usable(self.focused_index, -1) {
                    self.focused_index = prev;
                }
            }
        }
        if self.activation == TabActivation::Automatic && self.is_usable(self.focused_index) {
            self.active_index = self.focused_index;
        }
        self.active_index
    }

    /// 關閉可關閉分頁：若關閉的是目前作用分頁，確定性轉移焦點至最近可用鄰居；
    /// 手動啟動模式下關閉僅聚焦（非作用）分頁時，保留原本 `active_index`。
    pub fn close_tab(&mut self, index: usize) -> Result<Option<usize>, BricksError> {
        if index >= self.len || !self.slots[index].alive {
            return Err(BricksError::stale("tabs.not_alive"));
        }
        if !self.slots[index].closable {
            return Err(BricksError::invalid("tabs.not_closable"));
        }
        self.slots[index].alive = false;
        let was_active = self.active_index == index;
        let was_focused = self.focused_index == index;
        if was_active || was_focused {
            let neighbor = ((index + 1)..self.len)
                .find(|&i| self.is_usable(i))
                .or_else(|| (0..index).rev().find(|&i| self.is_usable(i)));
            if let Some(n) = neighbor {
                if was_focused {
                    self.focused_index = n;
                }
                if was_active {
                    self.active_index = n;
                }
                return Ok(Some(self.active_index));
            }
            return Ok(None);
        }
        Ok(Some(self.active_index))
    }

    fn is_usable(&self, i: usize) -> bool {
        i < self.len && self.slots[i].alive && !self.slots[i].disabled
    }

    fn step_usable(&self, start: usize, dir: isize) -> Option<usize> {
        if self.len == 0 {
            return None;
        }
        let mut cursor = start;
        for _ in 0..self.len {
            cursor = (cursor as isize + dir).rem_euclid(self.len as isize) as usize;
            if self.is_usable(cursor) {
                return Some(cursor);
            }
        }
        None
    }
}

/* ==========================================================================
2. AccordionEngine（單展／多展與可全收契約）
========================================================================== */

#[cfg(feature = "accordion")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AccordionSlot {
    expanded: bool,
    disabled: bool,
}

#[cfg(feature = "accordion")]
impl AccordionSlot {
    const EMPTY: Self = Self {
        expanded: false,
        disabled: false,
    };
}

#[cfg(feature = "accordion")]
#[derive(Clone, Debug)]
pub struct AccordionEngine<const MAX_ITEMS: usize> {
    items: [AccordionSlot; MAX_ITEMS],
    len: usize,
    pub allow_multiple: bool,
    pub collapsible: bool,
}

#[cfg(feature = "accordion")]
impl<const MAX_ITEMS: usize> AccordionEngine<MAX_ITEMS> {
    pub const fn new(allow_multiple: bool, collapsible: bool) -> Self {
        Self {
            items: [AccordionSlot::EMPTY; MAX_ITEMS],
            len: 0,
            allow_multiple,
            collapsible,
        }
    }

    pub fn add_item(&mut self, expanded: bool, disabled: bool) -> Result<usize, BricksError> {
        if self.len >= MAX_ITEMS {
            return Err(BricksError::quota("accordion.capacity_exceeded"));
        }
        if expanded && !self.allow_multiple {
            for i in 0..self.len {
                self.items[i].expanded = false;
            }
        }
        let idx = self.len;
        self.items[idx] = AccordionSlot { expanded, disabled };
        self.len += 1;
        Ok(idx)
    }

    pub fn is_expanded(&self, index: usize) -> bool {
        index < self.len && self.items[index].expanded
    }

    pub fn toggle(&mut self, index: usize) -> Result<bool, BricksError> {
        if index >= self.len {
            return Err(BricksError::stale("accordion.unknown_item"));
        }
        if self.items[index].disabled {
            return Ok(self.items[index].expanded);
        }
        let currently = self.items[index].expanded;
        if currently {
            if !self.collapsible && self.expanded_count() <= 1 {
                return Ok(true);
            }
            self.items[index].expanded = false;
        } else {
            if !self.allow_multiple {
                for i in 0..self.len {
                    self.items[i].expanded = false;
                }
            }
            self.items[index].expanded = true;
        }
        Ok(self.items[index].expanded)
    }

    fn expanded_count(&self) -> usize {
        self.items[..self.len].iter().filter(|s| s.expanded).count()
    }
}

/* ==========================================================================
3. MenuEngine（鍵盤漫遊、分隔線／停用跳過、零配置 ASCII/UTF-8 前綴搜尋）
========================================================================== */

#[cfg(feature = "menu")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuItemSpec<'a> {
    pub id: u64,
    pub label: &'a str,
    pub disabled: bool,
    pub separator: bool,
    pub has_submenu: bool,
}

#[cfg(feature = "menu")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuEngine {
    pub active_index: Option<usize>,
    pub open_submenu_of: Option<usize>,
}

#[cfg(feature = "menu")]
impl Default for MenuEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "menu")]
impl MenuEngine {
    /// <summary>所有呈現共用漫遊與子選單資格。方向作用於邏輯前進與返回，跳位離開時由宿主接手下一個焦點。</summary>
    pub fn key(
        &mut self,
        items: &[MenuItemSpec<'_>],
        key: MenuKey,
        direction: bricks_tokens::Direction,
        composing: bool,
    ) -> MenuEffect {
        if composing {
            return MenuEffect::Ignored;
        }
        match key {
            MenuKey::Up => self
                .move_prev(items)
                .map_or(MenuEffect::Ignored, MenuEffect::Focus),
            MenuKey::Down => self
                .move_next(items)
                .map_or(MenuEffect::Ignored, MenuEffect::Focus),
            MenuKey::Left | MenuKey::Right => {
                if (direction == bricks_tokens::Direction::Rtl) == (key == MenuKey::Left) {
                    if self.open_submenu(items) {
                        return self
                            .open_submenu_of
                            .map_or(MenuEffect::Ignored, MenuEffect::Enter);
                    }
                    return MenuEffect::Ignored;
                }
                self.close_submenu();
                MenuEffect::Parent
            }
            MenuKey::Tab => {
                self.close_submenu();
                MenuEffect::Leave
            }
        }
    }
    pub const fn new() -> Self {
        Self {
            active_index: None,
            open_submenu_of: None,
        }
    }

    pub fn move_next(&mut self, items: &[MenuItemSpec<'_>]) -> Option<usize> {
        self.step(items, 1)
    }

    pub fn move_prev(&mut self, items: &[MenuItemSpec<'_>]) -> Option<usize> {
        self.step(items, -1)
    }

    /// 零配置前綴快搜（自目前活動項之後循環比對，忽略大小寫 ASCII）。
    pub fn typeahead(&mut self, items: &[MenuItemSpec<'_>], ch: char) -> Option<usize> {
        if items.is_empty() {
            return None;
        }
        let target = ch.to_ascii_lowercase();
        let start = self.active_index.map_or(0, |i| (i + 1) % items.len());
        for offset in 0..items.len() {
            let idx = (start + offset) % items.len();
            let it = &items[idx];
            if it.disabled || it.separator {
                continue;
            }
            if it
                .label
                .chars()
                .next()
                .is_some_and(|first| first.to_ascii_lowercase() == target)
            {
                if self.active_index != Some(idx) {
                    self.open_submenu_of = None;
                }
                self.active_index = Some(idx);
                return self.active_index;
            }
        }
        self.active_index
    }

    pub fn open_submenu(&mut self, items: &[MenuItemSpec<'_>]) -> bool {
        if let Some(idx) = self.active_index.filter(|&idx| {
            items
                .get(idx)
                .is_some_and(|item| item.has_submenu && !item.disabled && !item.separator)
        }) {
            self.open_submenu_of = Some(idx);
            return true;
        }
        false
    }

    pub fn close_submenu(&mut self) -> bool {
        self.open_submenu_of.take().is_some()
    }

    fn step(&mut self, items: &[MenuItemSpec<'_>], dir: isize) -> Option<usize> {
        if items.is_empty() {
            self.open_submenu_of = None;
            self.active_index = None;
            return None;
        }
        let mut cursor = match self.active_index {
            Some(i) if i < items.len() => i,
            _ => {
                if dir > 0 {
                    items.len() - 1
                } else {
                    0
                }
            }
        };
        for _ in 0..items.len() {
            cursor = (cursor as isize + dir).rem_euclid(items.len() as isize) as usize;
            if !items[cursor].disabled && !items[cursor].separator {
                if self.active_index != Some(cursor) {
                    self.open_submenu_of = None;
                }
                self.active_index = Some(cursor);
                return self.active_index;
            }
        }
        self.active_index = None;
        self.open_submenu_of = None;
        None
    }
}

#[cfg(feature = "menu")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    Up,
    Down,
    Left,
    Right,
    Tab,
}
#[cfg(feature = "menu")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEffect {
    Ignored,
    Focus(usize),
    Enter(usize),
    Parent,
    Leave,
}

/* ==========================================================================
4. ToastQueue（固定容量非阻塞通知佇列、懸停暫停計時、去重鍵與減少動效即時關閉）
========================================================================== */

#[cfg(feature = "toast")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToastItem {
    pub id: NotificationId,
    pub dedupe_key: u64,
    pub remaining_ms: u32,
    pub paused: bool,
    pub alive: bool,
}

#[cfg(feature = "toast")]
impl ToastItem {
    const EMPTY: Self = Self {
        id: match NotificationId::from_raw(1) {
            Some(id) => id,
            None => unreachable!(),
        },
        dedupe_key: 0,
        remaining_ms: 0,
        paused: false,
        alive: false,
    };
}

#[cfg(feature = "toast")]
#[derive(Debug)]
pub struct ToastQueue<const MAX_TOASTS: usize> {
    alloc: IdAllocator,
    items: [ToastItem; MAX_TOASTS],
    pub max_visible: usize,
}

#[cfg(feature = "toast")]
impl<const MAX_TOASTS: usize> Default for ToastQueue<MAX_TOASTS> {
    fn default() -> Self {
        Self::new(3)
    }
}

#[cfg(feature = "toast")]
impl<const MAX_TOASTS: usize> ToastQueue<MAX_TOASTS> {
    pub const fn new(max_visible: usize) -> Self {
        Self {
            alloc: IdAllocator::new(),
            items: [ToastItem::EMPTY; MAX_TOASTS],
            max_visible,
        }
    }

    pub fn active_count(&self) -> usize {
        self.items.iter().filter(|t| t.alive).count()
    }

    /// 0GC 查詢指定通知項目狀態。
    pub fn get(&self, id: NotificationId) -> Option<ToastItem> {
        self.items.iter().copied().find(|t| t.alive && t.id == id)
    }

    /// 0GC 讀取全部存活通知寫入呼叫端緩衝區（按 id 遞增排序），供宿主繪製。
    pub fn collect_active(&self, out: &mut [ToastItem]) -> usize {
        let mut count = 0usize;
        for slot in &self.items {
            if slot.alive && count < out.len() {
                out[count] = *slot;
                count += 1;
            }
        }
        for i in 1..count {
            let key = out[i];
            let mut j = i;
            while j > 0 && out[j - 1].id.raw() > key.id.raw() {
                out[j] = out[j - 1];
                j -= 1;
            }
            out[j] = key;
        }
        count
    }

    /// 推入通知：若提供非零 `dedupe_key` 且已有相同活躍通知，則重設剩餘時間而不重複堆疊。
    pub fn push(
        &mut self,
        dedupe_key: u64,
        duration_ms: u32,
    ) -> Result<NotificationId, BricksError> {
        let cap = self.max_visible.min(MAX_TOASTS);
        if cap == 0 {
            return Err(BricksError::quota("toast.zero_capacity"));
        }
        if dedupe_key != 0 {
            for slot in &mut self.items {
                if slot.alive && slot.dedupe_key == dedupe_key {
                    slot.remaining_ms = duration_ms;
                    return Ok(slot.id);
                }
            }
        }
        let id = self.alloc.next_id::<NotificationId>()?;
        // 淘汰超限的最早通知，確保騰出槽位且總數不超過 max_visible
        while self.active_count() >= cap {
            self.evict_oldest();
        }
        let free = self
            .items
            .iter_mut()
            .find(|s| !s.alive)
            .ok_or_else(|| BricksError::quota("toast.queue_full"))?;
        *free = ToastItem {
            id,
            dedupe_key,
            remaining_ms: duration_ms,
            paused: false,
            alive: true,
        };
        Ok(id)
    }

    pub fn set_paused(&mut self, id: NotificationId, paused: bool) {
        for slot in &mut self.items {
            if slot.alive && slot.id == id {
                slot.paused = paused;
            }
        }
    }

    pub fn dismiss(&mut self, id: NotificationId) -> bool {
        for slot in &mut self.items {
            if slot.alive && slot.id == id {
                slot.alive = false;
                return true;
            }
        }
        false
    }

    /// 推進邏輯時鐘（毫秒），跳過懸停／聚焦暫停中的通知，回傳本輪到期關閉數量。
    pub fn tick(&mut self, elapsed_ms: u32) -> usize {
        let mut expired = 0usize;
        for slot in &mut self.items {
            if slot.alive && !slot.paused && slot.remaining_ms > 0 {
                slot.remaining_ms = slot.remaining_ms.saturating_sub(elapsed_ms);
                if slot.remaining_ms == 0 {
                    slot.alive = false;
                    expired += 1;
                }
            }
        }
        expired
    }

    fn evict_oldest(&mut self) {
        let mut oldest_idx: Option<usize> = None;
        let mut oldest_raw = u64::MAX;
        for (i, slot) in self.items.iter().enumerate() {
            if slot.alive && slot.id.raw() < oldest_raw {
                oldest_raw = slot.id.raw();
                oldest_idx = Some(i);
            }
        }
        if let Some(i) = oldest_idx {
            self.items[i].alive = false;
        }
    }
}
