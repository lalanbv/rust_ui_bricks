//! 跨宿主統一 0GC 樣式投影、無障礙投影與生態系適配橋接（服務五類官方宿主與 Slint／Dioxus／Makepad／Xilem／自訂渲染器）。
//!
//! 任何 Rust UI 框架皆可於單幀熱路徑呼叫 `project_universal_tokens`、`project_a11y_node` 與 `plan_component_for_host`：
//! - 完全 0GC（回傳純值 `Copy` 結構，零堆積配置、零字串組裝）。
//! - 自動綁定單一 `PublicationId` 與 `EnvironmentRevision`（INV-24）。
//! - 自動套用 `forced_colors`、`high_contrast`、`reduced_motion`、`scale_percent`、`direction` 與宿主降級策略（INV-20）。
//! - 一次輸出按鈕、輸入欄、卡片／Bento 表面、控制項、彈層、排版、動效與全 6 種語義徽章樣式（保證 WCAG 2.2 全合格）。

use bricks_components::{
    A11yNodeSnapshot, A11yStateFlags, CapabilityRecord, ComponentDescriptor, ComponentKind,
    EcosystemHost, FallbackStrategy, HostKind, HostSupportLevel, descriptor_of,
    evaluate_host_support,
};
use bricks_resolve::{
    AssembledBadgeStyle, AssembledButtonStyle, AssembledControlStyle, AssembledFieldStyle,
    AssembledOverlayStyle, AssembledSurfaceStyle, PublishedTheme, StyleQuery,
};
use bricks_tokens::{
    Direction, EnvironmentRevision, MotionPreset, MountId, PublicationId, ScopeId, SemanticTone,
    SurfaceStyle, TextRoleSpec, TypographyRole,
};

/// <summary>單幀跨宿主統一 0GC 樣式與環境權杖投影快照。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UniversalFrameTokens {
    pub host: HostKind,
    pub publication_id: PublicationId,
    pub environment_revision: EnvironmentRevision,
    pub effective_surface: SurfaceStyle,
    pub forced_colors: bool,
    pub high_contrast: bool,
    pub direction: Direction,
    pub scale_percent: u16,
    pub motion_standard_ms: u16,
    pub body_text: TextRoleSpec,
    pub title_text: TextRoleSpec,
    pub surface: AssembledSurfaceStyle,
    pub button: AssembledButtonStyle,
    pub field: AssembledFieldStyle,
    pub control: AssembledControlStyle,
    pub overlay: AssembledOverlayStyle,
    /// 六種語義色調徽章／提示樣式（順序對應 `SemanticTone::ALL`）。
    pub badges: [AssembledBadgeStyle; 6],
}

impl UniversalFrameTokens {
    /// O(1) 取得指定語義色調之已解析徽章／標籤樣式。
    pub const fn badge(&self, tone: SemanticTone) -> AssembledBadgeStyle {
        match tone {
            SemanticTone::Neutral => self.badges[0],
            SemanticTone::Accent => self.badges[1],
            SemanticTone::Info => self.badges[2],
            SemanticTone::Success => self.badges[3],
            SemanticTone::Warning => self.badges[4],
            SemanticTone::Danger => self.badges[5],
        }
    }
}

/// <summary>針對單一元件與單一宿主的能力執行計畫（0GC）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentHostPlan {
    pub descriptor: &'static ComponentDescriptor,
    pub host: HostKind,
    pub support: HostSupportLevel,
    pub effective_surface: SurfaceStyle,
    pub use_paged_fallback: bool,
    pub requires_keyboard_fallback: bool,
    pub requires_ime_fallback: bool,
}

/// <summary>以 0GC 產生任意 Rust UI 宿主可直接繪製的完整元件樣式投影。</summary>
pub fn project_universal_tokens(
    published: &PublishedTheme,
    scope: Option<ScopeId>,
    caps: CapabilityRecord,
    mut query: StyleQuery,
) -> UniversalFrameTokens {
    if query.scope.is_none() {
        query.scope = scope;
    }
    let button = published.query_button(query);
    let field = published.query_field(query);
    let mut surface = published.query_surface(query.scope);
    let effective_surface =
        if surface.surface_style == SurfaceStyle::Glass && caps.fallback_glass_to_flat {
            surface.border_width_px = surface.border_width_px.max(1);
            SurfaceStyle::Flat
        } else {
            surface.surface_style
        };
    surface.surface_style = effective_surface;

    let control = published.query_control(
        query.scope,
        query.selected,
        query.disabled,
        query.focus_visible,
    );
    let overlay = published.query_overlay(query.scope);
    let badges = [
        published.query_badge(query.scope, SemanticTone::Neutral),
        published.query_badge(query.scope, SemanticTone::Accent),
        published.query_badge(query.scope, SemanticTone::Info),
        published.query_badge(query.scope, SemanticTone::Success),
        published.query_badge(query.scope, SemanticTone::Warning),
        published.query_badge(query.scope, SemanticTone::Danger),
    ];
    let body_text = published.query_typography(TypographyRole::Body);
    let title_text = published.query_typography(TypographyRole::CardTitle);
    let motion_standard_ms = published.query_motion(MotionPreset::Standard).duration_ms;

    UniversalFrameTokens {
        host: caps.host,
        publication_id: published.publication_id,
        environment_revision: published.environment_revision,
        effective_surface,
        forced_colors: published.appearance.forced_colors,
        high_contrast: published.appearance.high_contrast,
        direction: published.appearance.direction,
        scale_percent: published.appearance.normalized_scale_percent(),
        motion_standard_ms,
        body_text,
        title_text,
        surface,
        button,
        field,
        control,
        overlay,
        badges,
    }
}

/// <summary>以 0GC 產生單一元件掛載之跨宿主無障礙節點投影（相容 AccessKit／AT-SPI／WAI-ARIA）。</summary>
pub const fn project_a11y_node(
    mount: MountId,
    kind: ComponentKind,
    flags: A11yStateFlags,
    direction: Direction,
) -> A11yNodeSnapshot {
    A11yNodeSnapshot::for_component(mount, kind, flags, direction)
}

/// <summary>評估特定元件在特定宿主與表面材質下之確切執行與降級策略（0GC）。</summary>
pub const fn plan_component_for_host(
    kind: ComponentKind,
    caps: CapabilityRecord,
    requested_surface: SurfaceStyle,
    forced_colors: bool,
) -> ComponentHostPlan {
    let descriptor = descriptor_of(kind);
    let support = evaluate_host_support(kind, caps);
    let effective_surface = if forced_colors
        || (matches!(requested_surface, SurfaceStyle::Glass) && caps.fallback_glass_to_flat)
    {
        SurfaceStyle::Flat
    } else {
        requested_surface
    };
    let use_paged_fallback = matches!(
        support,
        HostSupportLevel::DegradedSupported(FallbackStrategy::PagedFallback)
    ) && caps.fallback_virtual_to_paged;
    let requires_keyboard_fallback = matches!(
        support,
        HostSupportLevel::DegradedSupported(FallbackStrategy::KeyboardEquivalent)
    );
    let requires_ime_fallback = matches!(
        support,
        HostSupportLevel::DegradedSupported(FallbackStrategy::ImeCompositionFallback)
    );

    ComponentHostPlan {
        descriptor,
        host: caps.host,
        support,
        effective_surface,
        use_paged_fallback,
        requires_keyboard_fallback,
        requires_ime_fallback,
    }
}

/// <summary>供 Slint、Dioxus、Makepad、Xilem 或自訂 GPU 渲染器使用的輕量零配置橋接器。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EcosystemBridge {
    pub capabilities: CapabilityRecord,
}

impl EcosystemBridge {
    pub const fn for_ecosystem(eco: EcosystemHost) -> Self {
        Self {
            capabilities: CapabilityRecord::for_ecosystem(eco),
        }
    }

    pub const fn custom(capabilities: CapabilityRecord) -> Self {
        Self { capabilities }
    }

    pub fn project(
        &self,
        published: &PublishedTheme,
        scope: Option<ScopeId>,
        query: StyleQuery,
    ) -> UniversalFrameTokens {
        project_universal_tokens(published, scope, self.capabilities, query)
    }

    pub const fn project_a11y(
        &self,
        mount: MountId,
        kind: ComponentKind,
        flags: A11yStateFlags,
        direction: Direction,
    ) -> A11yNodeSnapshot {
        project_a11y_node(mount, kind, flags, direction)
    }

    pub const fn plan_component(
        &self,
        kind: ComponentKind,
        requested_surface: SurfaceStyle,
        forced_colors: bool,
    ) -> ComponentHostPlan {
        plan_component_for_host(kind, self.capabilities, requested_surface, forced_colors)
    }
}
