//! 主題規格、作用域繼承（`Inherit` / `Set` / `Reset`）與零配置熱路徑部位查詢。

use bricks_tokens::{
    AppearanceInput, BackgroundSpec, BrandPreset, BricksError, Color, ContrastThreshold,
    CustomColorSeed, CustomStylePack, Density, MotionPreset, MotionSpec, RadiusScale, RadiusTokens,
    ScopeId, SemanticPalette, SemanticTone, SpacingTokens, StyleArchetype, SurfaceStyle,
    TextRoleSpec, ThemeMode, TypographyRole, auto_foreground, derive_custom_palette,
};

/// 單一快照允許之最大作用域數量（主題規格 §8）。
pub const MAX_SCOPES: usize = 256;

/// <summary>逐欄覆寫宣告：明確區分承接父層、指定值與重設為該模式庫預設。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OverrideOp<T: Copy> {
    #[default]
    Inherit,
    Set(T),
    Reset,
}

impl<T: Copy> OverrideOp<T> {
    /// 依固定求值規則解析最終值：Reset 回到庫預設，Set 採用指定值，Inherit 承接父層。
    pub const fn resolve(self, parent_value: T, library_default: T) -> T {
        match self {
            Self::Inherit => parent_value,
            Self::Set(v) => v,
            Self::Reset => library_default,
        }
    }
}

/// <summary>單一作用域可宣告的語義與造型覆寫，固定大小可複製。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ScopeOverrides {
    pub archetype: OverrideOp<StyleArchetype>,
    pub brand: OverrideOp<BrandPreset>,
    pub surface: OverrideOp<SurfaceStyle>,
    pub radius: OverrideOp<RadiusScale>,
    pub density: OverrideOp<Density>,
    /// 通用強調色覆寫（若同時設定 `light_accent_bg` / `dark_accent_bg`，以分模式覆寫優先）。
    pub accent_bg: OverrideOp<Color>,
    /// 通用強調色前景覆寫。
    pub accent_fg: OverrideOp<Color>,
    /// 淺色模式專屬強調背景覆寫（解決單色無法同時滿足明暗 WCAG 4.5:1 的數學約束）。
    pub light_accent_bg: OverrideOp<Color>,
    /// 深色模式專屬強調背景覆寫。
    pub dark_accent_bg: OverrideOp<Color>,
    /// 淺色模式專屬強調前景覆寫。
    pub light_accent_fg: OverrideOp<Color>,
    /// 深色模式專屬強調前景覆寫。
    pub dark_accent_fg: OverrideOp<Color>,
    pub custom_colors: OverrideOp<Option<CustomColorSeed>>,
    pub background: OverrideOp<Option<BackgroundSpec>>,
    pub border_width_px: OverrideOp<u8>,
    pub shadow_offset_px: OverrideOp<u8>,
    pub glow_intensity_pct: OverrideOp<u8>,
}

/// <summary>視窗內作用域樹的單一節點，保存父鏈與宣告。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeNode {
    pub id: ScopeId,
    pub parent: Option<ScopeId>,
    pub overrides: ScopeOverrides,
}

/// <summary>冷路徑輸入主題規格，涵蓋預設品牌、美學原型、背景與子作用域表。</summary>
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeSpec {
    pub default_archetype: StyleArchetype,
    pub default_brand: BrandPreset,
    pub default_surface: SurfaceStyle,
    pub default_radius: RadiusScale,
    pub default_density: Density,
    pub default_custom_colors: Option<CustomColorSeed>,
    pub default_background: Option<BackgroundSpec>,
    pub default_border_width_px: u8,
    pub default_shadow_offset_px: u8,
    pub default_glow_intensity_pct: u8,
    pub root_overrides: ScopeOverrides,
    pub scopes: Vec<ScopeNode>,
    /// 原始宣告與有界的型別化規則，僅在編譯期間求值。
    pub declarations: Option<std::sync::Arc<crate::ThemeDeclarations>>,
}

impl Default for ThemeSpec {
    fn default() -> Self {
        Self {
            default_archetype: StyleArchetype::Standard,
            default_brand: BrandPreset::Blue,
            default_surface: SurfaceStyle::Clean,
            default_radius: RadiusScale::Rounded,
            default_density: Density::Normal,
            default_custom_colors: None,
            default_background: None,
            default_border_width_px: 1,
            default_shadow_offset_px: 0,
            default_glow_intensity_pct: 0,
            root_overrides: ScopeOverrides::default(),
            scopes: Vec::new(),
            declarations: None,
        }
    }
}

impl ThemeSpec {
    /// 從可攜 `CustomStylePack` 建立 `ThemeSpec`。
    pub fn from_style_pack(pack: CustomStylePack) -> Self {
        Self {
            default_archetype: pack.archetype,
            default_brand: pack.brand,
            default_surface: pack.surface,
            default_radius: pack.radius,
            default_density: pack.density,
            default_custom_colors: pack.custom_colors,
            default_background: pack.background,
            default_border_width_px: pack.border_width_px,
            default_shadow_offset_px: pack.shadow_offset_px,
            default_glow_intensity_pct: pack.glow_intensity_pct,
            root_overrides: ScopeOverrides::default(),
            scopes: Vec::new(),
            declarations: None,
        }
    }
}

// 保留舊的 theme 模組路徑，所有宿主和可攜入口使用同一份樣式公式。
pub use crate::style::*;

/// <summary>完成繼承、推導與明暗 WCAG 對比驗證的不可變快照（INV-03）。</summary>
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedSnapshot {
    pub root: ResolvedScope,
    scopes: Vec<ResolvedScope>,
    assets: Option<std::sync::Arc<crate::AssetCatalog>>,
}

impl ResolvedSnapshot {
    /// <summary>本次發布的可達資源，快照回復時一併回復核准清單。</summary>
    pub fn assets(&self) -> Option<&crate::AssetCatalog> {
        self.assets.as_deref()
    }

    /// <summary>依種類及鍵借用已驗證的資源，未知鍵無法跨發布取用。</summary>
    pub fn asset(&self, kind: crate::AssetKind, key: &str) -> Option<&[u8]> {
        self.assets()?.bytes(kind, key)
    }

    /// 編譯並驗證 `ThemeSpec`：檢查無環單父鏈、驗證自定義色彩／背景／風格參數，並驗證所有明暗 WCAG 對比。
    pub fn compile(spec: &ThemeSpec) -> Result<Self, BricksError> {
        let root_archetype = spec
            .root_overrides
            .archetype
            .resolve(spec.default_archetype, StyleArchetype::Standard);
        let root_brand = spec
            .root_overrides
            .brand
            .resolve(spec.default_brand, BrandPreset::Blue);
        let root_surface = spec
            .root_overrides
            .surface
            .resolve(spec.default_surface, SurfaceStyle::Clean);
        let root_radius = spec
            .root_overrides
            .radius
            .resolve(spec.default_radius, RadiusScale::Rounded);
        let root_density = spec
            .root_overrides
            .density
            .resolve(spec.default_density, Density::Normal);
        let root_custom_colors = spec
            .root_overrides
            .custom_colors
            .resolve(spec.default_custom_colors, None);
        let root_background = spec
            .root_overrides
            .background
            .resolve(spec.default_background, None);
        let root_border_width = spec
            .root_overrides
            .border_width_px
            .resolve(spec.default_border_width_px, 1);
        let root_shadow_offset = spec
            .root_overrides
            .shadow_offset_px
            .resolve(spec.default_shadow_offset_px, 0);
        let root_glow_intensity = spec
            .root_overrides
            .glow_intensity_pct
            .resolve(spec.default_glow_intensity_pct, 0);

        validate_scope_visuals(
            root_background,
            root_border_width,
            root_shadow_offset,
            root_glow_intensity,
        )?;

        let base_root_light = match root_custom_colors {
            Some(seed) => derive_custom_palette(seed, ThemeMode::Light)?,
            None => SemanticPalette::preset(root_brand, ThemeMode::Light),
        };
        let base_root_dark = match root_custom_colors {
            Some(seed) => derive_custom_palette(seed, ThemeMode::Dark)?,
            None => SemanticPalette::preset(root_brand, ThemeMode::Dark),
        };

        let root_light = apply_accent_overrides(
            base_root_light,
            SemanticPalette::preset(BrandPreset::Blue, ThemeMode::Light),
            &spec.root_overrides,
            ThemeMode::Light,
        )?;
        let root_dark = apply_accent_overrides(
            base_root_dark,
            SemanticPalette::preset(BrandPreset::Blue, ThemeMode::Dark),
            &spec.root_overrides,
            ThemeMode::Dark,
        )?;
        root_light.validate_contrast()?;
        root_dark.validate_contrast()?;

        if spec.scopes.len() > MAX_SCOPES {
            return Err(BricksError::limit_exceeded("scope.limit_exceeded"));
        }

        let root = ResolvedScope {
            scope_id: None,
            archetype: root_archetype,
            brand: root_brand,
            surface: root_surface,
            radius: RadiusTokens::for_scale(root_radius),
            spacing: SpacingTokens::for_density(root_density),
            background: root_background,
            border_width_px: root_border_width,
            shadow_offset_px: root_shadow_offset,
            glow_intensity_pct: root_glow_intensity,
            light: root_light,
            dark: root_dark,
            button_parts: Default::default(),
        };

        // 檢查作用域唯一性、父節點存在與無循環
        let mut resolved_scopes = Vec::with_capacity(spec.scopes.len());
        for (idx, node) in spec.scopes.iter().enumerate() {
            if !node.id.is_valid() {
                return Err(BricksError::invalid("scope.invalid_id"));
            }
            if spec.scopes[..idx].iter().any(|prev| prev.id == node.id) {
                return Err(BricksError::invalid("scope.duplicate_id"));
            }
        }

        // 依父鏈深度拓樸求值（上限 32 層防惡意深層巢狀）
        let mut chain = Vec::with_capacity(32);
        for node in &spec.scopes {
            chain.clear();
            let mut cursor = Some(node.id);
            while let Some(curr_id) = cursor {
                if chain.len() >= 32 {
                    return Err(BricksError::invalid("scope.depth_exceeded"));
                }
                if chain.contains(&curr_id) {
                    return Err(BricksError::invalid("scope.cycle"));
                }
                let found = spec
                    .scopes
                    .iter()
                    .find(|s| s.id == curr_id)
                    .ok_or_else(|| BricksError::invalid("scope.missing_parent"))?;
                chain.push(curr_id);
                cursor = found.parent;
            }
            chain.reverse();

            // 由根往葉套用覆寫（追蹤明確父層強調色覆寫，修補 TH-05：子層換品牌時不誤抹父層 Set 覆寫）
            let mut cur_archetype = root_archetype;
            let mut cur_brand = root_brand;
            let mut cur_surface = root_surface;
            let mut cur_radius = root_radius;
            let mut cur_density = root_density;
            let mut cur_custom = root_custom_colors;
            let mut cur_bg = root_background;
            let mut cur_border_w = root_border_width;
            let mut cur_shadow_off = root_shadow_offset;
            let mut cur_glow = root_glow_intensity;
            let mut cur_light = root_light;
            let mut cur_dark = root_dark;
            let mut inherited_light_accent_bg = effective_mode_op(
                spec.root_overrides.light_accent_bg,
                spec.root_overrides.accent_bg,
            );
            let mut inherited_dark_accent_bg = effective_mode_op(
                spec.root_overrides.dark_accent_bg,
                spec.root_overrides.accent_bg,
            );
            let mut inherited_light_accent_fg = effective_mode_op(
                spec.root_overrides.light_accent_fg,
                spec.root_overrides.accent_fg,
            );
            let mut inherited_dark_accent_fg = effective_mode_op(
                spec.root_overrides.dark_accent_fg,
                spec.root_overrides.accent_fg,
            );

            for scope_id in &chain {
                let s = spec
                    .scopes
                    .iter()
                    .find(|n| n.id == *scope_id)
                    .ok_or_else(|| BricksError::invalid("scope.missing_parent"))?;
                let prev_brand = cur_brand;
                let prev_custom = cur_custom;
                cur_archetype = s
                    .overrides
                    .archetype
                    .resolve(cur_archetype, StyleArchetype::Standard);
                cur_brand = s.overrides.brand.resolve(cur_brand, BrandPreset::Blue);
                cur_surface = s
                    .overrides
                    .surface
                    .resolve(cur_surface, SurfaceStyle::Clean);
                cur_radius = s.overrides.radius.resolve(cur_radius, RadiusScale::Rounded);
                cur_density = s.overrides.density.resolve(cur_density, Density::Normal);
                cur_custom = s.overrides.custom_colors.resolve(cur_custom, None);
                cur_bg = s.overrides.background.resolve(cur_bg, None);
                cur_border_w = s.overrides.border_width_px.resolve(cur_border_w, 1);
                cur_shadow_off = s.overrides.shadow_offset_px.resolve(cur_shadow_off, 0);
                cur_glow = s.overrides.glow_intensity_pct.resolve(cur_glow, 0);

                // 更新繼承中的明確強調色覆寫（Reset 會清除父層 Set，Set 會覆寫，Inherit 保留）
                inherited_light_accent_bg = merge_inherited_op(
                    inherited_light_accent_bg,
                    effective_mode_op(s.overrides.light_accent_bg, s.overrides.accent_bg),
                );
                inherited_dark_accent_bg = merge_inherited_op(
                    inherited_dark_accent_bg,
                    effective_mode_op(s.overrides.dark_accent_bg, s.overrides.accent_bg),
                );
                inherited_light_accent_fg = merge_inherited_op(
                    inherited_light_accent_fg,
                    effective_mode_op(s.overrides.light_accent_fg, s.overrides.accent_fg),
                );
                inherited_dark_accent_fg = merge_inherited_op(
                    inherited_dark_accent_fg,
                    effective_mode_op(s.overrides.dark_accent_fg, s.overrides.accent_fg),
                );

                if cur_custom != prev_custom || cur_brand != prev_brand {
                    cur_light = match cur_custom {
                        Some(seed) => derive_custom_palette(seed, ThemeMode::Light)?,
                        None => SemanticPalette::preset(cur_brand, ThemeMode::Light),
                    };
                    cur_dark = match cur_custom {
                        Some(seed) => derive_custom_palette(seed, ThemeMode::Dark)?,
                        None => SemanticPalette::preset(cur_brand, ThemeMode::Dark),
                    };
                    // TH-05：子層換品牌但保留 Inherit 時，仍重套父層明確 Set 的強調色覆寫
                    cur_light = apply_single_mode_accent(
                        cur_light,
                        SemanticPalette::preset(BrandPreset::Blue, ThemeMode::Light),
                        inherited_light_accent_bg,
                        inherited_light_accent_fg,
                    )?;
                    cur_dark = apply_single_mode_accent(
                        cur_dark,
                        SemanticPalette::preset(BrandPreset::Blue, ThemeMode::Dark),
                        inherited_dark_accent_bg,
                        inherited_dark_accent_fg,
                    )?;
                } else {
                    cur_light = apply_accent_overrides(
                        cur_light,
                        SemanticPalette::preset(BrandPreset::Blue, ThemeMode::Light),
                        &s.overrides,
                        ThemeMode::Light,
                    )?;
                    cur_dark = apply_accent_overrides(
                        cur_dark,
                        SemanticPalette::preset(BrandPreset::Blue, ThemeMode::Dark),
                        &s.overrides,
                        ThemeMode::Dark,
                    )?;
                }
            }
            validate_scope_visuals(cur_bg, cur_border_w, cur_shadow_off, cur_glow)?;
            cur_light.validate_contrast()?;
            cur_dark.validate_contrast()?;

            resolved_scopes.push(ResolvedScope {
                scope_id: Some(node.id),
                archetype: cur_archetype,
                brand: cur_brand,
                surface: cur_surface,
                radius: RadiusTokens::for_scale(cur_radius),
                spacing: SpacingTokens::for_density(cur_density),
                background: cur_bg,
                border_width_px: cur_border_w,
                shadow_offset_px: cur_shadow_off,
                glow_intensity_pct: cur_glow,
                light: cur_light,
                dark: cur_dark,
                button_parts: Default::default(),
            });
        }

        // 依 ScopeId 排序以支援熱路徑二分搜尋（0GC）
        resolved_scopes.sort_by_key(|s| s.scope_id.map_or(0, ScopeId::raw));

        let mut snapshot = Self {
            root,
            scopes: resolved_scopes,
            assets: spec.declarations.as_ref().and_then(|d| d.assets.clone()),
        };
        if let Some(source) = &spec.declarations {
            source.apply(&spec.scopes, &mut snapshot.root, &mut snapshot.scopes)?;
        }
        Ok(snapshot)
    }

    /// 精準查詢指定作用域快照；不存在時回傳 `None`（不靜默回退至根作用域）。
    pub fn try_scope(&self, id: ScopeId) -> Option<&ResolvedScope> {
        self.scopes
            .binary_search_by_key(&id.raw(), |s| s.scope_id.map_or(0, ScopeId::raw))
            .ok()
            .map(|idx| &self.scopes[idx])
    }

    /// 熱路徑 0GC 查詢作用域快照；未知作用域安全回退至根作用域。
    pub fn scope(&self, scope: Option<ScopeId>) -> &ResolvedScope {
        let Some(id) = scope else {
            return &self.root;
        };
        self.try_scope(id).unwrap_or(&self.root)
    }

    /// <summary>輕量 0GC 單一按鈕樣式查詢（支援 forced_colors 強制邊框、high_contrast、selected/busy/pressed/hovered）。</summary>
    pub fn query_button(&self, q: StyleQuery, appearance: AppearanceInput) -> AssembledButtonStyle {
        self.scope(q.scope).styles(appearance).button(q)
    }

    /// <summary>輕量 0GC 單一輸入欄位樣式查詢。</summary>
    pub fn query_field(&self, q: StyleQuery, appearance: AppearanceInput) -> AssembledFieldStyle {
        self.scope(q.scope).styles(appearance).field(q)
    }

    /// <summary>熱路徑 0GC 排版角色查詢（依 `appearance.scale_percent` 縮放）。</summary>
    pub fn query_typography(
        &self,
        role: TypographyRole,
        appearance: AppearanceInput,
    ) -> TextRoleSpec {
        Styles::typography(role, appearance)
    }

    /// <summary>熱路徑 0GC 動效契約查詢（依 `appearance.reduced_motion` 收斂時長）。</summary>
    pub fn query_motion(&self, preset: MotionPreset, appearance: AppearanceInput) -> MotionSpec {
        Styles::motion(preset, appearance)
    }

    /// <summary>熱路徑 0GC 元件樣式查詢：僅做整數／列舉比對，零堆積配置。</summary>
    pub fn query(&self, q: StyleQuery, appearance: AppearanceInput) -> AssembledStyle {
        let scope = self.scope(q.scope);
        let pal = scope.palette(appearance.mode);
        let effective_surface = if appearance.forced_colors {
            SurfaceStyle::Flat
        } else {
            scope.surface
        };
        // 一次作用域查找即可取得所有部位，避免同一節點被二分搜尋三次。
        let styles = scope.styles(appearance);
        let button = styles.button(q);
        let field = styles.field(q);
        let border_width_px = if appearance.high_contrast || appearance.forced_colors {
            scope.border_width_px.max(2)
        } else {
            scope.border_width_px
        };

        AssembledStyle {
            environment_revision: appearance.revision,
            archetype: scope.archetype,
            surface_style: effective_surface,
            background: if appearance.forced_colors {
                None
            } else {
                scope.background
            },
            border_width_px,
            shadow_offset_px: if appearance.forced_colors {
                0
            } else {
                scope.shadow_offset_px
            },
            glow_intensity_pct: if appearance.forced_colors {
                0
            } else {
                scope.glow_intensity_pct
            },
            palette: *pal,
            radius: scope.radius,
            spacing: scope.spacing,
            button,
            field,
        }
    }

    /// <summary>熱路徑 0GC 卡片／容器表面樣式查詢（自動套用強制色降級，供 Bento／卡片／面板共用）。</summary>
    pub fn query_surface(
        &self,
        scope_id: Option<ScopeId>,
        appearance: AppearanceInput,
    ) -> AssembledSurfaceStyle {
        self.scope(scope_id).styles(appearance).surface()
    }

    /// <summary>熱路徑 0GC 互動控制項樣式查詢（Switch、Checkbox、Radio、Segmented、Slider、Progress、OTP、SeatMap 共用）。</summary>
    pub fn query_control(
        &self,
        scope_id: Option<ScopeId>,
        selected: bool,
        disabled: bool,
        focus_visible: bool,
        appearance: AppearanceInput,
    ) -> AssembledControlStyle {
        self.scope(scope_id)
            .styles(appearance)
            .control(selected, disabled, focus_visible)
    }

    /// <summary>熱路徑 0GC 彈層／浮動面板樣式查詢（Dialog、Drawer、Popover、Tooltip、Menu、CommandPalette、Sonner 共用）。</summary>
    pub fn query_overlay(
        &self,
        scope_id: Option<ScopeId>,
        appearance: AppearanceInput,
    ) -> AssembledOverlayStyle {
        self.scope(scope_id).styles(appearance).overlay()
    }

    /// <summary>熱路徑 0GC 語義徽章／標籤／Callout 樣式查詢（六種語義色調皆嚴格通過 WCAG ≥ 4.5:1）。</summary>
    pub fn query_badge(
        &self,
        scope_id: Option<ScopeId>,
        tone: SemanticTone,
        appearance: AppearanceInput,
    ) -> AssembledBadgeStyle {
        self.scope(scope_id).styles(appearance).badge(tone)
    }
}

fn validate_scope_visuals(
    background: Option<BackgroundSpec>,
    border_width_px: u8,
    shadow_offset_px: u8,
    glow_intensity_pct: u8,
) -> Result<(), BricksError> {
    if !(1..=4).contains(&border_width_px) || shadow_offset_px > 12 || glow_intensity_pct > 100 {
        return Err(BricksError::format("scope.visual_metric_out_of_range"));
    }
    if let Some(bg) = background {
        bg.validate()?;
    }
    Ok(())
}

fn effective_mode_op(
    mode_specific: OverrideOp<Color>,
    generic: OverrideOp<Color>,
) -> OverrideOp<Color> {
    match mode_specific {
        OverrideOp::Inherit => generic,
        explicit => explicit,
    }
}

fn merge_inherited_op(parent: OverrideOp<Color>, child: OverrideOp<Color>) -> OverrideOp<Color> {
    match child {
        OverrideOp::Inherit => parent,
        OverrideOp::Set(c) => OverrideOp::Set(c),
        OverrideOp::Reset => OverrideOp::Inherit,
    }
}

fn apply_single_mode_accent(
    mut pal: SemanticPalette,
    lib_default: SemanticPalette,
    bg_op: OverrideOp<Color>,
    fg_op: OverrideOp<Color>,
) -> Result<SemanticPalette, BricksError> {
    let accent_changed = matches!(bg_op, OverrideOp::Set(_) | OverrideOp::Reset);
    pal.accent = bg_op.resolve(pal.accent, lib_default.accent);
    if matches!(bg_op, OverrideOp::Set(_)) {
        pal.accent_hover = pal.accent;
        pal.accent_press = pal.accent;
    } else if matches!(bg_op, OverrideOp::Reset) {
        pal.accent_hover = lib_default.accent_hover;
        pal.accent_press = lib_default.accent_press;
    }

    match fg_op {
        OverrideOp::Set(fg) => {
            pal.on_accent = fg;
        }
        OverrideOp::Reset => {
            pal.on_accent = lib_default.on_accent;
        }
        OverrideOp::Inherit => {
            if accent_changed {
                pal.on_accent = auto_foreground(pal.accent, ContrastThreshold::Text)
                    .ok_or_else(|| BricksError::contrast("contrast.auto_fg_failed"))?;
            }
        }
    }
    Ok(pal)
}

fn apply_accent_overrides(
    pal: SemanticPalette,
    lib_default: SemanticPalette,
    overrides: &ScopeOverrides,
    mode: ThemeMode,
) -> Result<SemanticPalette, BricksError> {
    let (bg_op, fg_op) = match mode {
        ThemeMode::Light => (
            effective_mode_op(overrides.light_accent_bg, overrides.accent_bg),
            effective_mode_op(overrides.light_accent_fg, overrides.accent_fg),
        ),
        ThemeMode::Dark => (
            effective_mode_op(overrides.dark_accent_bg, overrides.accent_bg),
            effective_mode_op(overrides.dark_accent_fg, overrides.accent_fg),
        ),
    };
    apply_single_mode_accent(pal, lib_default, bg_op, fg_op)
}
