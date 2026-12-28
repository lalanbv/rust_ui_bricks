//! 視窗級原子主題發布器（`Stable → Preparing → Committing → Stable`，INV-03、INV-10、INV-24）。

use std::sync::Arc;

use bricks_tokens::{
    AppearanceInput, BricksError, EnvironmentRevision, IdAllocator, MotionPreset, MotionSpec,
    PublicationId, ScopeId, SemanticTone, TextRoleSpec, TypographyRole,
};

use crate::theme::{
    AssembledBadgeStyle, AssembledButtonStyle, AssembledControlStyle, AssembledFieldStyle,
    AssembledOverlayStyle, AssembledStyle, AssembledSurfaceStyle, ResolvedSnapshot, StyleQuery,
    ThemeSpec,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishHealth {
    Healthy,
    EnvironmentStale,
    Degraded,
}

/// <summary>視窗目前生效的不可變發布記錄，同輪所有部位讀取同一 `PublicationId`。</summary>
#[derive(Clone, Debug)]
pub struct PublishedTheme {
    pub publication_id: PublicationId,
    pub environment_revision: EnvironmentRevision,
    pub appearance: AppearanceInput,
    pub snapshot: Arc<ResolvedSnapshot>,
}

impl PublishedTheme {
    /// 熱路徑 0GC 元件樣式查詢（只讀借用不可變快照）。
    pub fn query(&self, q: StyleQuery) -> AssembledStyle {
        self.snapshot.query(q, self.appearance)
    }

    /// 輕量 0GC 單一按鈕樣式查詢（不複製整份色盤）。
    pub fn query_button(&self, q: StyleQuery) -> AssembledButtonStyle {
        self.snapshot.query_button(q, self.appearance)
    }

    /// 輕量 0GC 單一輸入欄位樣式查詢（不複製整份色盤）。
    pub fn query_field(&self, q: StyleQuery) -> AssembledFieldStyle {
        self.snapshot.query_field(q, self.appearance)
    }

    pub fn query_surface(&self, scope: Option<ScopeId>) -> AssembledSurfaceStyle {
        self.snapshot.query_surface(scope, self.appearance)
    }

    pub fn query_control(
        &self,
        scope: Option<ScopeId>,
        selected: bool,
        disabled: bool,
        focus_visible: bool,
    ) -> AssembledControlStyle {
        self.snapshot
            .query_control(scope, selected, disabled, focus_visible, self.appearance)
    }

    pub fn query_overlay(&self, scope: Option<ScopeId>) -> AssembledOverlayStyle {
        self.snapshot.query_overlay(scope, self.appearance)
    }

    pub fn query_badge(&self, scope: Option<ScopeId>, tone: SemanticTone) -> AssembledBadgeStyle {
        self.snapshot.query_badge(scope, tone, self.appearance)
    }

    /// 0GC 排版角色規格查詢（自動依 `appearance.scale_percent` 縮放）。
    pub fn query_typography(&self, role: TypographyRole) -> TextRoleSpec {
        self.snapshot.query_typography(role, self.appearance)
    }

    /// 0GC 動效規格查詢（自動依 `appearance.reduced_motion` 收斂時長）。
    pub fn query_motion(&self, preset: MotionPreset) -> MotionSpec {
        self.snapshot.query_motion(preset, self.appearance)
    }
}

/// <summary>兩階段發布之預備候選票證（失敗或取消不影響目前穩定版）。</summary>
#[derive(Clone, Debug)]
pub struct PreparedPublication {
    owner: Arc<()>,
    candidate_id: PublicationId,
    appearance: AppearanceInput,
    snapshot: Arc<ResolvedSnapshot>,
}

impl PreparedPublication {
    /// <summary>提供宿主測試安裝的唯讀快照。此步驟不改動發布器的穩定版本。</summary>
    pub fn preview(&self) -> PublishedTheme {
        PublishedTheme {
            publication_id: self.candidate_id,
            environment_revision: self.appearance.revision,
            appearance: self.appearance,
            snapshot: Arc::clone(&self.snapshot),
        }
    }

    pub const fn publication_id(&self) -> PublicationId {
        self.candidate_id
    }

    pub fn snapshot(&self) -> &ResolvedSnapshot {
        &self.snapshot
    }
}

/// <summary>單一視窗寫入者的主題發布控制器：候選失敗保留穩定版，回復亦產生新 `PublicationId`。</summary>
#[derive(Debug)]
pub struct ThemePublisher {
    // 不同發布器可共用同一快取快照。獨立識別隨票存活，即使原發布器銷毀也不會碰撞。
    owner: Arc<()>,
    pub_alloc: IdAllocator,
    env_alloc: IdAllocator,
    stable: PublishedTheme,
    previous_stable: Option<Arc<ResolvedSnapshot>>,
    // 各視窗獨立配號。除序號外還須比對同一份候選，避免同號跨窗互換。
    pending_candidate: Option<PreparedPublication>,
    health: PublishHealth,
}

impl ThemePublisher {
    /// 以初始 `ThemeSpec` 建立已驗證的穩定發布。
    pub fn new(initial: &ThemeSpec) -> Result<Self, BricksError> {
        Self::with_allocators(initial, IdAllocator::new(), IdAllocator::new())
    }

    /// 供配額耗盡測試注入受限配置器。
    pub fn with_allocators(
        initial: &ThemeSpec,
        mut pub_alloc: IdAllocator,
        mut env_alloc: IdAllocator,
    ) -> Result<Self, BricksError> {
        if pub_alloc.is_exhausted() {
            return Err(BricksError::quota("pub.exhausted"));
        }
        if env_alloc.is_exhausted() {
            return Err(BricksError::quota("env.exhausted"));
        }
        let snapshot = Arc::new(ResolvedSnapshot::compile(initial)?);
        let pub_id = pub_alloc.next_id::<PublicationId>()?;
        let env_rev = env_alloc.next_id::<EnvironmentRevision>()?;
        let appearance = AppearanceInput::default_light(env_rev);
        Ok(Self {
            owner: Arc::new(()),
            pub_alloc,
            env_alloc,
            stable: PublishedTheme {
                publication_id: pub_id,
                environment_revision: env_rev,
                appearance,
                snapshot,
            },
            previous_stable: None,
            pending_candidate: None,
            health: PublishHealth::Healthy,
        })
    }

    pub fn current(&self) -> &PublishedTheme {
        &self.stable
    }

    pub const fn health(&self) -> PublishHealth {
        self.health
    }

    pub const fn has_pending_preparation(&self) -> bool {
        self.pending_candidate.is_some()
    }

    fn alloc_publication_id(&mut self) -> Result<PublicationId, BricksError> {
        match self.pub_alloc.next_id::<PublicationId>() {
            Ok(id) => Ok(id),
            Err(err) => {
                self.health = PublishHealth::Degraded;
                Err(err)
            }
        }
    }

    fn alloc_env_revision(&mut self) -> Result<EnvironmentRevision, BricksError> {
        match self.env_alloc.next_id::<EnvironmentRevision>() {
            Ok(rev) => Ok(rev),
            Err(err) => {
                self.health = PublishHealth::Degraded;
                Err(err)
            }
        }
    }

    /// 階段一（Preparing）：先行編譯驗證候選並預留新 `PublicationId`，不影響現行穩定發布。
    pub fn prepare_spec(&mut self, spec: &ThemeSpec) -> Result<PreparedPublication, BricksError> {
        self.prepare_with_appearance(spec, self.stable.appearance)
    }

    /// <summary>共同凍結主題和系統外觀，取消候選不回收已經送給宿主的版次。</summary>
    pub fn prepare_with_appearance(
        &mut self,
        spec: &ThemeSpec,
        mut appearance: AppearanceInput,
    ) -> Result<PreparedPublication, BricksError> {
        if self.pending_candidate.is_some() {
            return Err(BricksError::action_busy("pub.prepare_in_progress"));
        }
        if self.pub_alloc.is_exhausted() {
            self.health = PublishHealth::Degraded;
            return Err(BricksError::quota("pub.exhausted"));
        }
        let snapshot = Arc::new(ResolvedSnapshot::compile(spec)?);
        // 呼叫端傳入的外觀版次不可用於定址，統一由目前發布器配發。
        appearance.revision = if appearance != self.stable.appearance {
            self.alloc_env_revision()?
        } else {
            self.stable.environment_revision
        };
        let candidate_id = self.alloc_publication_id()?;
        let prepared = PreparedPublication {
            owner: Arc::clone(&self.owner),
            appearance,
            candidate_id,
            snapshot,
        };
        self.pending_candidate = Some(prepared.clone());
        Ok(prepared)
    }

    /// <summary>所有票據操作共用同一組身分條件，禁止同號且共用快照的另一扇視窗干預。</summary>
    fn owns_candidate(&self, prepared: &PreparedPublication) -> bool {
        self.pending_candidate.as_ref().is_some_and(|pending| {
            pending.candidate_id == prepared.candidate_id
                && Arc::ptr_eq(&pending.owner, &prepared.owner)
                && Arc::ptr_eq(&pending.snapshot, &prepared.snapshot)
        })
    }

    /// 階段二（Committing → Stable）：原子提交預備完成的候選快照。
    pub fn commit_prepared(
        &mut self,
        prepared: PreparedPublication,
    ) -> Result<PublicationId, BricksError> {
        if !self.owns_candidate(&prepared) {
            return Err(BricksError::stale("pub.stale_prepared_candidate"));
        }
        self.pending_candidate = None;
        let prev = Arc::clone(&self.stable.snapshot);
        self.previous_stable = Some(prev);
        self.stable.appearance = prepared.appearance;
        self.stable.environment_revision = prepared.appearance.revision;
        self.stable.snapshot = prepared.snapshot;
        self.stable.publication_id = prepared.candidate_id;
        if self.health == PublishHealth::EnvironmentStale {
            self.health = PublishHealth::Healthy;
        }
        Ok(prepared.candidate_id)
    }

    /// <summary>只保留最新的準備要求。取代後舊回覆一律過期，新主題編譯失敗也不會恢復舊票。</summary>
    pub fn prepare_latest(
        &mut self,
        spec: &ThemeSpec,
        appearance: AppearanceInput,
    ) -> Result<PreparedPublication, BricksError> {
        self.pending_candidate = None;
        self.prepare_with_appearance(spec, appearance)
    }

    /// <summary>核對此次宿主實際合成的文字與底色。舊量測不消耗現行票，當次無法證明對比時取消候選。</summary>
    pub fn commit_projected(
        &mut self,
        prepared: &PreparedPublication,
        measured: &PublishedTheme,
        text_pairs: &[(bricks_tokens::Color, bricks_tokens::Color)],
    ) -> Result<PublicationId, BricksError> {
        if !self.owns_candidate(prepared)
            || measured.publication_id != prepared.candidate_id
            || measured.environment_revision != prepared.appearance.revision
            || measured.appearance != prepared.appearance
            || !Arc::ptr_eq(&measured.snapshot, &prepared.snapshot)
        {
            return Err(BricksError::stale("pub.stale_projection"));
        }
        if text_pairs.is_empty()
            || text_pairs.iter().any(|(fg, bg)| {
                fg.meets_contrast_on(*bg, bricks_tokens::ContrastThreshold::Text) != Some(true)
            })
        {
            self.pending_candidate = None;
            return Err(BricksError::contrast("pub.projected_text"));
        }
        self.commit_prepared(prepared.clone())
    }

    /// <summary>多視窗持有候選票時，必須同時比對序號及快照來源。</summary>
    pub fn cancel_prepared(&mut self, prepared: &PreparedPublication) -> bool {
        if !self.owns_candidate(prepared) {
            return false;
        }
        self.pending_candidate = None;
        true
    }

    /// <summary>原生節點已被改動時作廢失敗的候選，為最後一次正常快照簽發一張新票。宿主回復成功後才可提交。</summary>
    /// 以原快照重建，避免把失敗的內容放入回復歷史。配額不足或重裝失敗時，呼叫端須隔離該視窗。
    pub fn prepare_recovery(
        &mut self,
        rejected: &PreparedPublication,
    ) -> Result<PreparedPublication, BricksError> {
        if !self.cancel_prepared(rejected) {
            return Err(BricksError::stale("pub.stale_prepared_candidate"));
        }
        let mut appearance = self.stable.appearance;
        // 宿主可能已經看過新的環境版次。回復原本的外觀時也不得將環境識別倒退。
        if rejected.appearance.revision != appearance.revision {
            appearance.revision = self.alloc_env_revision()?;
        }
        let prepared = PreparedPublication {
            owner: Arc::clone(&self.owner),
            candidate_id: self.alloc_publication_id()?,
            appearance,
            snapshot: Arc::clone(&self.stable.snapshot),
        };
        self.pending_candidate = Some(prepared.clone());
        Ok(prepared)
    }

    /// 中止預備階段（保留現行穩定版不變）。
    pub fn abort_prepared(&mut self, candidate_id: PublicationId) -> bool {
        if self
            .pending_candidate
            .as_ref()
            .map(PreparedPublication::publication_id)
            == Some(candidate_id)
        {
            self.pending_candidate = None;
            true
        } else {
            false
        }
    }

    /// 單步準備並原子提交新主題候選。若配額耗盡或對比失敗，穩定發布完全不變（INV-10）。
    pub fn publish_spec(&mut self, spec: &ThemeSpec) -> Result<PublicationId, BricksError> {
        if self.pub_alloc.is_exhausted() {
            self.health = PublishHealth::Degraded;
            return Err(BricksError::quota("pub.exhausted"));
        }
        let candidate = Arc::new(ResolvedSnapshot::compile(spec)?);
        self.publish_snapshot(candidate)
    }

    /// 直接原子提交已編譯／快取的不可變快照（避免重複編譯）。
    pub fn publish_snapshot(
        &mut self,
        snapshot: Arc<ResolvedSnapshot>,
    ) -> Result<PublicationId, BricksError> {
        if self.pub_alloc.is_exhausted() {
            self.health = PublishHealth::Degraded;
            return Err(BricksError::quota("pub.exhausted"));
        }
        let next_id = self.alloc_publication_id()?;
        let prev = Arc::clone(&self.stable.snapshot);
        self.previous_stable = Some(prev);
        self.stable.snapshot = snapshot;
        self.stable.publication_id = next_id;
        self.pending_candidate = None;
        if self.health == PublishHealth::EnvironmentStale {
            self.health = PublishHealth::Healthy;
        }
        Ok(next_id)
    }

    /// 系統外觀環境變更（例如強制色、高對比、明暗或縮放）：推進 `EnvironmentRevision`，
    /// 系統強制色先標記 `EnvironmentStale` 直到新發布完成（INV-24）。
    pub fn update_appearance(
        &mut self,
        mut next_appearance: AppearanceInput,
    ) -> Result<EnvironmentRevision, BricksError> {
        let rev = self.alloc_env_revision()?;
        self.pending_candidate = None;
        next_appearance.revision = rev;
        let changed = self
            .stable
            .appearance
            .visual_presentation_differs(&next_appearance);
        self.stable.appearance = next_appearance;
        self.stable.environment_revision = rev;
        if changed && self.health != PublishHealth::Degraded {
            self.health = PublishHealth::EnvironmentStale;
        }
        Ok(rev)
    }

    /// 原子更新外觀並視需要簽發新 `PublicationId`（滿足 TH-27：視覺呈現改變走新發布）。
    pub fn publish_appearance(
        &mut self,
        mut next_appearance: AppearanceInput,
    ) -> Result<(PublicationId, EnvironmentRevision), BricksError> {
        // 系統可能已經先套用強制色。即使新的輸入與最近觀察相等，待驗的呈現仍需新發布號。
        let visual_changed = self.health == PublishHealth::EnvironmentStale
            || self
                .stable
                .appearance
                .visual_presentation_differs(&next_appearance);
        if self.env_alloc.is_exhausted() {
            self.health = PublishHealth::Degraded;
            return Err(BricksError::quota("env.exhausted"));
        }
        if visual_changed && self.pub_alloc.is_exhausted() {
            self.health = PublishHealth::Degraded;
            return Err(BricksError::quota("pub.exhausted"));
        }
        let rev = self.alloc_env_revision()?;
        next_appearance.revision = rev;
        let pub_id = if visual_changed {
            self.alloc_publication_id()?
        } else {
            self.stable.publication_id
        };
        self.pending_candidate = None;
        self.stable.appearance = next_appearance;
        self.stable.environment_revision = rev;
        self.stable.publication_id = pub_id;
        if self.health == PublishHealth::EnvironmentStale {
            self.health = PublishHealth::Healthy;
        }
        Ok((pub_id, rev))
    }

    /// <summary>同步替換主題與外觀。還原設定時只發布一版，配額或編譯失敗保留原版。</summary>
    pub fn publish_with_appearance(
        &mut self,
        spec: &ThemeSpec,
        mut appearance: AppearanceInput,
    ) -> Result<PublicationId, BricksError> {
        let snapshot = Arc::new(ResolvedSnapshot::compile(spec)?);
        if self.pub_alloc.is_exhausted() || self.env_alloc.is_exhausted() {
            self.health = PublishHealth::Degraded;
            return Err(BricksError::quota("pub.appearance_exhausted"));
        }
        appearance.revision = self.alloc_env_revision()?;
        let id = self.publish_snapshot(snapshot)?;
        self.stable.environment_revision = appearance.revision;
        self.stable.appearance = appearance;
        Ok(id)
    }

    /// 明確回復至上一份已知穩定快照；回復同樣建立全新 `PublicationId` 並交換前後快照（INV-10）。
    /// 若配置器已耗盡進入 `Degraded`，不會錯誤清除降級健康狀態。
    pub fn rollback(&mut self) -> Result<PublicationId, BricksError> {
        let Some(prev) = self.previous_stable.take() else {
            return Err(BricksError::invalid("pub.no_previous"));
        };
        let next_id = match self.alloc_publication_id() {
            Ok(id) => id,
            Err(err) => {
                self.previous_stable = Some(prev);
                return Err(err);
            }
        };
        let current = Arc::clone(&self.stable.snapshot);
        self.pending_candidate = None;
        self.stable.snapshot = prev;
        self.stable.publication_id = next_id;
        self.previous_stable = Some(current);
        if self.health == PublishHealth::EnvironmentStale {
            self.health = PublishHealth::Healthy;
        }
        Ok(next_id)
    }
}
