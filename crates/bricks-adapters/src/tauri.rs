//! Tauri 跨程序橋接狀態機與信任邊界驗證器（對應規格 §8）。
//!
//! 實作：
//! - `on_page_load` 立即失效舊 `PageId`／`PageToken`。
//! - `Begin` 握手：32 位元組隨機挑戰＋32 位元組 `PageToken`＋目錄涵蓋政策（`AllowAdditiveCatalog` / `RequireFullCatalog`）。
//! - 單頁單掛載嚴格遞增 `sequence` 與 SHA-256 `payload_hash` 重送冪等／竄改拒絕。
//! - 可觀察過渡發布狀態機：`Stable → Preparing → Committing → AppliedAck → Stable`，重載進 `Recovering`。
//! - 受控白名單 CSS 變數清單生成（無 `eval`、無任意選擇器）。

use bricks_behavior::ManipulationEngine;
use bricks_components::{CapabilityRecord, HostKind};
mod form;
mod list;
mod overlays;
pub use overlays::PageOverlays;
mod preview;
use bricks_resolve::{
    CatalogCoveragePolicy, CatalogVersion, ComponentVariant, PublishedTheme, Sha256, StyleQuery,
};
use bricks_tokens::{
    BricksError, EnvironmentRevision, IdAllocator, MountId, PageId, PublicationId, WindowId,
};
pub use form::PageForm;
pub use list::{PageList, PageRow};
pub use preview::{DragPaint, DragStylePatch, DragVisual};

pub const TAURI_PROTOCOL_MAJOR: u32 = 1;
pub const TAURI_PROTOCOL_MINOR: u32 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TauriBridgePhase {
    Disconnected,
    Stable,
    Preparing,
    Committing,
    Recovering,
    Degraded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandshakeRequest {
    pub protocol_major: u32,
    pub protocol_minor: u32,
    pub frontend_catalog: CatalogVersion,
    pub client_challenge: [u8; 32],
    pub frontend_has_uncovered_entries: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandshakeResponse {
    pub page_id: PageId,
    pub page_token: [u8; 32],
    pub protocol_major: u32,
    pub protocol_minor: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BridgeMessageHeader {
    pub page_id: PageId,
    pub page_token: [u8; 32],
    pub window_id: WindowId,
    pub mount_id: MountId,
    pub sequence: u64,
    pub payload_hash: [u8; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageAccept {
    AcceptedNew,
    IdempotentReplay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MountSeqSlot {
    mount_id: MountId,
    last_sequence: u64,
    last_payload_hash: [u8; 32],
    alive: bool,
}

impl MountSeqSlot {
    const EMPTY: Self = Self {
        mount_id: MountId::INVALID,
        last_sequence: 0,
        last_payload_hash: [0u8; 32],
        alive: false,
    };
}

/// <summary>單一 Tauri WebView 視窗的跨程序橋接狀態機（固定容量、0GC 驗證）。</summary>
pub struct TauriBridge<const MAX_MOUNTS: usize> {
    capabilities: CapabilityRecord,
    window_id: WindowId,
    coverage_policy: CatalogCoveragePolicy,
    page_alloc: IdAllocator,
    phase: TauriBridgePhase,
    active_page: Option<(PageId, [u8; 32])>,
    // 不讓長時間執行中的表單工作持有頁面憑據。只在首次掛載表單時分配。
    form_epoch: Option<u64>,
    // 只在首次掛載列表時分配。重載後可沿用同一執行期的穩定資料，不能借用別的視窗。
    list_lineage: Option<u64>,
    // 原生端持有關閉意圖。重載時立即封存，待原生資源交還後才可啟用新頁。
    overlays: Option<PageOverlays>,
    overlay_page: Option<PageId>,
    last_challenge: [u8; 32],
    stable_pub: Option<(PublicationId, EnvironmentRevision)>,
    pending_pub: Option<(PublicationId, EnvironmentRevision)>,
    commit_sent: bool,
    mount_seqs: [MountSeqSlot; MAX_MOUNTS],
    // 操作識別和實體指標序號屬於視窗，頁面重載不能重設。
    drag: ManipulationEngine,
    paint_epoch: u64,
}

impl<const N: usize> std::fmt::Debug for TauriBridge<N> {
    /// <summary>只回報頁面狀態和資源數量。不展開握手內容、頁面憑據或操作紀錄。</summary>
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TauriBridge")
            .field("phase", &self.phase)
            .field("page", &self.active_page_id())
            .field("overlays", &self.overlays)
            .finish_non_exhaustive()
    }
}

impl<const MAX_MOUNTS: usize> TauriBridge<MAX_MOUNTS> {
    pub const fn new(window_id: WindowId, coverage_policy: CatalogCoveragePolicy) -> Self {
        Self {
            capabilities: CapabilityRecord::baseline(HostKind::Tauri),
            window_id,
            coverage_policy,
            page_alloc: IdAllocator::new(),
            phase: TauriBridgePhase::Disconnected,
            active_page: None,
            form_epoch: None,
            list_lineage: None,
            overlays: None,
            overlay_page: None,
            last_challenge: [0u8; 32],
            stable_pub: None,
            pending_pub: None,
            commit_sent: false,
            mount_seqs: [MountSeqSlot::EMPTY; MAX_MOUNTS],
            drag: ManipulationEngine::new(),
            paint_epoch: 0,
        }
    }

    pub const fn window_id(&self) -> WindowId {
        self.window_id
    }

    pub const fn coverage_policy(&self) -> CatalogCoveragePolicy {
        self.coverage_policy
    }

    pub const fn stable_pub(&self) -> Option<(PublicationId, EnvironmentRevision)> {
        self.stable_pub
    }

    pub const fn capabilities(&self) -> CapabilityRecord {
        self.capabilities
    }

    pub const fn phase(&self) -> TauriBridgePhase {
        self.phase
    }

    /// 熱路徑 0GC 跨元件統一投影（與其他四類宿主齊平，供 Tauri 原生覆蓋層與前端對齊驗證）。
    pub fn project_universal(
        &self,
        published: &PublishedTheme,
        scope: Option<bricks_tokens::ScopeId>,
        query: StyleQuery,
    ) -> crate::projection::UniversalFrameTokens {
        crate::projection::project_universal_tokens(published, scope, self.capabilities, query)
    }

    pub const fn active_page_id(&self) -> Option<PageId> {
        match self.active_page {
            Some((id, _)) => Some(id),
            None => None,
        }
    }

    /// `on_page_load` 開始：立即失效舊 `PageId` 與 `PageToken`，拒絕其後所有舊頁訊息與 Ack（§8.3）。
    pub fn on_page_load(&mut self) {
        self.overlay_page = None;
        if let Some(active) = self.overlays.as_mut() {
            active.shutdown();
        }
        self.drag.cancel(None);
        self.active_page = None;
        self.form_epoch = None;
        self.pending_pub = None;
        self.commit_sent = false;
        for slot in &mut self.mount_seqs {
            slot.alive = false;
        }
        if self.phase != TauriBridgePhase::Disconnected {
            self.phase = TauriBridgePhase::Recovering;
        }
    }

    /// 執行 `Begin` 握手：要求非零 32 位元組隨機挑戰與作業系統 CSPRNG 產生的 32 位元組 `page_token`。
    pub fn begin_handshake(
        &mut self,
        req: HandshakeRequest,
        os_csprng_token: [u8; 32],
    ) -> Result<HandshakeResponse, BricksError> {
        if !self.window_id.is_valid() {
            return Err(BricksError::invalid("tauri.invalid_window_id"));
        }
        if req.protocol_major != TAURI_PROTOCOL_MAJOR {
            return Err(BricksError::protocol("tauri.protocol_major_mismatch"));
        }
        if req.frontend_catalog.major != 1 {
            return Err(BricksError::version("tauri.catalog_major_unsupported"));
        }
        if req.client_challenge == [0u8; 32] || os_csprng_token == [0u8; 32] {
            return Err(BricksError::protocol("tauri.weak_entropy_forbidden"));
        }
        // §8.3: RequireFullCatalog 下任一端涵蓋不全時，不配置序列並使視窗進 Degraded
        if self.coverage_policy == CatalogCoveragePolicy::RequireFullCatalog
            && req.frontend_has_uncovered_entries
        {
            self.on_page_load();
            self.phase = TauriBridgePhase::Degraded;
            return Err(BricksError::capability("tauri.full_catalog_required"));
        }

        let page_id = self.page_alloc.next_id::<PageId>()?;
        // 即使先收到替換頁的握手，舊操作和在途發布亦不可越過頁面邊界。
        if self.active_page.is_some() {
            self.on_page_load();
        }
        let was_recovering = matches!(
            self.phase,
            TauriBridgePhase::Recovering | TauriBridgePhase::Degraded
        );
        self.active_page = Some((page_id, os_csprng_token));
        self.last_challenge = req.client_challenge;
        for slot in &mut self.mount_seqs {
            slot.alive = false;
        }
        // §8.5 / T-12：重載恢復期間須留在 Recovering，待前端完成基準發布 AppliedAck 後才回到 Stable
        self.phase = if was_recovering && self.stable_pub.is_some() {
            TauriBridgePhase::Recovering
        } else {
            TauriBridgePhase::Stable
        };
        Ok(HandshakeResponse {
            page_id,
            page_token: os_csprng_token,
            protocol_major: TAURI_PROTOCOL_MAJOR,
            protocol_minor: TAURI_PROTOCOL_MINOR,
        })
    }

    /// 開始準備候選發布：`Stable → Preparing`，重載基準維持 `Recovering`（禁止於 `Committing` 中途覆蓋在途提交）。
    pub fn prepare_publish(
        &mut self,
        pub_id: PublicationId,
        env_rev: EnvironmentRevision,
    ) -> Result<(), BricksError> {
        if !pub_id.is_valid() || !env_rev.is_valid() {
            return Err(BricksError::invalid("tauri.invalid_pub_or_env"));
        }
        if self.active_page.is_none()
            || matches!(
                self.phase,
                TauriBridgePhase::Disconnected
                    | TauriBridgePhase::Committing
                    | TauriBridgePhase::Degraded
            )
        {
            return Err(BricksError::invalid("tauri.bridge_not_ready"));
        }
        // 原穩定版未在新頁裝妥前，換膚或較新的環境不能冒充重載基準。
        if self.phase == TauriBridgePhase::Recovering {
            if self.stable_pub != Some((pub_id, env_rev)) || self.pending_pub.is_some() {
                return Err(BricksError::stale("tauri.baseline_mismatch"));
            }
        } else {
            self.phase = TauriBridgePhase::Preparing;
        }
        self.pending_pub = Some((pub_id, env_rev));
        Ok(())
    }

    /// 送出 manifest 給前端進入可觀察過渡期：`Preparing → Committing`。基準安裝仍維持 `Recovering`。
    pub fn mark_committing(&mut self) -> Result<(), BricksError> {
        if !matches!(
            self.phase,
            TauriBridgePhase::Preparing | TauriBridgePhase::Recovering
        ) || self.pending_pub.is_none()
            || self.commit_sent
        {
            return Err(BricksError::invalid("tauri.not_preparing"));
        }
        self.commit_sent = true;
        if self.phase != TauriBridgePhase::Recovering {
            self.phase = TauriBridgePhase::Committing;
        }
        Ok(())
    }

    /// 驗證並接受前端回傳的 `Applied Ack`（必須同時核對 `PageId`、`PageToken`、`PublicationId` 與 `EnvironmentRevision`）。
    pub fn accept_applied_ack(
        &mut self,
        page_id: PageId,
        page_token: [u8; 32],
        pub_id: PublicationId,
        env_rev: EnvironmentRevision,
    ) -> Result<(), BricksError> {
        self.verify_page_auth(page_id, page_token)?;
        if !self.commit_sent
            || !matches!(
                self.phase,
                TauriBridgePhase::Committing | TauriBridgePhase::Recovering
            )
        {
            return Err(BricksError::stale("tauri.unexpected_ack"));
        }
        if self.pending_pub != Some((pub_id, env_rev)) {
            return Err(BricksError::stale("tauri.ack_revision_mismatch"));
        }
        self.commit_sent = false;
        self.stable_pub = self.pending_pub.take();
        self.phase = TauriBridgePhase::Stable;
        Ok(())
    }

    /// <summary>查詢已送出的語義發布，不分配序號或完成任何目標。宿主另持有各掛載的凍結票。</summary>
    pub fn pending_installation(
        &self,
        page: PageId,
    ) -> Option<(PublicationId, EnvironmentRevision)> {
        if self.active_page_id() == Some(page)
            && self.commit_sent
            && matches!(
                self.phase,
                TauriBridgePhase::Committing | TauriBridgePhase::Recovering
            )
        {
            return self.pending_pub;
        }
        None
    }

    /// <summary>只有當頁的宿主可宣告安裝失敗或當前序號的回覆遺失。保留穩定版供重載，不再接收操作。</summary>
    pub fn fail_page(&mut self, page: PageId) -> bool {
        if self.active_page_id() != Some(page) || self.phase == TauriBridgePhase::Degraded {
            return false;
        }
        self.drag.cancel(None);
        self.phase = TauriBridgePhase::Degraded;
        true
    }

    /// 驗證單一前端訊息標頭與本文摘要（同序同摘要為冪等重送；同序異摘要立即拒絕並將橋接降級為 `Degraded`，§8.4）。
    pub fn verify_incoming_message(
        &mut self,
        header: BridgeMessageHeader,
        canonical_payload: &[u8],
    ) -> Result<MessageAccept, BricksError> {
        if self.phase == TauriBridgePhase::Degraded {
            return Err(BricksError::host_failure("tauri.bridge_degraded"));
        }
        self.verify_page_auth(header.page_id, header.page_token)?;
        if header.window_id != self.window_id || !header.mount_id.is_valid() {
            return Err(BricksError::stale("tauri.window_or_mount_invalid"));
        }
        if header.sequence == 0 {
            return Err(BricksError::protocol("tauri.zero_sequence"));
        }
        if header.sequence == u64::MAX {
            return Err(BricksError::quota("tauri.sequence_exhausted"));
        }
        let actual_hash = Sha256::digest(canonical_payload);
        if actual_hash != header.payload_hash {
            return Err(BricksError::protocol("tauri.payload_hash_mismatch"));
        }

        if let Some(slot) = self
            .mount_seqs
            .iter_mut()
            .find(|s| s.alive && s.mount_id == header.mount_id)
        {
            if header.sequence == slot.last_sequence {
                return if header.payload_hash == slot.last_payload_hash {
                    Ok(MessageAccept::IdempotentReplay)
                } else {
                    self.drag.cancel(None);
                    self.phase = TauriBridgePhase::Degraded;
                    Err(BricksError::protocol("tauri.sequence_tamper"))
                };
            }
            if header.sequence < slot.last_sequence {
                return Err(BricksError::stale("tauri.sequence_regressed"));
            }
            slot.last_sequence = header.sequence;
            slot.last_payload_hash = header.payload_hash;
            return Ok(MessageAccept::AcceptedNew);
        }

        let Some(free) = self.mount_seqs.iter_mut().find(|s| !s.alive) else {
            return Err(BricksError::quota("tauri.mount_seq_table_full"));
        };
        *free = MountSeqSlot {
            mount_id: header.mount_id,
            last_sequence: header.sequence,
            last_payload_hash: header.payload_hash,
            alive: true,
        };
        Ok(MessageAccept::AcceptedNew)
    }

    /// 生成受控白名單 CSS 變數清單（純資料，無 `eval`、無任意 CSS 逃生口，§8.2）。
    pub fn build_css_var_manifest(published: &PublishedTheme) -> String {
        let style = published.query(StyleQuery::button(ComponentVariant::Primary));
        let surf = published.query_surface(None);
        let bg = style.button.background;
        let fg = style.button.foreground;
        let pal = style.palette;
        format!(
            ":root[data-bricks-pub=\"{}\"][data-bricks-env=\"{}\"] {{\n  --bricks-paper: #{:02x}{:02x}{:02x};\n  --bricks-surface: #{:02x}{:02x}{:02x};\n  --bricks-text: #{:02x}{:02x}{:02x};\n  --bricks-sub: #{:02x}{:02x}{:02x};\n  --bricks-border: #{:02x}{:02x}{:02x};\n  --bricks-accent: #{:02x}{:02x}{:02x};\n  --bricks-on-accent: #{:02x}{:02x}{:02x};\n  --bricks-ok: #{:02x}{:02x}{:02x};\n  --bricks-warn: #{:02x}{:02x}{:02x};\n  --bricks-danger: #{:02x}{:02x}{:02x};\n  --bricks-radius-md: {}px;\n  --bricks-radius-lg: {}px;\n  --bricks-min-tap: {}px;\n}}\n",
            published.publication_id.raw(),
            published.environment_revision.raw(),
            surf.canvas_background.r,
            surf.canvas_background.g,
            surf.canvas_background.b,
            surf.surface_background.r,
            surf.surface_background.g,
            surf.surface_background.b,
            surf.text.r,
            surf.text.g,
            surf.text.b,
            surf.subtext.r,
            surf.subtext.g,
            surf.subtext.b,
            surf.border.r,
            surf.border.g,
            surf.border.b,
            bg.r,
            bg.g,
            bg.b,
            fg.r,
            fg.g,
            fg.b,
            pal.ok.r,
            pal.ok.g,
            pal.ok.b,
            pal.warn.r,
            pal.warn.g,
            pal.warn.b,
            pal.danger.r,
            pal.danger.g,
            pal.danger.b,
            style.button.radius_px,
            surf.radius_px,
            style.button.min_height_px
        )
    }

    fn verify_page_auth(&self, page_id: PageId, token: [u8; 32]) -> Result<(), BricksError> {
        match self.active_page {
            Some((id, expected_tok))
                if id == page_id && constant_time_eq(&expected_tok, &token) =>
            {
                Ok(())
            }
            _ => Err(BricksError::stale("tauri.page_auth_failed")),
        }
    }
}

fn constant_time_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}
