//! 零依賴嚴格 `.bricks.json` 主題解析與安全邊界驗證器（INV-09、INV-12、INV-25）。
//!
//! 實作主題格式規格第 3–4 節規則：
//! - 嚴格 UTF-8，拒絕 BOM（`0xEF 0xBB 0xBF`）。
//! - 顯式堆疊限制巢狀深度最多 64 層（不以遞迴堆疊承擔外部輸入）。
//! - 拒絕註解、尾逗號、單引號、浮點數、指數、`NaN`、`Infinity`、重複鍵與未知語義欄位。
//! - 拒絕任意 CSS、URL 與程式碼逃生口。

use bricks_tokens::{
    BackgroundSpec, BrandPreset, BricksError, Color, CustomColorSeed, Density, ImageAnchor,
    ImageAssetId, ImageBlend, ImageFit, ImageLayerSpec, PatternKind, RadiusScale, StyleArchetype,
    SurfaceStyle,
};

use crate::theme::{OverrideOp, ThemeSpec};

const MAX_JSON_DEPTH: usize = 64;
const MAX_SOURCE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedThemeHeader {
    pub id: String,
    pub format_version: u32,
    pub spec: ThemeSpec,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum JsonVal {
    Object(Vec<(String, JsonVal)>),
    Array(Vec<JsonVal>),
    Str(String),
    Int(i64),
    Bool(bool),
}

/// 供 `bricks-resolve` 內部（快照 metadata、DTCG 匯入器）重用有界嚴格 JSON 語法器。
pub(crate) fn parse_strict_json_value(
    raw: &[u8],
    max_bytes: usize,
    max_depth: usize,
) -> Result<JsonVal, BricksError> {
    read_document(raw, max_bytes, max_depth, false)
}

/// <summary>只有資源索引的兩個頂層記錄陣列可使用較大的索引容量。</summary>
pub(crate) fn parse_asset_index(raw: &[u8]) -> Result<JsonVal, BricksError> {
    read_document(raw, 16 * 1024 * 1024, MAX_JSON_DEPTH, true)
}

/// <summary>共用長度、編碼與深度檢查，避免讀取器間的接受範圍不同。</summary>
fn read_document(
    raw: &[u8],
    max_bytes: usize,
    max_depth: usize,
    index: bool,
) -> Result<JsonVal, BricksError> {
    if raw.len() > max_bytes {
        return Err(BricksError::format("json.too_large"));
    }
    if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Err(BricksError::format("json.bom_forbidden"));
    }
    let text = core::str::from_utf8(raw).map_err(|_| BricksError::format("json.invalid_utf8"))?;
    parse_strict_json_with_depth(text, max_depth, index)
}

enum Frame {
    Obj {
        entries: Vec<(String, JsonVal)>,
        seen: std::collections::BTreeSet<String>,
        pending_key: Option<String>,
        expect_colon: bool,
        expect_comma_or_end: bool,
    },
    Arr {
        items: Vec<JsonVal>,
        limit: usize,
        expect_comma_or_end: bool,
    },
}

/// <summary>嚴格解析 `.bricks.json` 並驗證主題結構與 WCAG 對比。</summary>
pub fn parse_bricks_theme_json(raw: &[u8]) -> Result<ParsedThemeHeader, BricksError> {
    parse_and_compile_bricks_theme_json(raw).map(|(doc, _)| doc)
}

/// <summary>解析結構後交給唯一的編譯入口完整驗證。</summary>
fn read_theme(raw: &[u8], catalog: &crate::AssetCatalog) -> Result<ParsedThemeHeader, BricksError> {
    let root = parse_strict_json_value(raw, MAX_SOURCE_BYTES, MAX_JSON_DEPTH)?;
    let JsonVal::Object(entries) = root else {
        return Err(BricksError::format("json.root_must_be_object"));
    };

    let mut format_ok = false;
    let mut format_version: Option<u32> = None;
    let mut theme_id: Option<String> = None;
    let mut spec = ThemeSpec::default();
    let mut declarations = Vec::new();

    for (key, val) in entries {
        match key.as_str() {
            "format" => match val {
                JsonVal::Str(s) if s == "bricks-theme" => format_ok = true,
                _ => return Err(BricksError::format("theme.invalid_format")),
            },
            "formatVersion" => match val {
                JsonVal::Int(1) => format_version = Some(1),
                _ => return Err(BricksError::format("theme.unsupported_version")),
            },
            "id" => match val {
                JsonVal::Str(s) if is_valid_theme_id(&s) => theme_id = Some(s),
                _ => return Err(BricksError::format("theme.invalid_id")),
            },
            "name" => match val {
                JsonVal::Str(s) if !s.is_empty() && s.chars().count() <= 128 => {}
                _ => return Err(BricksError::format("theme.invalid_name")),
            },
            "archetype" => match val {
                JsonVal::Str(s) => {
                    spec.default_archetype = match s.as_str() {
                        "standard" => StyleArchetype::Standard,
                        "cyberpunk" => StyleArchetype::Cyberpunk,
                        "anime" => StyleArchetype::Anime,
                        "manga" => StyleArchetype::Manga,
                        "game-scifi" => StyleArchetype::GameScifi,
                        "game-rpg" => StyleArchetype::GameRpg,
                        "game-pixel" => StyleArchetype::GamePixel,
                        "game-cozy" => StyleArchetype::GameCozy,
                        "game-esports" => StyleArchetype::GameEsports,
                        "bento" => StyleArchetype::Bento,
                        "custom" => StyleArchetype::Custom,
                        _ => return Err(BricksError::format("theme.unknown_archetype")),
                    };
                }
                _ => return Err(BricksError::format("theme.archetype_type")),
            },
            "brand" => match val {
                JsonVal::Str(s) => {
                    spec.default_brand = match s.as_str() {
                        "blue" => BrandPreset::Blue,
                        "clay" => BrandPreset::Clay,
                        "sage" => BrandPreset::Sage,
                        "plum" => BrandPreset::Plum,
                        "slate" => BrandPreset::Slate,
                        "teal" => BrandPreset::Teal,
                        "rose" => BrandPreset::Rose,
                        "amber" => BrandPreset::Amber,
                        "cyberpunk" => BrandPreset::Cyberpunk,
                        "anime" => BrandPreset::Anime,
                        "manga" => BrandPreset::Manga,
                        "game-scifi" => BrandPreset::GameScifi,
                        "game-rpg" => BrandPreset::GameRpg,
                        "game-pixel" => BrandPreset::GamePixel,
                        "game-cozy" => BrandPreset::GameCozy,
                        "game-esports" => BrandPreset::GameEsports,
                        "frost" => BrandPreset::Frost,
                        "nordic" => BrandPreset::Nordic,
                        _ => return Err(BricksError::format("theme.unknown_brand")),
                    };
                }
                _ => return Err(BricksError::format("theme.brand_type")),
            },
            "surface" => match val {
                JsonVal::Str(s) => {
                    spec.default_surface = match s.as_str() {
                        "clean" => SurfaceStyle::Clean,
                        "elevated" => SurfaceStyle::Elevated,
                        "flat" => SurfaceStyle::Flat,
                        "glass" => SurfaceStyle::Glass,
                        "outlined" => SurfaceStyle::Outlined,
                        "neon" => SurfaceStyle::Neon,
                        "cel" => SurfaceStyle::Cel,
                        "comic" => SurfaceStyle::Comic,
                        "pixel" => SurfaceStyle::Pixel,
                        "hud" => SurfaceStyle::Hud,
                        "gilded" => SurfaceStyle::Gilded,
                        "bento" => SurfaceStyle::Bento,
                        _ => return Err(BricksError::format("theme.unknown_surface")),
                    };
                }
                _ => return Err(BricksError::format("theme.surface_type")),
            },
            "radius" => match val {
                JsonVal::Str(s) => {
                    spec.default_radius = match s.as_str() {
                        "sharp" => RadiusScale::Sharp,
                        "rounded" => RadiusScale::Rounded,
                        "soft" => RadiusScale::Soft,
                        _ => return Err(BricksError::format("theme.unknown_radius")),
                    };
                }
                _ => return Err(BricksError::format("theme.radius_type")),
            },
            "density" => match val {
                JsonVal::Str(s) => {
                    spec.default_density = match s.as_str() {
                        "comfortable" => Density::Comfortable,
                        "normal" => Density::Normal,
                        "compact" => Density::Compact,
                        _ => return Err(BricksError::format("theme.unknown_density")),
                    };
                }
                _ => return Err(BricksError::format("theme.density_type")),
            },
            "accent" => match val {
                JsonVal::Str(s) => {
                    let c = parse_opaque_hex(&s)?;
                    spec.root_overrides.accent_bg = OverrideOp::Set(c);
                }
                _ => return Err(BricksError::format("theme.accent_type")),
            },
            "lightAccent" => match val {
                JsonVal::Str(s) => {
                    let c = parse_opaque_hex(&s)?;
                    spec.root_overrides.light_accent_bg = OverrideOp::Set(c);
                }
                _ => return Err(BricksError::format("theme.accent_type")),
            },
            "darkAccent" => match val {
                JsonVal::Str(s) => {
                    let c = parse_opaque_hex(&s)?;
                    spec.root_overrides.dark_accent_bg = OverrideOp::Set(c);
                }
                _ => return Err(BricksError::format("theme.accent_type")),
            },
            "customColors" => {
                spec.default_custom_colors = Some(parse_custom_colors(val)?);
            }
            "background" => {
                spec.default_background = Some(parse_background_spec(val)?);
            }
            "borderWidth" => match val {
                JsonVal::Int(n) if (1..=4).contains(&n) => {
                    spec.default_border_width_px = n as u8;
                }
                _ => return Err(BricksError::format("theme.invalid_border_width")),
            },
            "shadowOffset" => match val {
                JsonVal::Int(n) if (0..=12).contains(&n) => {
                    spec.default_shadow_offset_px = n as u8;
                }
                _ => return Err(BricksError::format("theme.invalid_shadow_offset")),
            },
            "glowIntensity" => match val {
                JsonVal::Int(n) if (0..=100).contains(&n) => {
                    spec.default_glow_intensity_pct = n as u8;
                }
                _ => return Err(BricksError::format("theme.invalid_glow_intensity")),
            },
            "modes" | "scopes" | "resources" => declarations.push((key, val)),
            "options" => {
                // 唯一允許的前向相容非語義提示區，不得影響解析結果
                if !matches!(val, JsonVal::Object(_)) {
                    return Err(BricksError::format("theme.options_must_be_object"));
                }
            }
            _ => return Err(BricksError::format("theme.unknown_field")),
        }
    }

    if !format_ok {
        return Err(BricksError::format("theme.missing_format"));
    }
    let version = format_version.ok_or_else(|| BricksError::format("theme.missing_version"))?;
    let id = theme_id.ok_or_else(|| BricksError::format("theme.missing_id"))?;
    if !declarations.is_empty() {
        spec.declarations = Some(std::sync::Arc::new(crate::ThemeDeclarations::parse(
            JsonVal::Object(declarations),
            &mut spec.scopes,
            catalog,
        )?));
    }

    Ok(ParsedThemeHeader {
        id,
        format_version: version,
        spec,
    })
}

/// <summary>一次解析並編譯嚴格 `.bricks.json`，避免呼叫端二次編譯重複耗費成本。</summary>
pub fn parse_and_compile_bricks_theme_json(
    raw: &[u8],
) -> Result<(ParsedThemeHeader, crate::theme::ResolvedSnapshot), BricksError> {
    parse_bricks_theme_with_assets(raw, &crate::AssetCatalog::default())
}

/// <summary>只允許引用已核准的宿主資源，整份解析、引用與實際配色檢查全部通過後才回傳。</summary>
pub fn parse_bricks_theme_with_assets(
    raw: &[u8],
    catalog: &crate::AssetCatalog,
) -> Result<(ParsedThemeHeader, crate::ResolvedSnapshot), BricksError> {
    let parsed = read_theme(raw, catalog)?;
    // 預先驗證是否能編譯通過全部 WCAG 對比檢查
    let snapshot = crate::theme::ResolvedSnapshot::compile(&parsed.spec)?;
    Ok((parsed, snapshot))
}

/// <summary>確定性序列化 `ThemeSpec` 為嚴格 `.bricks.json`（單檔自我包含、可無損往復解析）。</summary>
pub fn serialize_bricks_theme_json(
    theme_id: &str,
    spec: &ThemeSpec,
) -> Result<String, BricksError> {
    if !is_valid_theme_id(theme_id) {
        return Err(BricksError::format("theme.invalid_id"));
    }
    let _ = crate::theme::ResolvedSnapshot::compile(spec)?;
    let mut out = String::with_capacity(256);
    out.push_str("{\"format\":\"bricks-theme\",\"formatVersion\":1,\"id\":\"");
    out.push_str(theme_id);
    out.push_str("\",\"archetype\":\"");
    out.push_str(spec.default_archetype.as_str());
    out.push_str("\",\"brand\":\"");
    out.push_str(spec.default_brand.as_str());
    out.push_str("\",\"surface\":\"");
    out.push_str(spec.default_surface.as_str());
    out.push_str("\",\"radius\":\"");
    out.push_str(spec.default_radius.as_str());
    out.push_str("\",\"density\":\"");
    out.push_str(spec.default_density.as_str());
    out.push_str("\",\"borderWidth\":");
    out.push_str(&spec.default_border_width_px.to_string());
    out.push_str(",\"shadowOffset\":");
    out.push_str(&spec.default_shadow_offset_px.to_string());
    out.push_str(",\"glowIntensity\":");
    out.push_str(&spec.default_glow_intensity_pct.to_string());
    if let OverrideOp::Set(c) = spec.root_overrides.light_accent_bg {
        out.push_str(",\"lightAccent\":\"");
        out.push_str(&c.to_string());
        out.push('"');
    }
    if let OverrideOp::Set(c) = spec.root_overrides.dark_accent_bg {
        out.push_str(",\"darkAccent\":\"");
        out.push_str(&c.to_string());
        out.push('"');
    }
    if let Some(seed) = spec.default_custom_colors {
        out.push_str(",\"customColors\":{\"accent\":\"");
        out.push_str(&seed.accent.to_string());
        out.push('"');
        if let Some(sec) = seed.secondary {
            out.push_str(",\"secondary\":\"");
            out.push_str(&sec.to_string());
            out.push('"');
        }
        if let Some(p) = seed.paper {
            out.push_str(",\"paper\":\"");
            out.push_str(&p.to_string());
            out.push('"');
        }
        if let Some(s) = seed.surface {
            out.push_str(",\"surface\":\"");
            out.push_str(&s.to_string());
            out.push('"');
        }
        out.push_str(",\"autoAdjust\":");
        out.push_str(if seed.auto_adjust { "true" } else { "false" });
        out.push('}');
    }
    if let Some(declarations) = &spec.declarations {
        out.push(',');
        out.push_str(declarations.fields());
    }
    out.push('}');
    if out.len() > MAX_SOURCE_BYTES {
        return Err(BricksError::limit_exceeded("json.too_large"));
    }
    Ok(out)
}

pub(crate) fn is_valid_theme_id(s: &str) -> bool {
    if s.is_empty() || s.len() > 128 {
        return false;
    }
    let bytes = s.as_bytes();
    if !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-'))
}

pub(crate) fn parse_opaque_hex(s: &str) -> Result<Color, BricksError> {
    let c = Color::parse_hex(s).ok_or_else(|| BricksError::format("theme.invalid_color"))?;
    if !c.is_opaque() {
        return Err(BricksError::format("theme.accent_must_be_opaque"));
    }
    Ok(c)
}

fn parse_custom_colors(val: JsonVal) -> Result<CustomColorSeed, BricksError> {
    let JsonVal::Object(entries) = val else {
        return Err(BricksError::format("theme.custom_colors_type"));
    };
    let mut accent: Option<Color> = None;
    let mut secondary: Option<Color> = None;
    let mut paper: Option<Color> = None;
    let mut surface: Option<Color> = None;
    let mut auto_adjust = true;
    for (k, v) in entries {
        match k.as_str() {
            "accent" => match v {
                JsonVal::Str(s) => accent = Some(parse_opaque_hex(&s)?),
                _ => return Err(BricksError::format("theme.invalid_color")),
            },
            "secondary" => match v {
                JsonVal::Str(s) => secondary = Some(parse_opaque_hex(&s)?),
                _ => return Err(BricksError::format("theme.invalid_color")),
            },
            "paper" => match v {
                JsonVal::Str(s) => paper = Some(parse_opaque_hex(&s)?),
                _ => return Err(BricksError::format("theme.invalid_color")),
            },
            "surface" => match v {
                JsonVal::Str(s) => surface = Some(parse_opaque_hex(&s)?),
                _ => return Err(BricksError::format("theme.invalid_color")),
            },
            "autoAdjust" => match v {
                JsonVal::Bool(b) => auto_adjust = b,
                _ => return Err(BricksError::format("theme.custom_colors_type")),
            },
            _ => return Err(BricksError::format("theme.unknown_field")),
        }
    }
    let accent = accent.ok_or_else(|| BricksError::format("theme.missing_custom_accent"))?;
    Ok(CustomColorSeed {
        accent,
        secondary,
        paper,
        surface,
        auto_adjust,
    })
}

fn parse_background_spec(val: JsonVal) -> Result<BackgroundSpec, BricksError> {
    let JsonVal::Object(entries) = val else {
        return Err(BricksError::format("theme.background_type"));
    };
    let mut kind: Option<String> = None;
    let mut color: Option<Color> = None;
    let mut start: Option<Color> = None;
    let mut end: Option<Color> = None;
    let mut angle: i64 = 135;
    let mut cx: Option<i64> = None;
    let mut cy: Option<i64> = None;
    let mut pattern: Option<PatternKind> = None;
    let mut opacity: Option<i64> = None;
    let mut cell_px: i64 = 16;
    let mut asset_id: Option<u64> = None;
    let mut fit = ImageFit::Cover;
    let mut anchor = ImageAnchor::Center;
    let mut blend = ImageBlend::Normal;
    let mut blur: i64 = 0;
    let mut scrim_color = Color::hex(0x0F172A);
    let mut scrim_opacity: i64 = 45;

    for (k, v) in entries {
        match k.as_str() {
            "kind" => match v {
                JsonVal::Str(s) => kind = Some(s),
                _ => return Err(BricksError::format("theme.background_type")),
            },
            "color" | "base" => match v {
                JsonVal::Str(s) => {
                    if color.is_some() {
                        return Err(BricksError::format("theme.duplicate_bg_alias"));
                    }
                    color = Some(parse_opaque_hex(&s)?);
                }
                _ => return Err(BricksError::format("theme.invalid_color")),
            },
            "start" | "primary" => match v {
                JsonVal::Str(s) => {
                    if start.is_some() {
                        return Err(BricksError::format("theme.duplicate_bg_alias"));
                    }
                    start = Some(parse_opaque_hex(&s)?);
                }
                _ => return Err(BricksError::format("theme.invalid_color")),
            },
            "end" | "secondary" | "ink" => match v {
                JsonVal::Str(s) => {
                    if end.is_some() {
                        return Err(BricksError::format("theme.duplicate_bg_alias"));
                    }
                    end = Some(parse_opaque_hex(&s)?);
                }
                _ => return Err(BricksError::format("theme.invalid_color")),
            },
            "angleDeg" => match v {
                JsonVal::Int(n) => angle = n,
                _ => return Err(BricksError::format("theme.background_type")),
            },
            "centerX" | "focalX" => match v {
                JsonVal::Int(n) => {
                    if cx.is_some() {
                        return Err(BricksError::format("theme.duplicate_bg_alias"));
                    }
                    cx = Some(n);
                }
                _ => return Err(BricksError::format("theme.background_type")),
            },
            "centerY" | "focalY" => match v {
                JsonVal::Int(n) => {
                    if cy.is_some() {
                        return Err(BricksError::format("theme.duplicate_bg_alias"));
                    }
                    cy = Some(n);
                }
                _ => return Err(BricksError::format("theme.background_type")),
            },
            "pattern" => match v {
                JsonVal::Str(s) => {
                    pattern = Some(
                        s.parse::<PatternKind>()
                            .map_err(|_| BricksError::format("theme.unknown_pattern"))?,
                    );
                }
                _ => return Err(BricksError::format("theme.background_type")),
            },
            "opacityPct" => match v {
                JsonVal::Int(n) => opacity = Some(n),
                _ => return Err(BricksError::format("theme.background_type")),
            },
            "cellPx" => match v {
                JsonVal::Int(n) => cell_px = n,
                _ => return Err(BricksError::format("theme.background_type")),
            },
            "assetId" => match v {
                JsonVal::Int(n) if n > 0 => asset_id = Some(n as u64),
                _ => return Err(BricksError::format("theme.invalid_asset_id")),
            },
            "fit" => match v {
                JsonVal::Str(s) => {
                    fit = match s.as_str() {
                        "cover" => ImageFit::Cover,
                        "contain" => ImageFit::Contain,
                        "fill" => ImageFit::Fill,
                        "tile" => ImageFit::Tile,
                        _ => return Err(BricksError::format("theme.background_type")),
                    };
                }
                _ => return Err(BricksError::format("theme.background_type")),
            },
            "anchor" => match v {
                JsonVal::Str(s) => {
                    anchor = match s.as_str() {
                        "center" => ImageAnchor::Center,
                        "top" => ImageAnchor::Top,
                        "bottom" => ImageAnchor::Bottom,
                        "left" => ImageAnchor::Left,
                        "right" => ImageAnchor::Right,
                        _ => return Err(BricksError::format("theme.background_type")),
                    };
                }
                _ => return Err(BricksError::format("theme.background_type")),
            },
            "blend" => match v {
                JsonVal::Str(s) => {
                    blend = match s.as_str() {
                        "normal" => ImageBlend::Normal,
                        "multiply" => ImageBlend::Multiply,
                        "screen" => ImageBlend::Screen,
                        "overlay" => ImageBlend::Overlay,
                        _ => return Err(BricksError::format("theme.background_type")),
                    };
                }
                _ => return Err(BricksError::format("theme.background_type")),
            },
            "blurPx" => match v {
                JsonVal::Int(n) => blur = n,
                _ => return Err(BricksError::format("theme.background_type")),
            },
            "scrimColor" => match v {
                JsonVal::Str(s) => scrim_color = parse_opaque_hex(&s)?,
                _ => return Err(BricksError::format("theme.invalid_color")),
            },
            "scrimOpacityPct" => match v {
                JsonVal::Int(n) => scrim_opacity = n,
                _ => return Err(BricksError::format("theme.background_type")),
            },
            _ => return Err(BricksError::format("theme.unknown_field")),
        }
    }

    let bg = match kind.as_deref() {
        Some("solid") => BackgroundSpec::Solid(
            color.ok_or_else(|| BricksError::format("theme.missing_bg_color"))?,
        ),
        Some("linearGradient") => {
            if !(0..360).contains(&angle) {
                return Err(BricksError::format("bg.invalid_linear_gradient"));
            }
            BackgroundSpec::LinearGradient {
                angle_deg: angle as u16,
                start: start.ok_or_else(|| BricksError::format("theme.missing_bg_color"))?,
                end: end.ok_or_else(|| BricksError::format("theme.missing_bg_color"))?,
            }
        }
        Some("radialGlow") => {
            let cx_val = cx.unwrap_or(50);
            let cy_val = cy.unwrap_or(20);
            if !(0..=100).contains(&cx_val) || !(0..=100).contains(&cy_val) {
                return Err(BricksError::format("bg.invalid_radial_glow"));
            }
            BackgroundSpec::RadialGlow {
                center_x_pct: cx_val as u8,
                center_y_pct: cy_val as u8,
                primary: start.ok_or_else(|| BricksError::format("theme.missing_bg_color"))?,
                secondary: end.ok_or_else(|| BricksError::format("theme.missing_bg_color"))?,
            }
        }
        Some("pattern") => {
            let op_val = opacity.unwrap_or(20);
            if !(0..=100).contains(&op_val) || !(4..=128).contains(&cell_px) {
                return Err(BricksError::format("bg.invalid_pattern"));
            }
            BackgroundSpec::Pattern {
                kind: pattern.ok_or_else(|| BricksError::format("theme.unknown_pattern"))?,
                base: color.ok_or_else(|| BricksError::format("theme.missing_bg_color"))?,
                ink: end.ok_or_else(|| BricksError::format("theme.missing_bg_color"))?,
                opacity_pct: op_val as u8,
                cell_px: cell_px as u8,
            }
        }
        Some("image") => {
            let aid = asset_id
                .and_then(ImageAssetId::from_raw)
                .ok_or_else(|| BricksError::format("theme.invalid_asset_id"))?;
            let op_val = opacity.unwrap_or(100);
            let fx_val = cx.unwrap_or(50);
            let fy_val = cy.unwrap_or(50);
            if !(0..=100).contains(&op_val)
                || !(0..=32).contains(&blur)
                || !(0..=100).contains(&fx_val)
                || !(0..=100).contains(&fy_val)
                || !(0..=100).contains(&scrim_opacity)
            {
                return Err(BricksError::format("image.param_out_of_range"));
            }
            BackgroundSpec::Image(ImageLayerSpec {
                asset: aid,
                fit,
                anchor,
                blend,
                opacity_pct: op_val as u8,
                blur_px: blur as u8,
                focal_x_pct: fx_val as u8,
                focal_y_pct: fy_val as u8,
                scrim_color,
                scrim_opacity_pct: scrim_opacity as u8,
            })
        }
        _ => return Err(BricksError::format("theme.unknown_bg_kind")),
    };
    bg.validate()?;
    Ok(bg)
}

/// <summary>顯式棧有界解析，索引容量只適用於直接隸屬根物件的記錄陣列。</summary>
fn parse_strict_json_with_depth(
    src: &str,
    max_depth: usize,
    index: bool,
) -> Result<JsonVal, BricksError> {
    let bytes = src.as_bytes();
    let mut pos = 0usize;
    let mut stack: Vec<Frame> = Vec::new();
    let mut root: Option<JsonVal> = None;

    let skip_ws = |p: &mut usize| {
        while *p < bytes.len() && matches!(bytes[*p], b' ' | b'\t' | b'\r' | b'\n') {
            *p += 1;
        }
    };

    loop {
        skip_ws(&mut pos);
        if let Some(top) = stack.last_mut() {
            match top {
                Frame::Obj {
                    entries,
                    seen,
                    pending_key,
                    expect_colon,
                    expect_comma_or_end,
                } => {
                    if *expect_comma_or_end {
                        if pos >= bytes.len() {
                            return Err(BricksError::format("json.eof"));
                        }
                        match bytes[pos] {
                            b',' => {
                                pos += 1;
                                *expect_comma_or_end = false;
                                skip_ws(&mut pos);
                                if pos < bytes.len() && bytes[pos] == b'}' {
                                    return Err(BricksError::format("json.trailing_comma"));
                                }
                                continue;
                            }
                            b'}' => {
                                pos += 1;
                                let finished = match stack.pop() {
                                    Some(Frame::Obj { entries, .. }) => JsonVal::Object(entries),
                                    _ => return Err(BricksError::format("json.internal")),
                                };
                                attach_value(&mut stack, &mut root, finished)?;
                                continue;
                            }
                            _ => return Err(BricksError::format("json.expected_comma_or_close")),
                        }
                    }
                    if pending_key.is_none() {
                        if pos >= bytes.len() {
                            return Err(BricksError::format("json.eof"));
                        }
                        if bytes[pos] == b'}' && entries.is_empty() {
                            pos += 1;
                            let finished = match stack.pop() {
                                Some(Frame::Obj { entries, .. }) => JsonVal::Object(entries),
                                _ => return Err(BricksError::format("json.internal")),
                            };
                            attach_value(&mut stack, &mut root, finished)?;
                            continue;
                        }
                        let key = parse_string(bytes, &mut pos)?;
                        if !seen.insert(key.clone()) {
                            return Err(BricksError::format("json.duplicate_key"));
                        }
                        *pending_key = Some(key);
                        *expect_colon = true;
                        continue;
                    }
                    if *expect_colon {
                        if pos >= bytes.len() || bytes[pos] != b':' {
                            return Err(BricksError::format("json.expected_colon"));
                        }
                        pos += 1;
                        *expect_colon = false;
                        skip_ws(&mut pos);
                    }
                }
                Frame::Arr {
                    items,
                    expect_comma_or_end,
                    ..
                } => {
                    if *expect_comma_or_end {
                        if pos >= bytes.len() {
                            return Err(BricksError::format("json.eof"));
                        }
                        match bytes[pos] {
                            b',' => {
                                pos += 1;
                                *expect_comma_or_end = false;
                                skip_ws(&mut pos);
                                if pos < bytes.len() && bytes[pos] == b']' {
                                    return Err(BricksError::format("json.trailing_comma"));
                                }
                                continue;
                            }
                            b']' => {
                                pos += 1;
                                let finished = match stack.pop() {
                                    Some(Frame::Arr { items, .. }) => JsonVal::Array(items),
                                    _ => return Err(BricksError::format("json.internal")),
                                };
                                attach_value(&mut stack, &mut root, finished)?;
                                continue;
                            }
                            _ => return Err(BricksError::format("json.expected_comma_or_close")),
                        }
                    }
                    if pos < bytes.len() && bytes[pos] == b']' && items.is_empty() {
                        pos += 1;
                        let finished = match stack.pop() {
                            Some(Frame::Arr { items, .. }) => JsonVal::Array(items),
                            _ => return Err(BricksError::format("json.internal")),
                        };
                        attach_value(&mut stack, &mut root, finished)?;
                        continue;
                    }
                }
            }
        } else if root.is_some() {
            if pos != bytes.len() {
                return Err(BricksError::format("json.trailing_tokens"));
            }
            return root.ok_or_else(|| BricksError::format("json.empty"));
        }

        if pos >= bytes.len() {
            return Err(BricksError::format("json.eof"));
        }

        match bytes[pos] {
            b'{' => {
                if stack.len() >= max_depth {
                    return Err(BricksError::format("json.depth_exceeded"));
                }
                pos += 1;
                stack.push(Frame::Obj {
                    entries: Vec::new(),
                    seen: Default::default(),
                    pending_key: None,
                    expect_colon: false,
                    expect_comma_or_end: false,
                });
            }
            b'[' => {
                if stack.len() >= max_depth {
                    return Err(BricksError::format("json.depth_exceeded"));
                }
                pos += 1;
                let records = index
                    && matches!(stack.as_slice(),[Frame::Obj{pending_key:Some(key),..}] if matches!(key.as_str(),"fonts"|"icons"));
                stack.push(Frame::Arr {
                    items: Vec::new(),
                    limit: if records { 16384 } else { 4096 },
                    expect_comma_or_end: false,
                });
            }
            b'"' => {
                let s = parse_string(bytes, &mut pos)?;
                attach_value(&mut stack, &mut root, JsonVal::Str(s))?;
            }
            b't' => {
                if bytes.get(pos..pos + 4) == Some(b"true") {
                    pos += 4;
                    attach_value(&mut stack, &mut root, JsonVal::Bool(true))?;
                } else {
                    return Err(BricksError::format("json.invalid_literal"));
                }
            }
            b'f' => {
                if bytes.get(pos..pos + 5) == Some(b"false") {
                    pos += 5;
                    attach_value(&mut stack, &mut root, JsonVal::Bool(false))?;
                } else {
                    return Err(BricksError::format("json.invalid_literal"));
                }
            }
            b'-' | b'0'..=b'9' => {
                let n = parse_strict_int(bytes, &mut pos)?;
                attach_value(&mut stack, &mut root, JsonVal::Int(n))?;
            }
            _ => return Err(BricksError::format("json.unexpected_token")),
        }
    }
}

fn attach_value(
    stack: &mut [Frame],
    root: &mut Option<JsonVal>,
    val: JsonVal,
) -> Result<(), BricksError> {
    if let Some(top) = stack.last_mut() {
        match top {
            Frame::Obj {
                entries,
                pending_key,
                expect_comma_or_end,
                ..
            } => {
                let key = pending_key
                    .take()
                    .ok_or_else(|| BricksError::format("json.missing_key"))?;
                entries.push((key, val));
                *expect_comma_or_end = true;
            }
            Frame::Arr {
                items,
                expect_comma_or_end,
                limit,
            } => {
                if items.len() >= *limit {
                    return Err(BricksError::limit_exceeded("json.array_limit"));
                }
                items.push(val);
                *expect_comma_or_end = true;
            }
        }
    } else if root.is_none() {
        *root = Some(val);
    } else {
        return Err(BricksError::format("json.multiple_roots"));
    }
    Ok(())
}

fn parse_string(bytes: &[u8], pos: &mut usize) -> Result<String, BricksError> {
    if *pos >= bytes.len() || bytes[*pos] != b'"' {
        return Err(BricksError::format("json.expected_string"));
    }
    *pos += 1;
    let mut out = String::new();
    while *pos < bytes.len() {
        if out.len() > 4096 {
            return Err(BricksError::limit_exceeded("json.string_limit"));
        }
        let b = bytes[*pos];
        if b == b'"' {
            *pos += 1;
            return Ok(out);
        }
        if b < 0x20 {
            return Err(BricksError::format("json.control_char"));
        }
        if b == b'\\' {
            *pos += 1;
            if *pos >= bytes.len() {
                return Err(BricksError::format("json.eof"));
            }
            match bytes[*pos] {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'b' => out.push('\u{0008}'),
                b'f' => out.push('\u{000C}'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'u' => {
                    if *pos + 4 >= bytes.len() {
                        return Err(BricksError::format("json.bad_escape"));
                    }
                    let hex_bytes = &bytes[*pos + 1..*pos + 5];
                    if !hex_bytes.iter().all(u8::is_ascii_hexdigit) {
                        return Err(BricksError::format("json.bad_escape"));
                    }
                    let hex = core::str::from_utf8(hex_bytes)
                        .map_err(|_| BricksError::format("json.bad_escape"))?;
                    let code = u32::from_str_radix(hex, 16)
                        .map_err(|_| BricksError::format("json.bad_escape"))?;
                    *pos += 4;
                    if (0xD800..=0xDBFF).contains(&code) {
                        // 高代理碼點必須立即緊接 `\uXXXX` 低代理碼點
                        if *pos + 6 >= bytes.len()
                            || bytes[*pos + 1] != b'\\'
                            || bytes[*pos + 2] != b'u'
                        {
                            return Err(BricksError::format("json.unpaired_surrogate"));
                        }
                        let low_bytes = &bytes[*pos + 3..*pos + 7];
                        if !low_bytes.iter().all(u8::is_ascii_hexdigit) {
                            return Err(BricksError::format("json.bad_escape"));
                        }
                        let low_hex = core::str::from_utf8(low_bytes)
                            .map_err(|_| BricksError::format("json.bad_escape"))?;
                        let low = u32::from_str_radix(low_hex, 16)
                            .map_err(|_| BricksError::format("json.bad_escape"))?;
                        if !(0xDC00..=0xDFFF).contains(&low) {
                            return Err(BricksError::format("json.unpaired_surrogate"));
                        }
                        let combined = 0x10000 + (((code - 0xD800) << 10) | (low - 0xDC00));
                        let ch = char::from_u32(combined)
                            .ok_or_else(|| BricksError::format("json.unpaired_surrogate"))?;
                        out.push(ch);
                        *pos += 6;
                    } else if (0xDC00..=0xDFFF).contains(&code) {
                        return Err(BricksError::format("json.unpaired_surrogate"));
                    } else {
                        let ch = char::from_u32(code)
                            .ok_or_else(|| BricksError::format("json.unpaired_surrogate"))?;
                        out.push(ch);
                    }
                }
                _ => return Err(BricksError::format("json.bad_escape")),
            }
            *pos += 1;
        } else {
            // O(N) 線性掃描：依 UTF-8 起始位元組一次擷取 1..=4 位元組，杜絕 O(N^2) 全檔重掃 DoS
            let clen = if b < 0x80 {
                1
            } else if b & 0xE0 == 0xC0 {
                2
            } else if b & 0xF0 == 0xE0 {
                3
            } else if b & 0xF8 == 0xF0 {
                4
            } else {
                return Err(BricksError::format("json.invalid_utf8"));
            };
            if *pos + clen > bytes.len() {
                return Err(BricksError::format("json.invalid_utf8"));
            }
            let chunk = core::str::from_utf8(&bytes[*pos..*pos + clen])
                .map_err(|_| BricksError::format("json.invalid_utf8"))?;
            out.push_str(chunk);
            *pos += clen;
        }
    }
    Err(BricksError::format("json.unterminated_string"))
}

fn parse_strict_int(bytes: &[u8], pos: &mut usize) -> Result<i64, BricksError> {
    let start = *pos;
    let negative = bytes[*pos] == b'-';
    if negative {
        *pos += 1;
    }
    if *pos >= bytes.len() || !bytes[*pos].is_ascii_digit() {
        return Err(BricksError::format("json.invalid_number"));
    }
    if bytes[*pos] == b'0' && *pos + 1 < bytes.len() && bytes[*pos + 1].is_ascii_digit() {
        return Err(BricksError::format("json.leading_zero"));
    }
    let mut acc: i64 = 0;
    while *pos < bytes.len() && bytes[*pos].is_ascii_digit() {
        if *pos - start >= 32 {
            return Err(BricksError::format("json.number_too_long"));
        }
        let d = i64::from(bytes[*pos] - b'0');
        acc = if negative {
            acc.checked_mul(10)
                .and_then(|v| v.checked_sub(d))
                .ok_or_else(|| BricksError::format("json.int_overflow"))?
        } else {
            acc.checked_mul(10)
                .and_then(|v| v.checked_add(d))
                .ok_or_else(|| BricksError::format("json.int_overflow"))?
        };
        *pos += 1;
    }
    // 嚴格模式拒絕浮點小數、指數與負零
    if *pos < bytes.len() && matches!(bytes[*pos], b'.' | b'e' | b'E') {
        return Err(BricksError::format("json.float_forbidden"));
    }
    if negative && acc == 0 {
        return Err(BricksError::format("json.negative_zero_forbidden"));
    }
    Ok(acc)
}
