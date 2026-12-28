//! 需要等待外部繪製確認的宿主使用此介面。同步控制項維持原有的單回合路徑。
use super::*;
use bricks_components::apps::WorkspaceSettings;
use bricks_resolve::PreparedPublication;
use std::sync::Arc;
mod native;
pub use native::NativeResult;

/// <summary>僅由建立者持有候選。動作和發行快照一起消耗，外部不能更換動作。</summary>
#[derive(Debug)]
pub struct VisualUpdate {
    action: Action,
    proposal: Arc<PreparedPublication>,
    spec: ThemeSpec,
}

impl VisualUpdate {
    /// <summary>尚未交付前只供安裝，不可作為儲存的業務值。</summary>
    pub fn preview(&self) -> PublishedTheme {
        self.proposal.preview()
    }

    /// <summary>與候選一致的編譯來源，可為宿主產生快照識別。</summary>
    pub fn spec(&self) -> &ThemeSpec {
        &self.spec
    }
}

impl Workbench {
    /// <summary>為兩種應用取出同一視窗的發布器。</summary>
    fn visual_publisher(&mut self) -> &mut ThemePublisher {
        match self.screen {
            Screen::Settings => &mut self.settings.publisher,
            Screen::Records => &mut self.record_theme,
        }
    }

    /// <summary>桌面範例只使用根節點的預設品牌、表面、圓角和間距。</summary>
    pub fn current_spec(&self) -> ThemeSpec {
        let draft = &self.settings.draft;
        match self.screen {
            Screen::Settings => ThemeSpec {
                default_brand: draft.brand,
                default_surface: draft.surface,
                default_radius: draft.radius,
                default_density: draft.density,
                ..ThemeSpec::default()
            },
            Screen::Records => {
                if let Some(style) = self.record_style.as_ref() {
                    Self::record_spec(style)
                } else {
                    ThemeSpec {
                        default_brand: BrandPreset::Clay,
                        default_surface: SurfaceStyle::Bento,
                        ..ThemeSpec::default()
                    }
                }
            }
        }
    }

    /// <summary>還原品牌與幾何設定時沿用主題發布器，保留同一視窗的世代和輸入票據檢查。</summary>
    fn record_spec(saved: &WorkspaceSettings) -> ThemeSpec {
        ThemeSpec {
            default_brand: saved.brand,
            default_surface: saved.surface,
            default_radius: saved.radius,
            default_density: saved.density,
            ..ThemeSpec::default()
        }
    }

    /// <summary>紀錄宿主可明確選用同目錄的已存外觀。只在開窗時讀檔，找不到檔案就使用展廳預設。</summary>
    pub fn load_record_style(&mut self) -> Result<(), BricksError> {
        if self.screen != Screen::Records {
            return Err(BricksError::invalid("records.screen"));
        }
        let saved = storage::load(&self.directory)?;
        self.sync_record_style(saved.as_ref())
    }

    /// <summary>內嵌頁可從工作區取得正式外觀，無需重建資料或存取磁碟。重複套用不會重設暫時明暗選擇。</summary>
    pub fn sync_record_style(
        &mut self,
        saved: Option<&WorkspaceSettings>,
    ) -> Result<(), BricksError> {
        if self.screen != Screen::Records
            || self.overlay_open()
            || !self.accepts_input()
            || self.native_busy
            || self.pending_visual.is_some()
            || self.settings.form.is_composing()
        {
            return Err(BricksError::stale("records.appearance"));
        }
        let fallback;
        let settings = match saved {
            Some(settings) => settings,
            None => {
                fallback = WorkspaceSettings {
                    brand: BrandPreset::Frost,
                    surface: SurfaceStyle::Bento,
                    radius: RadiusScale::Soft,
                    ..WorkspaceSettings::default()
                };
                &fallback
            }
        };
        WorkspaceSettings::validate_name(&settings.name)?;
        if self.record_style.as_ref() == Some(settings) {
            return Ok(());
        }
        let mut appearance = self.theme().appearance;
        appearance.mode = settings.mode;
        let candidate = self
            .record_theme
            .prepare_with_appearance(&Self::record_spec(settings), appearance)?;
        self.record_theme.commit_prepared(candidate)?;
        self.record_style = Some(settings.clone());
        Ok(())
    }

    /// <summary>取得上次成功套用的工作區設定。暫時明暗以當前發布值為準。</summary>
    pub fn record_style(&self) -> Option<&WorkspaceSettings> {
        self.record_style.as_ref()
    }

    /// <summary>只準備影響外觀的操作。一般編輯和業務寫入由原始命令路徑處理。</summary>
    pub fn prepare_visual(&mut self, action: Action) -> Result<Option<VisualUpdate>, BricksError> {
        if !self.enabled(action) {
            return Err(BricksError::stale("visual.disabled"));
        }
        let mut spec = self.current_spec();
        let mut appearance = self.theme().appearance;
        match action {
            Action::Mode => {
                appearance.mode = match appearance.mode {
                    ThemeMode::Light => ThemeMode::Dark,
                    ThemeMode::Dark => ThemeMode::Light,
                };
            }
            Action::Brand(brand) => spec.default_brand = brand,
            Action::Surface(surface) => spec.default_surface = surface,
            Action::Radius(radius) => spec.default_radius = radius,
            Action::Density(density) => spec.default_density = density,
            Action::Reply(_, true) if self.screen == Screen::Settings => {
                let baseline = &self.settings.baseline;
                spec.default_brand = baseline.brand;
                spec.default_surface = baseline.surface;
                spec.default_radius = baseline.radius;
                spec.default_density = baseline.density;
                appearance.mode = baseline.mode;
            }
            _ => return Ok(None),
        }
        self.reclaim_visual();
        let proposal = Arc::new(
            self.visual_publisher()
                .prepare_with_appearance(&spec, appearance)?,
        );
        self.pending_visual = Some(Arc::clone(&proposal));
        Ok(Some(VisualUpdate {
            action,
            proposal,
            spec,
        }))
    }

    /// <summary>開啟新命令或預備外觀前，先回收已失去宿主的候選。</summary>
    pub(super) fn reclaim_visual(&mut self) {
        // 工作台與唯一可提交的 VisualUpdate 各持一份。只剩工作台時代表宿主已丟棄，
        // 或錯投到其他視窗而被拒。回收自己的票，不會用局部發布號去取消其他來源。
        if self
            .pending_visual
            .as_ref()
            .is_some_and(|p| Arc::strong_count(p) == 1)
        {
            self.clear_visual();
        }
    }

    /// <summary>只撤銷這個工作台親自建立且仍由發布器持有的候選。</summary>
    pub(super) fn clear_visual(&mut self) -> bool {
        if let Some(pending) = self.pending_visual.take() {
            return self.visual_publisher().cancel_prepared(&pending);
        }
        false
    }

    /// <summary>取消尚未公開的候選。核對指向的快照，拒絕跨窗同號票。</summary>
    pub fn abort_visual(&mut self, update: VisualUpdate) -> bool {
        self.pending_visual
            .as_ref()
            .is_some_and(|p| Arc::ptr_eq(p, &update.proposal))
            && self.clear_visual()
    }

    /// <summary>所有存活目標都已確認後，在單一寫入回合更新外觀和欄位。</summary>
    pub fn commit_visual(&mut self, update: VisualUpdate) -> Result<(), BricksError> {
        if !self.enabled(update.action) {
            self.abort_visual(update);
            return Err(BricksError::stale("visual.action"));
        }
        if !self
            .pending_visual
            .as_ref()
            .is_some_and(|p| Arc::ptr_eq(p, &update.proposal))
        {
            return Err(BricksError::stale("visual.candidate"));
        }
        self.pending_visual = None;
        let proposal =
            Arc::try_unwrap(update.proposal).map_err(|_| BricksError::stale("visual.owner"))?;
        // 與實際傳給各宿主的畫布和卡片文字配對核對。半透明合成及宿主強制色仍須在宿主另驗。
        let projected = proposal.preview();
        let surface = projected.query_surface(None);
        self.visual_publisher().commit_projected(
            &proposal,
            &projected,
            &[
                (surface.text, surface.canvas_background),
                (surface.text, surface.surface_background),
            ],
        )?;
        self.resume_input();
        self.notice.clear();
        if self.screen == Screen::Settings {
            if let Action::Reply(id, true) = update.action {
                self.prompts.finish(id, true)?;
                self.prompt = None;
                self.settings.restore_fields_after_publication()?;
                self.name
                    .reset(self.name.stamp(), &self.settings.draft.name)?;
                self.oversized_name = None;
                self.station_query.clear();
                self.notice = "已還原上次儲存的設定".into();
            } else {
                let draft = &mut self.settings.draft;
                draft.mode = self.settings.publisher.current().appearance.mode;
                draft.brand = update.spec.default_brand;
                draft.surface = update.spec.default_surface;
                draft.radius = update.spec.default_radius;
                draft.density = update.spec.default_density;
            }
        }
        self.report(Ok(()));
        Ok(())
    }
}

/// <summary>待回覆的欄位驗證。頁面只能傳回請求號，判定結果永遠由模型產生。</summary>
#[must_use]
pub struct NameCheck(
    bricks_behavior::ValidationTicket,
    [u8; bricks_behavior::text::TEXT_BYTES],
    usize,
);

impl std::fmt::Debug for NameCheck {
    /// <summary>不將凍結名稱寫入執行紀錄。</summary>
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("NameCheck").field(&self.0.request).finish()
    }
}

/// <summary>由工作者計算的名稱結論，必須交回原視窗核對。應用無法自行構造通過結果。</summary>
#[derive(Debug)]
#[must_use]
pub struct CheckedName(NameCheck, Result<(), BricksError>);

impl NameCheck {
    /// <summary>只讀取發出時凍結的完整文字，不持有視窗，也不在回覆時重新取樣草稿。</summary>
    pub fn evaluate(self) -> CheckedName {
        let result = std::str::from_utf8(&self.1[..self.2])
            .map_err(|_| BricksError::invalid("name.encoding"))
            .and_then(WorkspaceSettings::validate_name);
        CheckedName(self, result)
    }

    /// <summary>用於對外關聯請求。驗證票的其他維度僅由工作台持有。</summary>
    pub fn request(&self) -> RequestId {
        self.0.request
    }
}

impl Workbench {
    /// <summary>建立編輯器失焦後的驗證請求；容量以外的草稿沿用原有的完整提示。</summary>
    pub fn begin_name_check(&mut self) -> Result<Option<NameCheck>, BricksError> {
        if !self.accepts_input() {
            return Err(BricksError::stale("desktop.closing"));
        }
        if self.screen != Screen::Settings || self.oversized_name.is_some() || self.overlay_open() {
            return Ok(None);
        }
        use bricks_behavior::FieldValidationState as State;
        let key = bricks_components::apps::FIELD_WORKSPACE_NAME;
        if self.settings.form.is_composing()
            || self.settings.form.field(key).is_some_and(|f| {
                matches!(
                    f.validation,
                    State::Error { external: true, .. } | State::Warning { .. }
                )
            })
        {
            return Ok(None);
        }
        let bytes = self.settings.draft.name.as_bytes();
        let mut saved = [0; bricks_behavior::text::TEXT_BYTES];
        saved
            .get_mut(..bytes.len())
            .ok_or_else(|| BricksError::limit_exceeded("text.too_many_bytes"))?
            .copy_from_slice(bytes);
        let ticket = self
            .settings
            .form
            .begin_field_validation(key, self.ids.next_id()?)?;
        Ok(Some(NameCheck(ticket, saved, bytes.len())))
    }

    /// <summary>回覆只能結案原來的編輯，不可把舊結果填入重掛或已更動的欄位。</summary>
    pub fn finish_name_check(&mut self, check: NameCheck) -> bool {
        self.publish_name_check(check.evaluate())
    }

    /// <summary>回覆必須仍對應同一份正式值、掛載與版次。晚到的取消也只能釋放自己的位置。</summary>
    pub fn publish_name_check(&mut self, result: CheckedName) -> bool {
        use bricks_behavior::FieldValidationState;
        let CheckedName(check, valid) = result;
        if !self.accepts_input()
            || self.oversized_name.is_some()
            || self.settings.draft.name.as_bytes() != &check.1[..check.2]
        {
            self.cancel_name_check(check);
            return false;
        }
        let state = match valid {
            Ok(()) => FieldValidationState::Valid,
            Err(e) => FieldValidationState::Error {
                code: e.code,
                external: false,
            },
        };
        if !self.settings.form.apply_validation(check.0, state) {
            return false;
        }
        self.report(valid);
        true
    }

    /// <summary>整頁重載前撤銷未完驗證。若新驗證已建立，舊的撤銷也不能影響它。</summary>
    pub fn cancel_name_check(&mut self, check: NameCheck) -> bool {
        self.settings
            .form
            .apply_validation(check.0, bricks_behavior::FieldValidationState::Unknown)
    }
}
