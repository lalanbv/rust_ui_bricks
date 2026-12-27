//! 快速命令從已掛載的控制項取得可用狀態。開啟時凍結名稱與動作，執行前再用工作台核對。
//! 指標回呼持有畫面版次，鍵盤則使用當輪活動項。兩者都不能用舊畫面的索引操作新命令。
use super::*;
use bricks_behavior::{CommandItemRef, CommandPaletteEngine, RankedCommand};
use bricks_components::{BreadcrumbSpec, CommandPaletteSpec, KbdSpec};
use bricks_tokens::{CommandId, OverlayId};

const LIMIT: usize = 80;
const WINDOW: usize = 6;
const ROOT: &str = "快速命令";
const PATHS: [&[&str]; 9] = [
    &[ROOT],
    &[ROOT, "工作區"],
    &[ROOT, "取件站"],
    &[ROOT, "品牌"],
    &[ROOT, "表面材質"],
    &[ROOT, "圓角與間距"],
    &[ROOT, "檢視與翻頁"],
    &[ROOT, "排序與欄位"],
    &[ROOT, "篩選與匯出"],
];

/// <summary>同頁重搜相同文字也會得到不同的結果版次。跨視窗請使用完整識別。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PaletteStamp {
    owner: u64,
    open: u64,
    revision: u64,
}

impl PaletteStamp {
    /// <summary>僅供已驗證的網頁通道比對，不將識別交給浮點數解析。</summary>
    pub fn wire(self) -> String {
        format!("{:x}-{:x}-{:x}", self.owner, self.open, self.revision)
    }

    /// <summary>同一搜尋框的連續編輯可以在一次重繪之前到達，舊視窗或舊掛載則不可。</summary>
    pub fn same_open(self, other: Self) -> bool {
        self.owner == other.owner && self.open == other.open
    }
}

/// <summary>所有宿主共用的導覽命令。Pick 攜帶命令鍵而非畫面行號。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteKey {
    Next,
    Previous,
    Home,
    End,
    PageNext,
    PagePrevious,
    Back,
    Root,
    Cancel,
    Confirm,
    Pick(u64),
}

#[derive(Debug)]
struct Entry {
    id: CommandId,
    group: u16,
    label: String,
    aliases: &'static str,
    action: Option<Action>,
    disabled: bool,
}

/// <summary>宿主只讀取當前頁的六列。動作內容保留在工作台，無須解讀文字。</summary>
#[derive(Debug, Clone, Copy)]
pub struct PaletteRow<'a> {
    pub id: u64,
    pub label: &'a str,
    pub group: &'static str,
    pub active: bool,
    pub disabled: bool,
    pub category: bool,
}

#[derive(Debug)]
pub struct Palette {
    stamp: PaletteStamp,
    engine: CommandPaletteEngine<1>,
    entries: Vec<Entry>,
    query: String,
    ranks: [RankedCommand; LIMIT],
    count: usize,
    start: usize,
}

/// <summary>明確區分操作種類與文字別名。紀錄列本身不作命令，避免在快速搜尋中誤選印件。</summary>
fn classify(action: Action) -> Option<(u16, &'static str)> {
    Some(match action {
        Action::Mode => (1, "theme light dark 明暗 主題"),
        Action::Save => (1, "save 保存"),
        Action::Discard => (1, "discard reset 還原"),
        Action::Station(_) | Action::ResetStation => (2, "station 取件"),
        Action::Brand(brand) => (
            3,
            match brand {
                BrandPreset::Plum => "plum 紫色",
                BrandPreset::Nordic => "nordic",
                BrandPreset::Clay => "clay",
                BrandPreset::Blue => "blue",
                _ => "brand",
            },
        ),
        Action::Surface(SurfaceStyle::Glass) => (4, "glass 透明"),
        Action::Surface(_) => (4, "surface"),
        Action::Radius(_) => (5, "radius 圓角"),
        Action::Density(_) => (5, "density 間距"),
        Action::Layout(RecordViewMode::Table) => (6, "table 資料表"),
        Action::Layout(RecordViewMode::List) => (6, "list"),
        Action::Layout(RecordViewMode::CardGrid) => (6, "cards"),
        Action::Previous => (6, "previous"),
        Action::Next => (6, "next"),
        Action::Resize => (6, "size 頁長"),
        Action::Sort | Action::SortColumn(..) | Action::MultiSort | Action::ClearSort => {
            (7, "sort 排序")
        }
        Action::RotateColumns | Action::ShowColumn(_) => (7, "column 欄位"),
        Action::Export => (8, "export"),
        Action::Clear | Action::SelectPage => (8, "select 選取"),
        Action::ResetSearch
        | Action::Panel(_)
        | Action::Filter(..)
        | Action::RemoveFilter(..)
        | Action::ClearFilters => (8, "filter 篩選"),
        Action::Reply(..) | Action::Toggle(..) | Action::View | Action::PageSize(_) => return None,
    })
}

impl Palette {
    /// <summary>平台提示也用於啟動按鈕，命令和按鍵顯示不由各框架另行推測。</summary>
    pub const fn shortcut() -> KbdSpec<'static> {
        KbdSpec {
            keys: if cfg!(target_os = "macos") {
                &["⌘", "K"]
            } else {
                &["Ctrl", "K"]
            },
        }
    }

    /// <summary>先建立分組入口，再依原畫面順序加入命令。容量不足整體拒絕，不截掉尾端命令。</summary>
    fn build(model: &Workbench, open: OverlayId) -> Result<Self, BricksError> {
        let mut entries = Vec::with_capacity(LIMIT);
        let mut seen = [false; PATHS.len()];
        for c in model.groups().into_iter().flat_map(|g| g.controls) {
            let Some((group, aliases)) = classify(c.action) else {
                continue;
            };
            let disabled = c.activation(model).is_none();
            seen[usize::from(group)] = true;
            let mut label = c.label;
            if let Action::ShowColumn(column) = c.action {
                label = format!(
                    "{}{}",
                    if model.column_visible(column) {
                        "隱藏"
                    } else {
                        "顯示"
                    },
                    column.label()
                );
            }
            if c.action == Action::SelectPage
                && model.records.header_state() == bricks_list_data::HeaderCheckState::Checked
            {
                label = "取消全選本頁".into();
            }
            entries.push(Entry {
                id: CommandId::try_from(c.key.raw())?,
                group,
                label,
                aliases,
                action: Some(c.action),
                disabled,
            });
        }
        for (group, used) in seen.into_iter().enumerate() {
            if used {
                entries.push(Entry {
                    id: CommandId::try_from(10_000 + group as u64)?,
                    group: group as u16,
                    label: PATHS[group][1].into(),
                    aliases: "",
                    action: None,
                    disabled: false,
                });
            }
        }
        if entries.len() > LIMIT {
            return Err(BricksError::quota("palette.commands"));
        }
        for (i, entry) in entries.iter().enumerate() {
            if entries[..i].iter().any(|e| e.id == entry.id) {
                return Err(BricksError::invalid("palette.duplicate"));
            }
        }
        entries.sort_by_key(|e| e.action.is_some());
        let mut view = Self {
            stamp: PaletteStamp {
                owner: model.instance,
                open: open.raw(),
                revision: 1,
            },
            engine: CommandPaletteEngine::new(),
            entries,
            query: String::new(),
            ranks: [RankedCommand::EMPTY; LIMIT],
            count: 0,
            start: 0,
        };
        view.engine.open();
        view.rank();
        Ok(view)
    }

    /// <summary>根頁輸入關鍵字時跨分組搜尋。空查詢先呈現各分組，再呈現常用動作。</summary>
    fn items<'a>(entries: &'a [Entry], page: u16, query: &str) -> [CommandItemRef<'a>; LIMIT] {
        std::array::from_fn(|i| {
            let Some(e) = entries.get(i) else {
                return CommandItemRef {
                    id: CommandId::INVALID,
                    group_id: 0,
                    page_id: u16::MAX,
                    label: "",
                    keywords: "",
                    disabled: true,
                };
            };
            let root = e.action.is_none()
                || (page == 0
                    && (!query.trim().is_empty()
                        || matches!(
                            e.action,
                            Some(
                                Action::Mode
                                    | Action::Save
                                    | Action::Export
                                    | Action::Next
                                    | Action::Previous
                            )
                        )));
            CommandItemRef {
                id: e.id,
                group_id: e.group,
                page_id: if root { 0 } else { e.group },
                label: &e.label,
                keywords: e.aliases,
                disabled: e.disabled,
            }
        })
    }

    /// <summary>使用固定排名緩衝，鍵盤移動時不重建命令或修改查詢。</summary>
    fn rank(&mut self) {
        let items = Self::items(&self.entries, self.engine.current_page(), &self.query);
        self.count =
            self.engine
                .filter_and_rank(&self.query, &items[..self.entries.len()], &mut self.ranks);
        self.start = 0;
        self.reveal();
    }

    /// <summary>將活動項保持在六列視窗內，沒有可用項目時仍可檢視停用列。</summary>
    fn reveal(&mut self) {
        if let Some(i) = self.engine.active_result_index() {
            self.start = i / WINDOW * WINDOW;
        }
    }

    /// <summary>帶有完整視窗、開啟世代和清單版次的操作資格。</summary>
    pub fn stamp(&self) -> PaletteStamp {
        self.stamp
    }

    /// <summary>對應共用命令面板規格，結果數含停用項。</summary>
    pub fn spec(&self) -> CommandPaletteSpec<'_> {
        CommandPaletteSpec {
            query: &self.query,
            open: self.engine.is_open(),
            matched_count: self.count,
        }
    }

    /// <summary>最後一項為目前頁，第一項提供返回全部命令的路徑。</summary>
    pub fn path(&self) -> BreadcrumbSpec<'static> {
        BreadcrumbSpec {
            items: PATHS[usize::from(self.engine.current_page())],
        }
    }

    /// <summary>當前可見區間用於前後頁按鈕的啟用條件及讀屏摘要。</summary>
    pub fn range(&self) -> std::ops::Range<usize> {
        self.start..(self.start + WINDOW).min(self.count)
    }

    /// <summary>同一筆資料用於文字、狀態和點擊，避免依目前排序索引錯配。</summary>
    pub fn rows(&self) -> impl Iterator<Item = PaletteRow<'_>> {
        self.range().map(|i| {
            let entry = &self.entries[self.ranks[i].item_index];
            PaletteRow {
                id: entry.id.raw(),
                label: &entry.label,
                group: PATHS[usize::from(entry.group)][1],
                active: self.engine.active_result_index() == Some(i),
                disabled: entry.disabled,
                category: entry.action.is_none(),
            }
        })
    }

    /// <summary>給無法逐列宣告語義的宿主使用，結果為零時給出可執行的提示。</summary>
    pub fn status(&self) -> String {
        let range = self.range();
        if range.is_empty() {
            return "找不到命令，請換個關鍵字".into();
        }
        if self.engine.active_result_index().is_none() {
            return "此頁的命令目前都無法使用".into();
        }
        format!(
            "第 {}–{} 項，共 {} 項",
            range.start + 1,
            range.end,
            self.count
        )
    }

    /// <summary>重新編號之後，上一輪事件只能被忽略。離開頁面會清空搜尋。</summary>
    fn change(&mut self, key: PaletteKey) -> Option<(u64, Action)> {
        let items = Self::items(&self.entries, self.engine.current_page(), &self.query);
        let items = &items[..self.entries.len()];
        let ranked = &self.ranks[..self.count];
        let selected = match key {
            PaletteKey::Cancel => return None,
            PaletteKey::Back | PaletteKey::Root => {
                if (key == PaletteKey::Root || self.query.is_empty()) && self.engine.pop_page() {
                    self.query.clear();
                    self.rank();
                }
                return None;
            }
            PaletteKey::Next => {
                self.engine.move_next(ranked, items);
                None
            }
            PaletteKey::Previous => {
                self.engine.move_prev(ranked, items);
                None
            }
            PaletteKey::Home => {
                self.engine.move_home(ranked, items);
                None
            }
            PaletteKey::End => {
                self.engine.move_end(ranked, items);
                None
            }
            PaletteKey::PageNext | PaletteKey::PagePrevious => {
                let next = if key == PaletteKey::PageNext {
                    self.range().end
                } else {
                    self.start.saturating_sub(WINDOW)
                };
                if next == self.start || next >= self.count {
                    return None;
                }
                self.start = next;
                self.engine.move_to_page(ranked, items, self.range());
                return None;
            }
            PaletteKey::Confirm => self
                .engine
                .confirm_active(ranked, items)
                .map(CommandId::raw),
            PaletteKey::Pick(id) => Some(id),
        };
        let Some(id) = selected else {
            self.reveal();
            return None;
        };
        let entry = self.rows().find(|r| r.id == id && !r.disabled)?;
        if entry.category {
            let group = self.entries.iter().find(|item| item.id.raw() == id)?.group;
            self.engine.push_page(group).ok()?;
            self.query.clear();
            self.rank();
            return None;
        }
        self.entries
            .iter()
            .find(|e| e.id.raw() == id)?
            .action
            .map(|action| (id, action))
    }
}

impl Workbench {
    /// <summary>三種模態互斥。隱藏的搜尋、預備寫檔和舊鍵盤訂閱不能藉此改動背景。</summary>
    pub fn overlay_open(&self) -> bool {
        self.prompt.is_some() || self.palette.is_some() || self.detail.is_some()
    }

    /// <summary>面板由本視窗唯一持有，所有宿主只借用當前投影。</summary>
    pub fn palette(&self) -> Option<&Palette> {
        self.palette.as_deref()
    }

    /// <summary>按鍵和頂部按鈕共用開啟入口。不打斷輸入法，也不覆蓋進行中的原生安裝。</summary>
    pub fn open_palette(&mut self) -> Result<PaletteStamp, BricksError> {
        self.reclaim_visual();
        if !self.accepts_input()
            || self.overlay_open()
            || self.settings.form.is_composing()
            || self.pending_visual.is_some()
        {
            return Err(BricksError::action_busy("palette.busy"));
        }
        let id = self.ids.next_id::<OverlayId>()?;
        let palette = Palette::build(self, id)?;
        let stamp = palette.stamp();
        self.prompts.begin_overlay(id);
        self.palette = Some(Box::new(palette));
        Ok(stamp)
    }

    /// <summary>只接收完整單行文字。拒絕過長查詢，保留現有結果，不以截斷字串誤啟動。</summary>
    pub fn palette_query(&mut self, stamp: PaletteStamp, text: &str) -> bool {
        if !self.accepts_input()
            || text.len() > 4096
            || text
                .chars()
                .any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
        {
            return false;
        }
        let Some(p) = self.palette.as_mut().filter(|p| p.stamp == stamp) else {
            return false;
        };
        if p.query == text {
            return true;
        }
        let Some(next) = p.stamp.revision.checked_add(1) else {
            return false;
        };
        p.stamp.revision = next;
        p.query.clear();
        p.query.push_str(text);
        p.rank();
        true
    }

    /// <summary>先結束面板，再逐一核對來源控制項。不替宿主提交，讓原生或網頁依原本的發布協議交付。</summary>
    pub fn palette_key(&mut self, stamp: PaletteStamp, key: PaletteKey) -> Option<Action> {
        if !self.accepts_input() {
            return None;
        }
        let p = self.palette.as_mut().filter(|p| p.stamp == stamp)?;
        if key == PaletteKey::Cancel {
            self.palette = None;
            return None;
        }
        p.stamp.revision = p.stamp.revision.checked_add(1)?;
        let (id, action) = p.change(key)?;
        self.palette = None;
        self.groups()
            .into_iter()
            .flat_map(|g| g.controls)
            .find(|c| c.key.raw() == id && c.action == action)?
            .activation(self)
    }
}

impl PaletteRow<'_> {
    /// <summary>同一列的文字同時揭示所屬分類、目前選中項和下一層入口。</summary>
    pub fn caption(&self) -> String {
        let prefix = if self.active { "→ " } else { "" };
        if self.category {
            return format!("{prefix}{}  ›", self.label);
        }
        format!("{prefix}{}   ·   {}", self.label, self.group)
    }
}

impl Palette {
    /// <summary>共用的啟動按鈕文字，原生網頁另以鍵帽標籤標示每個按鍵。</summary>
    pub fn launcher() -> String {
        format!("快速命令   {}", Self::shortcut().keys.join(" + "))
    }
}

/// <summary>同步宿主共用的面板輸入，指標和按鍵綁定當時的結果版次。</summary>
#[derive(Clone, Debug)]
pub enum PaletteInput {
    Open,
    Edit(PaletteStamp, String),
    Key(PaletteStamp, PaletteKey),
}

impl Workbench {
    /// <summary>同步視窗交付一次面板事件，搜尋和按鍵失效均不得清空新查詢。</summary>
    pub fn palette_input(&mut self, event: PaletteInput) -> Option<Action> {
        match event {
            PaletteInput::Open => {
                let _ = self.open_palette();
            }
            PaletteInput::Edit(stamp, query) => {
                self.palette_query(stamp, &query);
            }
            PaletteInput::Key(stamp, key) => return self.palette_key(stamp, key),
        }
        None
    }
}

/// <summary>逐輪檢查宿主呈現的命令面板。任何一輪畫面不符都不能宣告後續步驟成功。</summary>
#[derive(Default)]
pub struct PaletteWalk(u8);

impl PaletteWalk {
    /// <summary>切入第一個分類，驗證空態、返回路徑、導覽及最後經由宿主實際交付的效果。</summary>
    pub fn step(&mut self, model: &Workbench) -> Option<PaletteInput> {
        if !model.test_output() {
            return None;
        }
        if self.0 == 0 && !model.overlay_open() {
            self.0 += 1;
            return Some(PaletteInput::Open);
        }
        let (group, query, done) = match model.screen {
            Screen::Settings => (
                "品牌",
                "紫韻",
                model.settings.draft.brand == BrandPreset::Plum,
            ),
            Screen::Records => (
                "檢視與翻頁",
                "卡片",
                model.records.view_mode == RecordViewMode::CardGrid,
            ),
        };
        if self.0 == 8 && done && !model.overlay_open() {
            self.0 += 1;
            println!("快速命令 {:?} 分組返回與執行通過", model.screen);
            return None;
        }
        let p = model.palette()?;
        let s = p.stamp();
        let key = |key| PaletteInput::Key(s, key);
        let edit = |text: &str| PaletteInput::Edit(s, text.to_owned());
        let event = match self.0 {
            1 => key(PaletteKey::Pick(
                p.rows().find(|row| row.category && row.label == group)?.id,
            )),
            2 if p.path().items == [ROOT, group] => key(PaletteKey::Next),
            3 if p.rows().any(|r| r.active && !r.disabled) => edit("完全不存在的指令"),
            4 if p.spec().matched_count == 0 => key(PaletteKey::Root),
            5 if p.path().items == [ROOT] && p.spec().query.is_empty() => edit(query),
            6 if p.rows().any(|r| r.label == query && r.active) => key(PaletteKey::Previous),
            7 if p.rows().any(|r| r.label == query && r.active) => key(PaletteKey::Confirm),
            _ => return None,
        };
        self.0 += 1;
        Some(event)
    }
}
