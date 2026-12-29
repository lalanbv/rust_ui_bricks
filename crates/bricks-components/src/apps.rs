//! 兩個獨立參考應用的純 Rust 無頭實作：
//! 1. `SettingsPresenter`（MVP）：設定中心（工作區名稱、同名取件站組合框、18 品牌×12 材質預覽、慢速儲存不覆寫新草稿）。
//! 2. `RecordsModel`（MVU）：紀錄瀏覽器（14 筆樣本、列表、卡片與表格三種檢視，取件區和狀態組合篩選、跨頁選取、頁外標記動作票、排序清錨點）。

use bricks_behavior::{
    ActionSlot, ComboboxDecision, ComboboxEngine, ComboboxOption, FieldOwnership,
    FieldValidationState, FormEngine,
};
use bricks_list_data::{
    HeaderCheckState, ListStore, SelectionAction, SelectionActionTicket, SelectionScope,
};
use bricks_resolve::{ThemePublisher, ThemeSpec};
use bricks_tokens::{
    ActionId, BrandPreset, BricksError, CollectionId, Density, FieldKey, MountId, RadiusScale,
    RequestId, SurfaceStyle, ThemeMode,
};

/* ==========================================================================
應用一：設定中心（MVP Presenter）
========================================================================== */

#[derive(Clone, PartialEq, Eq)]
pub struct WorkspaceSettings {
    pub name: String,
    pub station_id: u64,
    pub mode: ThemeMode,
    pub brand: BrandPreset,
    pub surface: SurfaceStyle,
    /// 切到其他材質時保留使用者調好的玻璃參數。
    pub glass: bricks_tokens::GlassStyle,
    pub radius: RadiusScale,
    pub density: Density,
}

impl core::fmt::Debug for WorkspaceSettings {
    /// <summary>設定基準、編輯草稿與凍結副本共用遮蔽規則，避免診斷帶出名稱或站點。</summary>
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("WorkspaceSettings")
            .field("mode", &self.mode)
            .field("surface", &self.surface)
            .finish_non_exhaustive()
    }
}

impl WorkspaceSettings {
    /// <summary>儲存和載入使用相同的單行文字規則，避免原生控制項收到空字元或跨行內容。</summary>
    pub fn validate_name(name: &str) -> Result<(), BricksError> {
        if name.trim().is_empty() {
            return Err(BricksError::invalid("name.blank"));
        }
        if name
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
        {
            return Err(BricksError::invalid("name.single_line"));
        }
        if name.chars().count() > 24 {
            return Err(BricksError::invalid("name.too_long"));
        }
        Ok(())
    }
}

impl Default for WorkspaceSettings {
    fn default() -> Self {
        Self {
            name: "海岸設計室".to_owned(),
            station_id: 0,
            mode: ThemeMode::Light,
            brand: BrandPreset::Blue,
            surface: SurfaceStyle::Clean,
            glass: Default::default(),
            radius: RadiusScale::Rounded,
            density: Density::Normal,
        }
    }
}

/// <summary>設定頁與材質圖鑑共用的穩定操作鍵、材質及中文名稱。排序不影響已存的材質代碼。</summary>
pub const WORKSPACE_SURFACES: [(u64, SurfaceStyle, &str); 12] = [
    (30, SurfaceStyle::Clean, "簡潔"),
    (31, SurfaceStyle::Bento, "圓角卡片"),
    (32, SurfaceStyle::Outlined, "描邊"),
    (33, SurfaceStyle::Pixel, "像素"),
    (34, SurfaceStyle::Elevated, "浮起"),
    (35, SurfaceStyle::Flat, "扁平"),
    (36, SurfaceStyle::Glass, "玻璃"),
    (37, SurfaceStyle::Neon, "霓虹"),
    (38, SurfaceStyle::Cel, "賽璐璐"),
    (39, SurfaceStyle::Comic, "漫畫"),
    (42, SurfaceStyle::Hud, "裝甲"),
    (43, SurfaceStyle::Gilded, "鎏金"),
];

pub const STATIONS: [ComboboxOption<'static>; 4] = [
    ComboboxOption {
        id: 0,
        label: "南站",
        secondary: "南區",
        enabled: true,
    },
    ComboboxOption {
        id: 7,
        label: "北站",
        secondary: "河東區",
        enabled: true,
    },
    ComboboxOption {
        id: 4,
        label: "北站",
        secondary: "山城區（暫停服務）",
        enabled: false,
    },
    ComboboxOption {
        id: 8,
        label: "北站",
        secondary: "港區",
        enabled: true,
    },
];

pub const FIELD_WORKSPACE_NAME: FieldKey = match FieldKey::from_raw(1) {
    Some(k) => k,
    None => unreachable!(),
};
pub const FIELD_STATION: FieldKey = match FieldKey::from_raw(2) {
    Some(k) => k,
    None => unreachable!(),
};

/// <summary>交付候選綁定表單掛載與唯一請求。延後確認必須保留原票。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaveTicket {
    key: bricks_behavior::form::SubmissionKey,
    mount: MountId,
    request: RequestId,
}

#[derive(Debug)]
struct PendingSave {
    ticket: SaveTicket,
    review: bricks_behavior::form::SubmissionReview<4>,
    value: WorkspaceSettings,
    station_generation: u64,
    appearance_edited: bool,
}

#[derive(Debug)]
pub struct SettingsPresenter {
    pub baseline: WorkspaceSettings,
    pub draft: WorkspaceSettings,
    pub form: FormEngine<4>,
    pub combobox: ComboboxEngine,
    pub save_slot: ActionSlot,
    pub publisher: ThemePublisher,
    pending_snapshot: Option<PendingSave>,
    last_save: RequestId,
}

impl SettingsPresenter {
    /// <summary>在設定可操作前完成兩個欄位的登錄，重新建立時取得獨立的表單身分。</summary>
    pub fn new(
        form_mount: MountId,
        name_mount: MountId,
        station_mount: MountId,
        save_mount: MountId,
        save_action: ActionId,
    ) -> Result<Self, BricksError> {
        let mut form = FormEngine::new(form_mount);
        form.register_field(
            FIELD_WORKSPACE_NAME,
            name_mount,
            FieldOwnership::Local,
            true,
        )?;
        form.register_field(
            FIELD_STATION,
            station_mount,
            FieldOwnership::Controlled,
            true,
        )?;
        let baseline = WorkspaceSettings::default();
        let publisher = ThemePublisher::new(&ThemeSpec::default())?;
        Ok(Self {
            draft: baseline.clone(),
            baseline,
            form,
            combobox: ComboboxEngine::new(0),
            save_slot: ActionSlot::new(save_mount, save_action),
            publisher,
            pending_snapshot: None,
            last_save: RequestId::INVALID,
        })
    }

    pub fn is_dirty(&self) -> bool {
        self.combobox.is_unresolved() || self.draft != self.baseline
    }

    pub fn edit_name(&mut self, next: &str) -> Result<(), BricksError> {
        if self.draft.name == next {
            return Ok(());
        }
        self.form.record_edit(FIELD_WORKSPACE_NAME)?;
        self.draft.name.clear();
        self.draft.name.push_str(next);
        Ok(())
    }

    /// 切換明暗模式並即時推進視窗外觀環境（不改 baseline）。
    pub fn preview_mode(&mut self, mode: ThemeMode) -> Result<(), BricksError> {
        let mut next = self.publisher.current().appearance;
        next.mode = mode;
        self.publisher.publish_appearance(next)?;
        if self.draft.mode != mode
            && let Some(pending) = self.pending_snapshot.as_mut()
        {
            pending.appearance_edited = true;
        }
        self.draft.mode = mode;
        Ok(())
    }

    /// <summary>玻璃參數由原生繪製端使用。調整後即使改回原值，也須重新確認先前凍結的儲存。</summary>
    pub fn preview_glass(&mut self, glass: bricks_tokens::GlassStyle) {
        let glass = glass.normalized();
        if self.draft.glass != glass {
            if let Some(pending) = self.pending_snapshot.as_mut() {
                pending.appearance_edited = true;
            }
            self.draft.glass = glass;
        }
    }

    /// 切換品牌／材質／圓角／密度並即時發布預覽快照（不改 baseline）。
    pub fn preview_appearance(
        &mut self,
        brand: BrandPreset,
        surface: SurfaceStyle,
        radius: RadiusScale,
        density: Density,
    ) -> Result<(), BricksError> {
        let spec = ThemeSpec {
            default_brand: brand,
            default_surface: surface,
            default_radius: radius,
            default_density: density,
            ..ThemeSpec::default()
        };
        self.publisher.publish_spec(&spec)?;
        if (
            self.draft.brand,
            self.draft.surface,
            self.draft.radius,
            self.draft.density,
        ) != (brand, surface, radius, density)
            && let Some(pending) = self.pending_snapshot.as_mut()
        {
            pending.appearance_edited = true;
        }
        self.draft.brand = brand;
        self.draft.surface = surface;
        self.draft.radius = radius;
        self.draft.density = density;
        Ok(())
    }

    /// <summary>驗證並發起單一在途儲存快照（慢速儲存期間不允許重複提交）。同步入口不自動確認警告。</summary>
    pub fn begin_save(&mut self, request: RequestId) -> Result<WorkspaceSettings, BricksError> {
        let ticket = self.freeze_save(request)?;
        if self.form.warnings().next().is_some() {
            self.cancel_save(request);
            return Err(BricksError::invalid("settings.confirm_warnings"));
        }
        self.deliver_save(ticket, false)
    }

    /// <summary>凍結確認前的資料。尚有組字、搜尋、驗證、外部錯誤或未結案操作時不會取得新槽。</summary>
    pub fn freeze_save(&mut self, request: RequestId) -> Result<SaveTicket, BricksError> {
        if self.save_slot.is_busy() || self.pending_snapshot.is_some() {
            return Err(BricksError::action_busy("settings.save_in_flight"));
        }
        if !request.is_valid() || request <= self.last_save {
            return Err(BricksError::stale("settings.request_reused"));
        }
        if self.form.is_composing() {
            return Err(BricksError::invalid("form.composing"));
        }
        if self.form.has_validating_fields() {
            return Err(BricksError::action_busy("form.validation_in_flight"));
        }
        if !self.is_dirty() {
            return Err(BricksError::invalid("settings.not_dirty"));
        }
        let station_generation = self
            .combobox
            .submission_generation()
            .ok_or_else(|| BricksError::quota("settings.station_generation"))?;
        if !self.combobox.can_submit() {
            return Err(BricksError::invalid("settings.station_unresolved"));
        }
        let name = self
            .form
            .field(FIELD_WORKSPACE_NAME)
            .ok_or_else(|| BricksError::stale("form.field_not_found"))?;
        if self.form.field(FIELD_STATION).is_none() {
            return Err(BricksError::stale("form.field_not_found"));
        }
        let validation = WorkspaceSettings::validate_name(&self.draft.name);
        if matches!(
            name.validation,
            FieldValidationState::Error { external: true, .. }
        ) {
            return Err(BricksError::invalid("form.has_errors"));
        }
        // 本機同步檢查不得抹除應用尚待使用者確認的警告。
        if validation.is_err() || !matches!(name.validation, FieldValidationState::Warning { .. }) {
            let ticket = self
                .form
                .begin_field_validation(FIELD_WORKSPACE_NAME, request)?;
            let state = match validation {
                Ok(()) => FieldValidationState::Valid,
                Err(error) => FieldValidationState::Error {
                    code: error.code,
                    external: false,
                },
            };
            if !self.form.apply_validation(ticket, state) {
                return Err(BricksError::stale("settings.invalid_validation"));
            }
            validation?;
        }
        // 先通過表單提交守門再啟動 ActionSlot，避免 begin_submission 失敗導致 save_slot 永久 Busy
        let review = self.form.freeze(self.save_slot.action, request)?;
        if let Err(err) = self.save_slot.activate(false, request) {
            let _ = self.form.abort_submission();
            return Err(err);
        }
        let ticket = SaveTicket {
            key: review.key(),
            mount: self.form.form_mount,
            request,
        };
        self.last_save = request;
        self.pending_snapshot = Some(PendingSave {
            ticket,
            review,
            value: self.draft.clone(),
            station_generation,
            appearance_edited: false,
        });
        Ok(ticket)
    }

    /// <summary>只在即將進入業務回呼時移交一次。過期候選立即釋放，不得用過期票取消另一筆提交。</summary>
    pub fn deliver_save(
        &mut self,
        ticket: SaveTicket,
        confirm_warnings: bool,
    ) -> Result<WorkspaceSettings, BricksError> {
        let pending = self
            .pending_snapshot
            .as_mut()
            .filter(|p| p.ticket == ticket && !p.review.dispatched())
            .ok_or_else(|| BricksError::stale("settings.stale_candidate"))?;
        if pending.appearance_edited
            || pending.value != self.draft
            || !self.combobox.can_submit()
            || Some(pending.station_generation) != self.combobox.submission_generation()
        {
            let error = self
                .form
                .check_review(&pending.review)
                .err()
                .unwrap_or_else(|| BricksError::stale("settings.draft_changed"));
            self.cancel_save(ticket.request);
            return Err(error);
        }
        // 使用同一份凍結記錄核對警告，不再另外保存一份可能分歧的交付狀態。
        if let Err(error) = self.form.dispatch_review(
            &mut pending.review,
            bricks_behavior::form::WarningPolicy::RequireConfirmation,
            confirm_warnings.then_some(ticket.key),
        ) {
            if error.code == "form.confirm_warnings" {
                return Err(BricksError::invalid("settings.confirm_warnings"));
            }
            self.cancel_save(ticket.request);
            return Err(error);
        }
        Ok(pending.value.clone())
    }

    /// <summary>跨回合回覆應保留完整票，避免舊掛載與新表單恰好使用相同請求號。</summary>
    pub fn settle_save(&mut self, ticket: SaveTicket, ok: bool) -> Result<bool, BricksError> {
        if !self
            .pending_snapshot
            .as_ref()
            .is_some_and(|p| p.ticket == ticket)
        {
            return Err(BricksError::stale("settings.stale_result"));
        }
        self.finish_save(ticket.request, ok)
    }

    /// <summary>同一掛載內結案儲存。成功僅更新該次快照至 baseline，保留儲存途中新增的草稿（設定 06 契約）。</summary>
    pub fn finish_save(&mut self, request: RequestId, ok: bool) -> Result<bool, BricksError> {
        let pending = self
            .pending_snapshot
            .as_ref()
            .filter(|p| {
                p.review.dispatched()
                    && p.ticket.request == request
                    && p.ticket.mount == self.form.form_mount
            })
            .ok_or_else(|| BricksError::stale("settings.stale_result"))?;
        let still_clean = self.form.complete_review(pending.ticket.key)?;
        self.save_slot.complete(request);
        if let Some(pending) = self.pending_snapshot.take()
            && ok
        {
            self.baseline = pending.value;
        }
        Ok(ok && still_clean && !self.is_dirty())
    }

    /// <summary>取消視窗持有的指定提交。舊請求不得解除新請求，已交付的業務工作由應用自行結案。</summary>
    pub fn cancel_save(&mut self, request: RequestId) -> bool {
        let Some(pending) = self
            .pending_snapshot
            .as_ref()
            .filter(|p| p.ticket.request == request)
        else {
            return false;
        };
        self.form.abort_review(pending.ticket.key);
        self.pending_snapshot = None;
        self.save_slot.cancel();
        true
    }

    /// <summary>撤銷畫面持有的全部票與組字，不執行寫入或改變基準。已交付工作的歸還由宿主處理。</summary>
    pub fn retire_interactions(&mut self) {
        self.form.set_composing(None);
        self.form.invalidate_pending();
        self.form.abort_submission();
        self.save_slot.cancel();
        self.pending_snapshot = None;
        self.combobox.unmount();
    }

    /// 明確放棄變更：還原至 baseline、清除全部欄位回饋與在途儲存，並同步回滾明暗與外觀預覽。
    pub fn discard_changes(&mut self) -> Result<(), BricksError> {
        let mut appearance = self.publisher.current().appearance;
        appearance.mode = self.baseline.mode;
        self.publisher.publish_with_appearance(
            &ThemeSpec {
                default_brand: self.baseline.brand,
                default_surface: self.baseline.surface,
                default_radius: self.baseline.radius,
                default_density: self.baseline.density,
                ..ThemeSpec::default()
            },
            appearance,
        )?;
        self.restore_fields_after_publication()
    }

    /// <summary>同步或分階段發布基準外觀後，才還原欄位與撤銷舊票。</summary>
    pub fn restore_fields_after_publication(&mut self) -> Result<(), BricksError> {
        // 先核對兩欄，避免還原到一半才發現編輯器已卸載。
        for key in [FIELD_WORKSPACE_NAME, FIELD_STATION] {
            if self.form.field(key).is_none() {
                return Err(BricksError::stale("form.field_not_found"));
            }
        }
        self.retire_interactions();
        for (key, changed) in [
            (FIELD_WORKSPACE_NAME, self.draft.name != self.baseline.name),
            (
                FIELD_STATION,
                self.draft.station_id != self.baseline.station_id,
            ),
        ] {
            if changed {
                self.form.record_edit(key)?;
            } else {
                self.form.clear_feedback(key)?;
            }
        }
        self.draft = self.baseline.clone();
        self.combobox = ComboboxEngine::new(self.baseline.station_id);
        Ok(())
    }

    /// <summary>以穩定鍵接收指標選擇，與鍵盤確認共用欄位編輯版次。</summary>
    pub fn select_station(&mut self, id: u64) -> Result<(), BricksError> {
        let index = STATIONS
            .iter()
            .position(|station| station.id == id && station.enabled)
            .ok_or_else(|| BricksError::invalid("settings.invalid_station"))?;
        let mut candidate = self.combobox;
        if !matches!(
            candidate.select_index(&STATIONS, index),
            ComboboxDecision::Accepted { .. }
        ) {
            return Err(BricksError::invalid("settings.station_composing"));
        }
        if self.draft.station_id != id {
            self.form.record_edit(FIELD_STATION)?;
        } else if self.form.field(FIELD_STATION).is_none() {
            return Err(BricksError::stale("form.field_not_found"));
        }
        self.draft.station_id = id;
        self.combobox = candidate;
        Ok(())
    }

    /// 便捷操作：在組合框中接受目前活動項並同步至草稿站點鍵與表單編輯版次。
    pub fn confirm_station(&mut self, filtered: &[ComboboxOption<'_>]) -> ComboboxDecision {
        let mut candidate = self.combobox;
        let decision = candidate.confirm_active(filtered);
        if let ComboboxDecision::Accepted { option_id } = decision {
            // 即使宿主誤把停用列標為啟用，也須以正式目錄再核對一次。
            if self.select_station(option_id).is_err() {
                return ComboboxDecision::BlockedDisabledOrEmpty;
            }
        }
        decision
    }
}

/* ==========================================================================
應用二：紀錄瀏覽器（MVU Model）
========================================================================== */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordViewMode {
    List,
    CardGrid,
    Table,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrintRecord {
    pub id: u32,
    pub title: &'static str,
    pub owner: &'static str,
    pub station_id: u64,
    pub eligible: bool,
}

pub const RECORD_FIXTURES: [PrintRecord; 14] = [
    PrintRecord {
        id: 2418,
        title: "潮汐誌・冬季刊",
        owner: "林知予",
        station_id: 8,
        eligible: true,
    },
    PrintRecord {
        id: 2417,
        title: "山徑散步地圖",
        owner: "陳宇安",
        station_id: 0,
        eligible: true,
    },
    PrintRecord {
        id: 2416,
        title: "珊瑚展覽海報",
        owner: "葉晨",
        station_id: 7,
        eligible: true,
    },
    PrintRecord {
        id: 2415,
        title: "月光劇場節目單",
        owner: "江語禾",
        station_id: 8,
        eligible: true,
    },
    PrintRecord {
        id: 2414,
        title: "果嶼咖啡包裝卡",
        owner: "林知予",
        station_id: 0,
        eligible: false,
    },
    PrintRecord {
        id: 2413,
        title: "海岸線攝影集",
        owner: "許澄",
        station_id: 7,
        eligible: true,
    },
    PrintRecord {
        id: 2412,
        title: "冬日市集明信片",
        owner: "洪郁庭",
        station_id: 0,
        eligible: true,
    },
    PrintRecord {
        id: 2411,
        title: "松林步道指南",
        owner: "葉晨",
        station_id: 8,
        eligible: true,
    },
    PrintRecord {
        id: 2410,
        title: "珊瑚展覽邀請卡",
        owner: "葉晨",
        station_id: 7,
        eligible: true,
    },
    PrintRecord {
        id: 2409,
        title: "月光劇場票券",
        owner: "江語禾",
        station_id: 8,
        eligible: true,
    },
    PrintRecord {
        id: 2408,
        title: "果嶼咖啡菜單",
        owner: "林知予",
        station_id: 0,
        eligible: true,
    },
    PrintRecord {
        id: 2407,
        title: "夜航音樂會海報",
        owner: "陳宇安",
        station_id: 7,
        eligible: false,
    },
    PrintRecord {
        id: 2406,
        title: "潮汐誌・秋季刊",
        owner: "林知予",
        station_id: 8,
        eligible: true,
    },
    PrintRecord {
        id: 2405,
        title: "南境旅行手冊",
        owner: "許澄",
        station_id: 0,
        eligible: true,
    },
];

#[derive(Debug)]
pub struct RecordsModel {
    pub store: ListStore<u32, 32>,
    pub view_mode: RecordViewMode,
    pub page: usize,
    pub page_size: usize,
    pub newest_first: bool,
    pub(crate) ordered: [PrintRecord; RECORD_FIXTURES.len()],
    pub(crate) matched: usize,
    pub(crate) table: crate::record_table::RecordGrid,
    pub(crate) filters: crate::RecordFilters,
}

impl RecordsModel {
    pub fn new(collection: CollectionId) -> Result<Self, BricksError> {
        let mut store = ListStore::new(collection);
        let mut pairs = [(0u32, false); 14];
        let mut order = [0u32; 14];
        for (i, rec) in RECORD_FIXTURES.iter().enumerate() {
            pairs[i] = (rec.id, rec.eligible);
            order[i] = rec.id;
        }
        store.publish_collection(&pairs)?;
        store.publish_order(&order)?;
        Ok(Self {
            store,
            view_mode: RecordViewMode::List,
            page: 0,
            page_size: 6,
            newest_first: true,
            table: crate::record_table::initial_grid(RECORD_FIXTURES.len())?,
            ordered: RECORD_FIXTURES,
            matched: RECORD_FIXTURES.len(),
            filters: crate::RecordFilters::default(),
        })
    }

    /// <summary>切換列表、卡片網格或表格檢視，不影響集合、順序或選取鍵。</summary>
    pub fn set_view_mode(&mut self, mode: RecordViewMode) {
        self.view_mode = mode;
    }

    pub(crate) fn effective_page_size(&self) -> usize {
        self.page_size.clamp(1, 6)
    }

    pub fn current_page_keys(&self) -> [u32; 6] {
        let mut out = [0u32; 6];
        for (slot, row) in self.current_page_slice().0.iter().enumerate() {
            out[slot] = row.id;
        }
        out
    }

    /// <summary>依已發布的欄位與編號排序零配置填寫本頁顯示紀錄，確保顯示列與 `current_page_keys()` 嚴格一致。</summary>
    pub fn current_page_records(&self, out: &mut [PrintRecord; 6]) -> usize {
        let (rows, count) = self.current_page_slice();
        out[..count].copy_from_slice(rows);
        count
    }

    /// <summary>列、選取鍵與表頭共用同一段已發布順序，避免反向排序或搜尋後錯列。</summary>
    pub fn current_page_slice(&self) -> (&[PrintRecord], usize) {
        let ps = self.effective_page_size();
        let start = self.page.saturating_mul(ps).min(self.matched);
        let end = start.saturating_add(ps).min(self.matched);
        (&self.ordered[start..end], end - start)
    }

    /// <summary>沒有結果時保留第一頁空態。</summary>
    pub fn page_count(&self) -> usize {
        self.matched.div_ceil(self.effective_page_size()).max(1)
    }

    /// <summary>將十進位編號寫入固定十位元組緩衝，避免每筆搜尋都建立字串。</summary>
    fn id_matches(mut id: u32, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let mut bytes = [0u8; 10];
        let mut start = bytes.len();
        loop {
            start -= 1;
            bytes[start] = b'0' + (id % 10) as u8;
            id /= 10;
            if id == 0 {
                break;
            }
        }
        bytes[start..]
            .windows(query.len())
            .any(|part| part == query.as_bytes())
    }

    /// <summary>搜尋只變更可見順序，不會移除集合中的頁外選取。</summary>
    pub fn filter(&mut self, query: &str) -> Result<(), BricksError> {
        self.apply_filters(query, self.filters)
    }

    /// <summary>正式搜尋與放寬建議共用同一個文字判斷。</summary>
    fn matches_text(row: PrintRecord, query: &str) -> bool {
        query.is_empty()
            || row.title.contains(query)
            || row.owner.contains(query)
            || Self::id_matches(row.id, query)
            // 快速複製的完整編號可直接貼回搜尋，也接受小寫前綴。
            || (query.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("PK-"))
                && row.info().is_some_and(|info|info.code[3..].starts_with(&query[3..])))
    }

    /// <summary>從完整印件簿計算放寬結果，包含其他頁和停用列，但不影響其匯出資格。</summary>
    pub fn search_counts(&self, query: &str) -> crate::SearchCounts<4> {
        let mut counts = crate::SearchCounts::default();
        for row in RECORD_FIXTURES {
            counts.record(
                Self::matches_text(row, query.trim()),
                self.filters.passes(row),
            );
        }
        counts
    }

    /// <summary>搜尋和條件在同一輪驗證順序，接受後才更新正式條件與頁碼。空結果仍保留頁外選取。</summary>
    pub fn apply_filters(
        &mut self,
        query: &str,
        filters: crate::RecordFilters,
    ) -> Result<(), BricksError> {
        let query = query.trim();
        let mut ordered = RECORD_FIXTURES;
        let mut len = 0;
        for row in RECORD_FIXTURES {
            if !filters.accepts(row) {
                continue;
            }
            if Self::matches_text(row, query) {
                ordered[len] = row;
                len += 1;
            }
        }
        crate::record_table::order_rows(&mut ordered[..len], &self.table, self.newest_first);
        self.publish_rows(ordered, len)?;
        self.filters = filters;
        Ok(())
    }

    /// <summary>先通過資料層鍵驗證，再同步畫面與頁碼。</summary>
    pub(crate) fn publish_rows(
        &mut self,
        rows: [PrintRecord; RECORD_FIXTURES.len()],
        len: usize,
    ) -> Result<(), BricksError> {
        let keys = rows.map(|row| row.id);
        self.store.publish_order(&keys[..len])?;
        // 改條件後可能恰好保留相同排列，但回第一頁仍需放下上一頁的範圍起點。
        self.store.clear_anchor();
        self.ordered = rows;
        self.matched = len;
        self.page = 0;
        Ok(())
    }

    pub fn header_state(&self) -> HeaderCheckState {
        let keys = self.current_page_keys();
        let (_, len) = self.current_page_slice();
        self.store.header_check_state(&keys[..len])
    }

    pub fn select_current_page(&mut self, checked: bool) {
        let keys = self.current_page_keys();
        let (_, len) = self.current_page_slice();
        self.store
            .select_scope(SelectionScope::CurrentPage, &keys[..len], checked);
    }

    /// <summary>切回編號排序，清除表格的額外條件，讓列表和卡片使用同一份順序。</summary>
    pub fn toggle_sort(&mut self) -> Result<(), BricksError> {
        let mut grid = self.table.clone();
        grid.clear_sorts();
        self.commit_grid(grid, !self.newest_first)
    }

    /// <summary>以相同的範圍凍結跨頁匯出。只有確認時消耗提議才可取得檔案交付目標。</summary>
    pub fn request_export(&mut self) -> Result<SelectionAction<u32, 32>, BricksError> {
        let keys = self.current_page_keys();
        let count = self.current_page_slice().1;
        self.store.prepare_selection_action(
            ActionId::try_from(57)?,
            SelectionScope::All,
            &keys[..count],
        )
    }

    /// <summary>核對原列表、資料和選取。確認畫面中的頁外筆數變更也要重新提問。</summary>
    pub fn confirm_export(
        &self,
        action: SelectionAction<u32, 32>,
    ) -> Result<SelectionActionTicket<u32, 32>, BricksError> {
        let ticket = self
            .store
            .deliver_selection_action(action, ActionId::try_from(57)?, &[])?;
        if ticket != self.prepare_export() {
            return Err(BricksError::stale("records.stale_ticket"));
        }
        Ok(ticket)
    }

    /// <summary>供畫面推導統計，摘要本身不具有交付資格。</summary>
    pub fn prepare_export(&self) -> SelectionActionTicket<u32, 32> {
        let keys = self.current_page_keys();
        let (_, len) = self.current_page_slice();
        self.store.prepare_action_ticket(&keys[..len])
    }
}
