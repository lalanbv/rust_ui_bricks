//! 兩個獨立參考應用的共用命令與本機資料，無圖形框架型別。
mod choice;
mod detail;
pub use detail::{CopyResult, Detail, DetailId, RecordWalk, RowEvent, RowIntent, RowKey};
mod filters;
pub use filters::{RecordRefinement, RecordStationEvent};
mod lifetime;
mod page_size;
pub use page_size::{NumberStep, PageSizeChange, PageSizeControl, PageSizeWalk};
mod palette;
mod prompt;
use bricks_behavior::navigation::AccordionEngine;
pub use bricks_components::{RecordFacet, RecordFilters};
pub use lifetime::{DesktopWindow, WindowLease, WindowRemoval};
pub use palette::{Palette, PaletteInput, PaletteKey, PaletteRow, PaletteStamp, PaletteWalk};
pub use prompt::{InputStamp, PromptId, PromptTarget};
mod table;
pub use bricks_components::RecordColumn;
pub use bricks_components::apps::RecordViewMode;
mod settings;
pub use settings::SettingsPage;
mod save;
mod storage;
pub use choice::{Checked, ChoiceChange, ChoiceIntent, ChoiceKind, ChoiceSpec, ChoiceStamp};
pub use storage::BoardFile;
/// <summary>提供隔離的設定與匯出預覽目錄，最後釋放目錄物件時由 tempfile 清理內容。</summary>
pub use tempfile::TempDir as PreviewDirectory;
mod visual;
pub use visual::{CheckedName, NameCheck, NativeResult, VisualUpdate};

use bricks_behavior::{FieldOwnership, TextField, TextQueue};

use bricks_components::apps::{RecordsModel, STATIONS, SettingsPresenter};
use bricks_list_data::{HeaderCheckState, SelectionAction};
use bricks_resolve::{PublishedTheme, ThemePublisher, ThemeSpec};
use bricks_tokens::{
    BrandPreset, BricksError, Density, IdAllocator, RadiusScale, RequestId, SurfaceStyle, ThemeMode,
};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Settings,
    Records,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Mode,
    Brand(BrandPreset),
    Surface(SurfaceStyle),
    Radius(RadiusScale),
    Density(Density),
    Station(u64),
    ResetStation,
    Save,
    Discard,
    Toggle(u32, bool),
    SelectPage,
    Clear,
    ResetSearch,
    Panel(bool),
    Filter(RecordFacet, bool),
    RemoveFilter(RecordFacet, u64),
    ClearFilters,
    Sort,
    View,
    Layout(RecordViewMode),
    Resize,
    PageSize(PageSizeChange),
    ShowColumn(RecordColumn),
    SortColumn(RecordColumn, bool),
    MultiSort,
    RotateColumns,
    ClearSort,
    Previous,
    Next,
    Export,
    Reply(PromptId, bool),
}

#[derive(Clone, Debug)]
pub struct Prompt {
    pub id: PromptId,
    pub title: &'static str,
    pub message: String,
    pub accept: &'static str,
}

pub struct Workbench {
    pub screen: Screen,
    instance: u64,
    grid_revision: u64,
    search_revision: u64,
    panel: AccordionEngine<1>,
    record_station: bricks_components::ControlledCombobox<'static, String>,
    pub multi_sort: bool,
    pub settings: SettingsPresenter,
    pub records: RecordsModel,
    pub search: String,
    station_query: String,
    name: TextField,
    // 只有容量外的原文留在宿主，表單模型繼續保留最後一個已接受的值。
    oversized_name: Option<String>,
    pub notice: String,
    pub error: bool,
    pub prompt: Option<Prompt>,
    prompts: prompt::Prompts,
    palette: Option<Box<Palette>>,
    detail: Option<Detail>,
    pub directory: PathBuf,
    // 未曾儲存與明確儲存預設值的視覺意義不同。跟隨同一次載入結果，避免重查檔案。
    saved_settings: bool,
    record_theme: ThemePublisher,
    // 只有要求共用外觀的紀錄視窗才保留來源。查詢、選取與暫時明暗切換仍屬於本視窗。
    record_style: Option<bricks_components::apps::WorkspaceSettings>,
    ids: IdAllocator,
    export_ticket: Option<SelectionAction<u32, 32>>,
    closing: bool,
    native_busy: bool,
    pending_visual: Option<std::sync::Arc<bricks_resolve::PreparedPublication>>,
    // 放在最後，工作台其他欄位歸還後才釋放存活憑據。
    binding: Option<lifetime::WindowBinding>,
}

impl std::fmt::Debug for Workbench {
    /// <summary>只輸出診斷識別及操作狀態，避免輸出編輯器、目錄、選取內容或提示原文。</summary>
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Workbench")
            .field("screen", &self.screen)
            .field("instance", &self.instance)
            .field("error", &self.error)
            .field("closing", &self.closing)
            .finish_non_exhaustive()
    }
}

impl Workbench {
    /// <summary>兩個應用分開建立視窗、資料與主題，測試可指定隔離資料目錄。</summary>
    pub fn open(screen: Screen) -> Result<Self, BricksError> {
        let dir = std::env::var_os("BRICKS_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|home| home.join(".rust-ui-bricks")))
            .ok_or_else(|| BricksError::host_failure("storage.directory"))?;
        Self::at(screen, dir)
    }

    /// <summary>讀取設定時只還原已驗證的正式值，紀錄頁不讀取設定頁偏好。</summary>
    pub fn at(screen: Screen, directory: PathBuf) -> Result<Self, BricksError> {
        // 跨宿主視窗的相同初始發布號及列鍵不代表相同的命令來源。
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let instance = NEXT
            .try_update(
                std::sync::atomic::Ordering::Relaxed,
                std::sync::atomic::Ordering::Relaxed,
                |value| value.checked_add(1),
            )
            .map_err(|_| BricksError::quota("workbench.instance"))?;
        let mut ids = IdAllocator::new();
        let form_mount = ids.next_id()?;
        let name_mount = ids.next_id()?;
        let mut settings = SettingsPresenter::new(
            form_mount,
            name_mount,
            ids.next_id()?,
            ids.next_id()?,
            ids.next_id()?,
        )?;
        let mut saved_settings = false;
        if screen == Screen::Settings {
            let loaded = storage::load(&directory)?;
            saved_settings = loaded.is_some();
            settings.baseline = loaded.unwrap_or_default();
            settings.discard_changes()?;
        }
        let mut panel = AccordionEngine::new(false, true);
        panel.add_item(false, false)?;
        Ok(Self {
            panel,
            record_station: filters::station_field(instance)?,
            saved_settings,
            instance,
            grid_revision: 1,
            search_revision: 1,
            multi_sort: false,
            screen,
            directory,
            name: TextField::new(name_mount, FieldOwnership::Local, &settings.draft.name)?,
            oversized_name: None,
            settings,
            records: RecordsModel::new(ids.next_id()?)?,
            record_style: None,
            record_theme: ThemePublisher::new(&ThemeSpec {
                default_brand: BrandPreset::Clay,
                default_surface: SurfaceStyle::Bento,
                ..ThemeSpec::default()
            })?,
            ids,
            search: String::new(),
            station_query: String::new(),
            notice: String::new(),
            error: false,
            prompt: None,
            prompts: prompt::Prompts::new()?,
            palette: None,
            detail: None,
            export_ticket: None,
            closing: false,
            native_busy: false,
            pending_visual: None,
            binding: None,
        })
    }

    /// <summary>此視窗曾成功讀入或持久化正式設定。取消、讀取缺檔及寫入失敗均不推進。</summary>
    pub fn has_saved_settings(&self) -> bool {
        self.saved_settings
    }

    /// <summary>只有驗證器建立的專用暫存目錄能自動執行寫入劇本。</summary>
    pub fn test_output(&self) -> bool {
        self.directory
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("bricks-"))
            && self.directory.join(".bricks-smoke").is_file()
            && self.directory.parent().is_some_and(|parent| {
                matches!((parent.canonicalize(),std::env::temp_dir().canonicalize()),
                    (Ok(a),Ok(b)) if a == b)
            })
    }

    /// <summary>在視窗逐幀驗證狀態投影與寫入。僅供各宿主明確啟動驗證模式時呼叫。</summary>
    pub fn smoke_action(&self, step: u32) -> Option<Action> {
        if !self.test_output() {
            return None;
        }
        match (self.screen, step) {
            (Screen::Settings, 1) => Some(Action::Station(8)),
            (Screen::Settings, 2) => Some(Action::Save),
            (Screen::Records, 1) => Some(Action::SelectPage),
            (Screen::Records, 2) => Some(Action::Next),
            (Screen::Records, 3) => Some(Action::Toggle(2412, false)),
            (Screen::Records, 4) => Some(Action::Export),
            (Screen::Records, 5) => self.prompt.as_ref().map(|p| Action::Reply(p.id, true)),
            _ => None,
        }
    }

    /// <summary>取得視窗標題。</summary>
    pub fn title(&self) -> &'static str {
        match self.screen {
            Screen::Settings => "設定中心",
            Screen::Records => "紀錄瀏覽器",
        }
    }

    /// <summary>同一輪繪製借用同一份已發布快照。</summary>
    pub fn theme(&self) -> &PublishedTheme {
        match self.screen {
            Screen::Settings => self.settings.publisher.current(),
            Screen::Records => self.record_theme.current(),
        }
    }

    /// <summary>輸入編輯器的已提交文字，組字過程由宿主維護。</summary>
    pub fn text(&self) -> &str {
        match self.screen {
            Screen::Settings => self
                .oversized_name
                .as_deref()
                .unwrap_or(&self.settings.draft.name),
            Screen::Records => &self.search,
        }
    }

    /// <summary>更新正式編輯，清除過期狀態訊息。</summary>
    pub fn edit(&mut self, value: &str) {
        if !self.accepts_input() || self.overlay_open() || value == self.text() {
            return;
        }
        self.resume_input();
        self.notice.clear();
        let result = match self.screen {
            Screen::Settings => self.edit_name(value),
            Screen::Records if self.search_revision == u64::MAX => {
                Err(BricksError::quota("records.search_revision"))
            }
            Screen::Records => self.records.filter(value).map(|()| {
                // 搜尋改字會撤回先前的站點套用，但不會撤銷仍然存在的地區標籤。
                self.search_revision += 1;
                self.search = value.into();
            }),
        };
        self.report(result);
    }

    /// <summary>在同一個回合取出局部文字通知。超額時保留完整編輯器內容，縮短或明確放棄才能解除。</summary>
    fn edit_name(&mut self, value: &str) -> Result<(), BricksError> {
        let mut queue = TextQueue::<1>::default();
        if let Err(reason) = self.name.edit(self.name.stamp(), value, &mut queue) {
            // 超長草稿不會寫入局部緩衝，但已開始的新編輯須撤銷待答驗證，回到原文也不能復活。
            if self
                .settings
                .form
                .field(bricks_components::apps::FIELD_WORKSPACE_NAME)
                .is_some_and(|f| {
                    matches!(
                        f.validation,
                        bricks_behavior::FieldValidationState::Validating { .. }
                    )
                })
            {
                self.settings
                    .form
                    .clear_feedback(bricks_components::apps::FIELD_WORKSPACE_NAME)?;
            }
            self.oversized_name = Some(value.into());
            return Err(reason);
        }
        if let Some(notice) = queue.pop() {
            self.settings.edit_name(notice.text())?;
        }
        self.oversized_name = None;
        Ok(())
    }

    /// <summary>僅顯示屬於目前名稱的回饋。儲存衝突、磁碟失敗和站點問題不會把名稱標成無效。</summary>
    pub fn name_feedback(&self) -> (bool, &'static str, &'static str) {
        use bricks_behavior::FieldValidationState as State;
        let Some(field) = self
            .settings
            .form
            .field(bricks_components::apps::FIELD_WORKSPACE_NAME)
        else {
            return (false, "", "");
        };
        if self.oversized_name.is_some() {
            return (
                field.required,
                "",
                "已保留完整名稱。請縮短至 24 個字以內，或放棄變更。",
            );
        }
        let (warning, error) = match field.validation {
            State::Warning { .. } => ("請確認工作區名稱後再儲存。", ""),
            State::Error { code, .. } => (
                "",
                match code {
                    "name.blank" => "請輸入工作區名稱",
                    "name.single_line" => "工作區名稱限單行，請移除換行或控制字元",
                    "name.too_long" => "工作區名稱最多 24 個字",
                    _ => "名稱未獲接受，請檢查工作區名稱後再試。",
                },
            ),
            _ => ("", ""),
        };
        (field.required, warning, error)
    }

    /// <summary>清楚呈現錯誤並保留可繼續編輯的草稿。</summary>
    fn report(&mut self, result: Result<(), BricksError>) {
        if self.oversized_name.is_some()
            && (result.is_ok() || result == Err(BricksError::limit_exceeded("text.too_many_bytes")))
        {
            self.error = true;
            self.notice = "已保留完整名稱。請縮短至 24 個字以內，或放棄變更。".into();
            return;
        }
        self.error = result.is_err();
        if let Err(e) = result {
            self.notice = match e.code {
                "name.blank" => "請輸入工作區名稱".into(),
                "name.single_line" => "工作區名稱限單行，請移除換行或控制字元".into(),
                "name.too_long" => "工作區名稱最多 24 個字".into(),
                "storage.conflict" => "其他視窗已更新設定，請重新開啟再套用變更".into(),
                "storage.busy" => "其他視窗正在儲存，請稍後重試".into(),
                "storage.io" => "無法讀寫本機資料，請檢查資料夾權限".into(),
                _ => {
                    format!("操作未完成（{}）", e.code)
                }
            };
        }
    }

    /// <summary>保留搜尋草稿，已確認的取件站只在明確選取後改變。</summary>
    pub fn station_query(&self) -> &str {
        &self.station_query
    }

    /// <summary>僅接收組字完成的輸入，刪光文字仍需選取或明確取消這次搜尋。</summary>
    pub fn search_station(&mut self, text: &str) {
        if !self.accepts_input()
            || self.overlay_open()
            || self.screen != Screen::Settings
            || self.station_query == text
            || self.settings.form.is_composing()
        {
            return;
        }
        if self.settings.combobox.on_edit() != bricks_behavior::ComboboxDecision::Opened {
            return;
        }
        self.resume_input();
        self.station_query = text.into();
        self.notice.clear();
        self.report(Ok(()));
    }

    /// <summary>候選項保留同名站的次標籤與停用狀態，導覽與畫面共用此順序。</summary>
    fn stations(&self) -> Vec<bricks_behavior::ComboboxOption<'static>> {
        let q = self.station_query.trim();
        STATIONS
            .iter()
            .copied()
            .filter(|s| s.label.contains(q) || s.secondary.contains(q))
            .collect()
    }

    /// <summary>只在搜尋期間移動活動項，略過暫停服務的取件站。</summary>
    pub fn move_station(&mut self, forward: bool) {
        if self.accepts_input()
            && !self.overlay_open()
            && self.settings.combobox.is_unresolved()
            && !self.settings.form.is_composing()
        {
            self.resume_input();
            let options = self.stations();
            self.settings.combobox.move_active(&options, forward);
        }
    }

    /// <summary>活動項以穩定識別確認，沒有活動項時不代選第一筆。</summary>
    pub fn confirm_station(&mut self) {
        if let Some(index) = self.settings.combobox.active_index()
            && let Some(station) = self.stations().get(index)
        {
            self.dispatch(Action::Station(station.id));
        }
    }

    /// <summary>所有宿主共用啟用條件，對話框開啟時只有同一輪回覆能生效。</summary>
    pub fn enabled(&self, action: Action) -> bool {
        if !self.accepts_input() || self.palette.is_some() || self.detail.is_some() {
            return false;
        }
        if let Some(prompt) = &self.prompt {
            return matches!(action, Action::Reply(id, _) if id == prompt.id && self.prompts.accepts(id));
        }
        match action {
            Action::Reply(..) => false,
            Action::Mode => true,
            Action::Save | Action::Discard => {
                self.screen == Screen::Settings
                    && (action == Action::Discard
                        || (!self.settings.form.has_validating_fields()
                            && self.oversized_name.is_none()
                            && self.name.can_submit()
                            && self.settings.combobox.can_submit()))
                    && self.settings_dirty()
                    && !self.settings.save_slot.is_busy()
                    && !self.settings.form.is_composing()
            }
            Action::Brand(_) | Action::Surface(_) | Action::Radius(_) | Action::Density(_) => {
                self.screen == Screen::Settings
            }
            Action::Station(id) => {
                self.screen == Screen::Settings
                    && !self.settings.form.is_composing()
                    && self.stations().iter().any(|s| s.id == id && s.enabled)
            }
            Action::ResetStation => {
                self.screen == Screen::Settings
                    && self.settings.combobox.is_unresolved()
                    && !self.settings.form.is_composing()
            }
            _ if self.screen != Screen::Records => false,
            Action::Toggle(key, _) => self
                .records
                .current_page_slice()
                .0
                .iter()
                .any(|r| r.id == key && r.eligible),
            Action::Previous => self.records.page > 0,
            Action::Next => self.records.page + 1 < self.records.page_count(),
            Action::Panel(next) => {
                self.filter_panel().expanded != next && !self.settings.form.is_composing()
            }
            Action::Filter(facet, next) => {
                self.filter_panel().expanded && self.records.filters().contains(facet) != next
            }
            Action::RemoveFilter(facet, revision) => {
                self.grid_revision == revision && self.records.filters().contains(facet)
            }
            Action::ClearFilters => !self.records.filters().is_empty(),
            Action::ResetSearch => !self.search.is_empty() && !self.settings.form.is_composing(),
            Action::Clear => self.records.store.selected_count() > 0,
            Action::Export => self.records.store.has_actionable_selection(),
            Action::SelectPage => self
                .records
                .current_page_slice()
                .0
                .iter()
                .any(|r| r.eligible),
            Action::Layout(_) | Action::Resize | Action::Sort | Action::View => true,
            Action::PageSize(edit) => self.page_size_target(edit).is_some(),
            Action::ClearSort => self.grid_spec().active_sorts > 0,
            Action::SortColumn(column, _) => {
                self.records.view_mode == RecordViewMode::Table && self.column_visible(column)
            }
            Action::ShowColumn(column) => {
                self.records.view_mode == RecordViewMode::Table && column != RecordColumn::Number
            }
            Action::MultiSort => self.records.view_mode == RecordViewMode::Table,
            Action::RotateColumns => {
                self.records.view_mode == RecordViewMode::Table
                    && self.grid_spec().visible_columns >= 3
            }
        }
    }

    /// <summary>在宿主回合邊界交付單一命令，重複回覆與停用操作不產生檔案。</summary>
    pub fn dispatch(&mut self, action: Action) {
        if !self.enabled(action) {
            return;
        }
        self.resume_input();
        // 直接操作會取代同一視窗尚待確認的外觀。模態開啟、取消與重開均不沿用舊候選。
        if matches!(
            action,
            Action::Export
                | Action::Discard
                | Action::Reply(..)
                | Action::Mode
                | Action::Brand(_)
                | Action::Surface(_)
                | Action::Radius(_)
                | Action::Density(_)
        ) {
            self.clear_visual();
        }
        self.notice.clear();
        let result;
        let layout_change = matches!(
            action,
            Action::View
                | Action::Panel(_)
                | Action::Filter(..)
                | Action::RemoveFilter(..)
                | Action::ClearFilters
                | Action::Layout(_)
                | Action::Resize
                | Action::PageSize(_)
                | Action::MultiSort
                | Action::ShowColumn(_)
                | Action::RotateColumns
                | Action::Next
                | Action::Previous
        );
        if layout_change && self.grid_revision == u64::MAX {
            result = Err(BricksError::quota("records.revision"));
        } else {
            result = self.apply(action);
            if layout_change && result.is_ok() {
                self.grid_revision += 1;
            }
        }
        self.report(result);
    }

    /// <summary>設定寫入與匯出都先凍結資料，失敗時釋放操作槽並保留草稿。</summary>
    fn apply(&mut self, action: Action) -> Result<(), BricksError> {
        let p = &mut self.settings;
        let r = &mut self.records;
        match action {
            Action::Mode => {
                let mut appearance = self.theme().appearance;
                appearance.mode = match appearance.mode {
                    ThemeMode::Dark => ThemeMode::Light,
                    ThemeMode::Light => ThemeMode::Dark,
                };
                if self.screen == Screen::Settings {
                    self.settings.preview_mode(appearance.mode)?;
                } else {
                    self.record_theme.publish_appearance(appearance)?;
                }
            }
            Action::Brand(brand) => {
                p.preview_appearance(brand, p.draft.surface, p.draft.radius, p.draft.density)?;
            }
            Action::Surface(surface) => {
                p.preview_appearance(p.draft.brand, surface, p.draft.radius, p.draft.density)?;
            }
            Action::Radius(radius) => {
                p.preview_appearance(p.draft.brand, p.draft.surface, radius, p.draft.density)?;
            }
            Action::Density(density) => {
                p.preview_appearance(p.draft.brand, p.draft.surface, p.draft.radius, density)?;
            }
            Action::Station(id) => {
                p.select_station(id)?;
                self.station_query.clear();
            }
            Action::ResetStation => {
                p.combobox.escape();
                self.station_query.clear();
            }
            Action::Save => {
                self.save_settings()?;
            }
            Action::Discard => {
                self.prompt = Some(Prompt {
                    id: self.prompts.open(self.ids.next_id()?, 40)?,
                    title: "放棄變更？",
                    message: "將還原名稱、取件站與外觀。".into(),
                    accept: "放棄變更",
                });
            }
            Action::Toggle(key, extend) => {
                r.toggle_on_page(key, extend);
            }
            Action::SelectPage => {
                r.select_current_page(r.header_state() != HeaderCheckState::Checked);
            }
            Action::Panel(expand) => {
                if !expand {
                    // 關閉候選也撤銷舊面板的輸入，保留使用者尚未套用的草稿。
                    let source = self.record_station.field().stamp();
                    self.record_station
                        .update(source.propose(bricks_components::ComboboxAction::Blur))
                        .map_err(|_| BricksError::quota("records.station"))?;
                }
                self.panel.toggle(0)?;
            }
            Action::Filter(facet, next) => {
                r.apply_filters(&self.search, r.filters().with(facet, next))?
            }
            Action::RemoveFilter(facet, _) => {
                r.apply_filters(&self.search, r.filters().with(facet, false))?
            }
            Action::ClearFilters => r.apply_filters(&self.search, RecordFilters::default())?,
            Action::ResetSearch => {
                let next = self
                    .search_revision
                    .checked_add(1)
                    .ok_or_else(|| BricksError::quota("records.search_revision"))?;
                r.filter("")?;
                self.search_revision = next;
                self.search.clear();
            }
            Action::Clear => {
                r.store.clear_selection();
            }
            Action::Sort => {
                r.toggle_sort()?;
            }
            Action::View => {
                r.set_view_mode(match r.view_mode {
                    RecordViewMode::List => RecordViewMode::CardGrid,
                    RecordViewMode::CardGrid | RecordViewMode::Table => RecordViewMode::List,
                });
            }
            Action::Layout(view) => r.set_view_mode(view),
            Action::PageSize(edit) => {
                let target = self
                    .page_size_target(edit)
                    .ok_or_else(|| BricksError::stale("records.page_size"))?;
                self.records.change_page_size(target)?;
            }
            Action::Resize => r.change_page_size(if r.page_size == 6 { 3 } else { 6 })?,
            Action::ShowColumn(col) => {
                let visible = r.visible_columns().any(|item| item == col);
                r.show_column(col, !visible)?;
            }
            Action::RotateColumns => self.rotate_columns()?,
            Action::MultiSort => self.multi_sort = !self.multi_sort,
            Action::SortColumn(col, shift) => r.sort_column(col, self.multi_sort || shift)?,
            Action::ClearSort => r.reset_columns_sort()?,
            Action::Next => {
                r.store.clear_anchor();
                r.page += 1;
            }
            Action::Previous => {
                r.store.clear_anchor();
                r.page -= 1;
            }
            Action::Export => {
                let action = r.request_export()?;
                let t = action.report();
                let scope = r.scope_counts();
                // 從同一張待確認票列出隱藏鍵，避免把其他頁仍能看到的紀錄誤列為隱藏。
                let mut details = String::new();
                for row in t.ready_slice().iter().flatten() {
                    if !r.result_contains(row.key) {
                        use std::fmt::Write;
                        let prefix = if details.is_empty() {
                            "隱藏編號 "
                        } else {
                            "、"
                        };
                        let _ = write!(details, "{prefix}#{}", row.key);
                    }
                }
                if !details.is_empty() {
                    details.push('。');
                }
                self.prompt = Some(Prompt {
                    id: self.prompts.open(self.ids.next_id()?, 57)?,
                    title: "匯出選取紀錄？",
                    message: format!(
                        "共 {} 筆，含頁外 {} 筆。本頁 {} 筆、其他頁 {} 筆、搜尋或篩選隱藏 {} 筆。{details}將另存為 CSV。",
                        t.ready_count,
                        t.off_page_count,
                        scope.on_page,
                        scope.other_pages,
                        scope.hidden
                    ),
                    accept: "匯出檔案",
                });
                self.export_ticket = Some(action);
            }
            Action::Reply(id, accepted) => {
                self.prompts.finish(id, accepted)?;
                self.prompt = None;
                let ticket = self.export_ticket.take();
                if accepted {
                    if let Some(t) = ticket {
                        let t = r.confirm_export(t)?;
                        let path = storage::export(&self.directory, &t)?;
                        self.notice = format!("已匯出至 {}", path.display());
                    } else {
                        p.discard_changes()?;
                        self.name.reset(self.name.stamp(), &p.draft.name)?;
                        self.oversized_name = None;
                        self.station_query.clear();
                        self.notice = "已還原上次儲存的設定".into();
                    }
                }
            }
        }
        Ok(())
    }
}

/// <summary>範例命令的固定掛載與文字，五種宿主共用同一份可操作性判斷。</summary>
#[derive(Clone, Debug)]
pub struct Control {
    pub key: bricks_tokens::MountId,
    pub action: Action,
    pub label: String,
    pub variant: bricks_resolve::ComponentVariant,
    pub enabled: bool,
    /// <summary>表格列的編號由核取控制項提供，其餘文字依可見欄位排列。</summary>
    pub cells: Vec<&'static str>,
}

impl Control {
    /// <summary>借用目前命令產生按鈕規格。</summary>
    pub fn spec(&self) -> bricks_components::ButtonSpec<'_> {
        bricks_components::ButtonSpec {
            mount: self.key,
            action: bricks_tokens::ActionId::from_raw(self.key.raw())
                .unwrap_or(bricks_tokens::ActionId::INVALID),
            scope: None,
            label: &self.label,
            shortcut_hint: None,
            variant: self.variant,
            size: bricks_components::ButtonSize::Md,
            disabled: !self.enabled,
            busy: false,
        }
    }
}

#[derive(Debug)]
pub struct Group {
    pub title: String,
    pub controls: Vec<Control>,
}

impl Workbench {
    /// <summary>顯示標籤。</summary>
    pub fn field_label(&self) -> &'static str {
        match self.screen {
            Screen::Settings => "工作區名稱",
            Screen::Records => "搜尋編號、印件或負責人",
        }
    }

    /// <summary>按業務鍵定址，同名站、翻頁、反向排序與狀態文字變更均保留識別。</summary>
    pub fn groups(&self) -> Vec<Group> {
        match self.screen {
            Screen::Settings => self.settings_page().into_groups(),
            Screen::Records => self.record_groups(self.mode_control()),
        }
    }

    /// <summary>兩種畫面使用同一個明暗切換掛載。</summary>
    fn mode_control(&self) -> Control {
        Control {
            key: bricks_tokens::MountId::from_raw(10).unwrap_or(bricks_tokens::MountId::INVALID),
            action: Action::Mode,
            label: if self.theme().appearance.mode == ThemeMode::Light {
                "切換深色"
            } else {
                "切換淺色"
            }
            .into(),
            variant: bricks_resolve::ComponentVariant::Secondary,
            enabled: self.enabled(Action::Mode),
            cells: Vec::new(),
        }
    }
}
