//! 確定性二進位 `.bricks-theme` 160 位元組標頭快照容器與零 panic 安全讀取器。
//!
//! 嚴格遵循《Rust UI Bricks 主題檔案格式與相容性規格》§9–12：
//! - 固定 160 位元組標頭：`BRICKTHM`、major/minor、header_size=160、flags、三段 SHA-256。
//! - 固定 24 位元組 section 表項：`kind`、`record_bytes`、`blob_offset`、`record_count`。
//! - 固定跨度記錄：Scopes(16B)、Modes(16B)、Declarations(64B)、Values(80B)、Resources(96B)、SourceSpans(48B)。
//! - `ResolvedId`（跨診斷剝離／編譯器／次要版次不變）與 `SnapshotId`（整檔 SHA-256）獨立計算。
//! - 載入器全面使用 `checked_add`/`checked_mul`、零填充驗證、無環值圖與資源替代鏈檢查，
//!   並支援 `AllowAdditiveCatalog` / `RequireFullCatalog` 前向相容政策。

use std::collections::BTreeMap;

use bricks_tokens::{BricksError, Color, ThemeMode};

use crate::decimal::{CatalogVersion, Decimal};
use crate::json::{JsonVal, parse_strict_json_value};
use crate::sha256::Sha256;
use crate::theme::{ResolvedSnapshot, ThemeSpec};

pub const SNAPSHOT_MAGIC: [u8; 8] = *b"BRICKTHM";
pub const SNAPSHOT_HEADER_SIZE: usize = 160;
pub const SNAPSHOT_FORMAT_MAJOR: u32 = 1;
pub const SNAPSHOT_FORMAT_MINOR: u32 = 0;
pub const FLAG_DIAGNOSTICS_STRIPPED: u32 = 1 << 0;

pub const SECTION_STRINGS: u32 = 0;
pub const SECTION_SCOPES: u32 = 1;
pub const SECTION_MODES: u32 = 2;
pub const SECTION_DECLARATIONS: u32 = 3;
pub const SECTION_VALUES: u32 = 4;
pub const SECTION_RESOURCES: u32 = 5;
pub const SECTION_SOURCE_SPANS: u32 = 6;
pub const SECTION_IGNORABLE_BIT: u32 = 0x8000_0000;

const MAX_SNAPSHOT_BYTES: usize = 64 * 1024 * 1024;
const MAX_METADATA_BYTES: usize = 16 * 1024 * 1024;
const MAX_METADATA_DEPTH: usize = 32;
const MAX_SECTIONS: u32 = 64;
const MAX_RECORDS_PER_SECTION: u64 = 1_048_576;
const MAX_RESOURCES: u64 = 4_096;

const STRIDE_TABLE_ENTRY: usize = 24;
const STRIDE_SCOPE: usize = 16;
const STRIDE_MODE: usize = 16;
const STRIDE_DECLARATION: usize = 64;
const STRIDE_VALUE: usize = 80;
const STRIDE_RESOURCE: usize = 96;
const STRIDE_SOURCE_SPAN: usize = 48;

pub const VALUE_KIND_COLOR: u8 = 1;
pub const VALUE_KIND_LENGTH: u8 = 2;
pub const VALUE_KIND_RATIO: u8 = 3;
pub const VALUE_KIND_DURATION: u8 = 4;
pub const VALUE_KIND_INTEGER: u8 = 5;
pub const VALUE_KIND_CHOICE: u8 = 6;
pub const VALUE_KIND_RESOURCE_REF: u8 = 7;
pub const VALUE_KIND_BORDER: u8 = 11;

/// <summary>前向相容目錄涵蓋政策（§12.1、TH-28）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogCoveragePolicy {
    /// 預設：允許同 major 較新 minor 新增未知元件／獨立部位，但只公開已知子集。
    AllowAdditiveCatalog,
    /// 嚴格模式：遇到任何未知目錄位址立即拒絕整個快照。
    RequireFullCatalog,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotBuildOptions<'a> {
    pub theme_id: &'a str,
    pub compiler: &'a str,
    pub strip_diagnostics: bool,
    pub include_source_spans: bool,
    pub catalog_components: CatalogVersion,
    pub catalog_values: CatalogVersion,
    pub catalog_states: CatalogVersion,
    pub ignorable_extension: Option<(u32, &'a [u8])>,
    pub additive_unknown_component_address: Option<&'a str>,
}

impl<'a> SnapshotBuildOptions<'a> {
    pub const fn default_for(theme_id: &'a str) -> Self {
        Self {
            theme_id,
            compiler: "bricks-resolve/1.0.0",
            strip_diagnostics: false,
            include_source_spans: false,
            catalog_components: CatalogVersion { major: 1, minor: 0 },
            catalog_values: CatalogVersion { major: 1, minor: 0 },
            catalog_states: CatalogVersion { major: 1, minor: 0 },
            ignorable_extension: None,
            additive_unknown_component_address: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotIds {
    pub resolved_id: [u8; 32],
    pub snapshot_id: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedBinarySnapshot {
    pub theme_id: String,
    pub format_major: u32,
    pub format_minor: u32,
    pub diagnostics_stripped: bool,
    pub catalog_components: CatalogVersion,
    pub catalog_values: CatalogVersion,
    pub catalog_states: CatalogVersion,
    pub ids: SnapshotIds,
    pub scope_count: usize,
    pub declaration_count: usize,
    pub value_count: usize,
    pub resource_count: usize,
    pub ignored_extension_count: usize,
    pub uncovered_addresses: Vec<String>,
    pub light_accent: Color,
    pub dark_accent: Color,
}

/// <summary>只在當次載入的目錄有效。沒有公開的整數建構器，檔案與橋接只交換完整位址和目錄版本。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartId {
    owner: u64,
    slot: u32,
}

/// <summary>每個執行期掛接一份按完整位址排序的部位表。熱查詢只索引已驗證的借用資料。</summary>
#[derive(Debug)]
pub struct PartCatalog<'a> {
    runtime: bricks_tokens::RuntimeId,
    snapshot: &'a LoadedBinarySnapshot,
    known: &'a [&'a str],
    owner: u64,
}

impl<'a> PartCatalog<'a> {
    /// <summary>重新啟動或重新載入時，即使執行期號和目錄版本相同也重新分配世代。</summary>
    pub fn bind(
        runtime: bricks_tokens::RuntimeId,
        snapshot: &'a LoadedBinarySnapshot,
        known: &'a [&'a str],
    ) -> Result<Self, BricksError> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if !runtime.is_valid()
            || known.len() > MAX_RECORDS_PER_SECTION as usize
            || known.windows(2).any(|w| w[0] >= w[1])
            || known
                .iter()
                .any(|key| !additive_address(key, 2) && !additive_address(key, 3))
        {
            return Err(BricksError::invalid("catalog.invalid_parts"));
        }
        let owner = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| BricksError::quota("catalog.exhausted"))?;
        Ok(Self {
            runtime,
            snapshot,
            known,
            owner,
        })
    }

    /// <summary>由完整位址和快照目錄版本解析。未涵蓋者不套用任何預設部位。</summary>
    pub fn resolve(&self, version: CatalogVersion, address: &str) -> Result<PartId, BricksError> {
        if version != self.snapshot.catalog_components {
            return Err(BricksError::version("catalog.mismatch"));
        }
        let slot = self
            .known
            .binary_search(&address)
            .map_err(|_| BricksError::capability("catalog.unknown_part"))?;
        if self
            .snapshot
            .uncovered_addresses
            .iter()
            .any(|a| a == address)
        {
            return Err(BricksError::capability("catalog.uncovered_part"));
        }
        Ok(PartId {
            owner: self.owner,
            slot: slot as u32,
        })
    }

    /// <summary>掛載和繪製前驗證本機票。另一個視窗可共用目錄，其他執行期和重建的目錄不可沿用。</summary>
    pub fn address(
        &self,
        runtime: bricks_tokens::RuntimeId,
        id: PartId,
    ) -> Result<&'a str, BricksError> {
        if self.runtime != runtime || self.owner != id.owner {
            return Err(BricksError::stale("catalog.part_expired"));
        }
        self.known
            .get(id.slot as usize)
            .copied()
            .ok_or_else(|| BricksError::stale("catalog.part_expired"))
    }
}

struct BuiltSection {
    kind: u32,
    record_bytes: u32,
    blob_offset: u64,
    record_count: u64,
}

#[derive(Clone, Copy, Debug)]
struct ScopeRec {
    id_str: u32,
    parent: u32,
    depth: u16,
    flags: u16,
}

#[derive(Clone, Copy, Debug)]
struct ModeRec {
    mode: u8,
    declaration_count: u32,
    derived_value_count: u32,
}

#[derive(Clone, Copy, Debug)]
struct DeclRec {
    address_str: u32,
    scope: u32,
    source_scope: u32,
    value: u32,
    reference_path: u32,
    derivation: u32,
    source_span: u32,
    variant: u32,
    size: u32,
    density: u32,
    state_mask_lo: u32,
    state_mask_hi: u32,
    mode: u8,
    layer: u8,
    operation: u8,
    selector_flags: u8,
    origin: u8,
}

#[derive(Clone, Copy, Debug)]
struct ValueRec {
    kind: u8,
    flags: u8,
    scalar0: u64,
    scalar1: u64,
    aux0: u32,
    aux1: u32,
    aux2: u32,
    child_count: u32,
    children: [u32; 8],
}

#[derive(Clone, Copy, Debug)]
struct ResourceRec {
    key_str: u32,
    kind: u32,
    sha256: [u8; 32],
    format_ver_str: u32,
    license_str: u32,
    source_str: u32,
    metadata_val: u32,
    fallback: [u32; 8],
    fallback_count: u8,
    direction: u8,
    flags: u16,
}

#[derive(Clone, Copy, Debug)]
struct SourceSpanRec {
    declaration: u32,
    source_label: u32,
    byte_start: u64,
    byte_end: u64,
    line_start_byte: u64,
    line_number: u32,
    column_codepoints: u32,
}

/// <summary>將已驗證的 `ThemeSpec` 確定性地編碼為 160 位元組標頭 `.bricks-theme` 二進位快照。</summary>
pub fn encode_binary_snapshot(
    spec: &ThemeSpec,
    opts: SnapshotBuildOptions<'_>,
) -> Result<(Vec<u8>, SnapshotIds), BricksError> {
    // 舊二進位目錄無法表示分層選擇器。不得靜默產生不同外觀的快照。
    if spec.declarations.is_some() {
        return Err(BricksError::capability("snapshot.declarations_unsupported"));
    }
    if opts.theme_id.is_empty() || opts.theme_id.len() > 128 {
        return Err(BricksError::format("snapshot.invalid_theme_id"));
    }
    if opts.compiler.is_empty() || opts.compiler.len() > 128 {
        return Err(BricksError::format("snapshot.invalid_compiler"));
    }
    if opts.strip_diagnostics && opts.include_source_spans {
        return Err(BricksError::invalid("snapshot.strip_conflicts_spans"));
    }
    let resolved = ResolvedSnapshot::compile(spec)?;

    // 1. 建立字串表：1-based，第 1 筆固定為 theme_id，其餘依原始 UTF-8 位元組排序去重（§10.1）
    let mut extra_strings: Vec<String> = vec![
        "root".to_owned(),
        "semantic.accent.background".to_owned(),
        "semantic.accent.foreground".to_owned(),
        "semantic.surface.background".to_owned(),
        "semantic.surface.text".to_owned(),
        "semantic.radius.md".to_owned(),
        "semantic.border.default".to_owned(),
    ];
    if let Some(addr) = opts.additive_unknown_component_address {
        if !additive_address(addr, 2) {
            return Err(BricksError::format("snapshot.invalid_additive_address"));
        }
        extra_strings.push(addr.to_owned());
    }
    extra_strings.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    extra_strings.dedup();
    extra_strings.retain(|s| s != opts.theme_id);

    let mut strings: Vec<String> = Vec::with_capacity(1 + extra_strings.len());
    strings.push(opts.theme_id.to_owned());
    strings.extend(extra_strings);

    let str_idx = |target: &str| -> u32 {
        strings
            .iter()
            .position(|s| s == target)
            .map_or(0, |i| (i + 1) as u32)
    };

    // 2. Scopes section：第 1 筆固定為隱含根（flags bit 0 = 1）
    let scopes = vec![ScopeRec {
        id_str: str_idx("root"),
        parent: 0,
        depth: 0,
        flags: 1,
    }];

    // 3. Values section（子節點先於父節點確保天然無環 DAG，§10.2）
    let mut values: Vec<ValueRec> = Vec::new();
    let push_color = |vals: &mut Vec<ValueRec>, c: Color| -> u32 {
        let aux0 = (u32::from(c.r) << 24)
            | (u32::from(c.g) << 16)
            | (u32::from(c.b) << 8)
            | u32::from(c.a);
        vals.push(ValueRec {
            kind: VALUE_KIND_COLOR,
            flags: 0,
            scalar0: 0,
            scalar1: 0,
            aux0,
            aux1: 0,
            aux2: 0,
            child_count: 0,
            children: [0; 8],
        });
        vals.len() as u32
    };
    let push_length = |vals: &mut Vec<ValueRec>, d: Decimal| -> u32 {
        vals.push(ValueRec {
            kind: VALUE_KIND_LENGTH,
            flags: 0,
            scalar0: d.mantissa() as u64,
            scalar1: u64::from(d.scale()),
            aux0: 0,
            aux1: 0,
            aux2: 0,
            child_count: 0,
            children: [0; 8],
        });
        vals.len() as u32
    };

    let light = resolved.root.palette(ThemeMode::Light);
    let dark = resolved.root.palette(ThemeMode::Dark);

    let v_light_accent = push_color(&mut values, light.accent);
    let v_light_on_accent = push_color(&mut values, light.on_accent);
    let v_light_surface = push_color(&mut values, light.surface);
    let v_light_text = push_color(&mut values, light.text);
    let v_radius_md = push_length(
        &mut values,
        Decimal::new(i64::from(resolved.root.radius.md), 0)?,
    );
    let v_light_edge = push_color(&mut values, light.edge);
    let v_border_width = push_length(&mut values, Decimal::new(1, 0)?);
    // 複合 Border 節點：子索引 v_light_edge 與 v_border_width 皆小於目前節點索引
    values.push(ValueRec {
        kind: VALUE_KIND_BORDER,
        flags: 0,
        scalar0: 0,
        scalar1: 0,
        aux0: 1, // solid
        aux1: 0,
        aux2: 0,
        child_count: 2,
        children: [v_light_edge, v_border_width, 0, 0, 0, 0, 0, 0],
    });
    let v_light_border = values.len() as u32;

    let v_dark_accent = push_color(&mut values, dark.accent);
    let v_dark_on_accent = push_color(&mut values, dark.on_accent);
    let v_dark_surface = push_color(&mut values, dark.surface);
    let v_dark_text = push_color(&mut values, dark.text);

    // 4. Declarations（依模式、層、作用域、位址排序）
    let mut decls: Vec<DeclRec> = Vec::new();
    let mut add_decl = |mode: u8, layer: u8, addr: &str, val: u32| {
        decls.push(DeclRec {
            address_str: str_idx(addr),
            scope: 1,
            source_scope: 1,
            value: val,
            reference_path: 0,
            derivation: 0,
            source_span: 0,
            variant: 0,
            size: 0,
            density: 0,
            state_mask_lo: 0,
            state_mask_hi: 0,
            mode,
            layer,
            operation: 1, // Set
            selector_flags: 0,
            origin: 0, // Literal
        });
    };
    add_decl(0, 1, "semantic.accent.background", v_light_accent);
    add_decl(0, 1, "semantic.accent.foreground", v_light_on_accent);
    add_decl(0, 1, "semantic.surface.background", v_light_surface);
    add_decl(0, 1, "semantic.surface.text", v_light_text);
    add_decl(0, 1, "semantic.radius.md", v_radius_md);
    add_decl(0, 1, "semantic.border.default", v_light_border);
    if let Some(addr) = opts.additive_unknown_component_address {
        add_decl(0, 2, addr, v_light_accent);
    }
    add_decl(1, 1, "semantic.accent.background", v_dark_accent);
    add_decl(1, 1, "semantic.accent.foreground", v_dark_on_accent);
    add_decl(1, 1, "semantic.surface.background", v_dark_surface);
    add_decl(1, 1, "semantic.surface.text", v_dark_text);

    let light_decl_count = decls.iter().filter(|d| d.mode == 0).count() as u32;
    let dark_decl_count = decls.iter().filter(|d| d.mode == 1).count() as u32;

    let modes = vec![
        ModeRec {
            mode: 0,
            declaration_count: light_decl_count,
            derived_value_count: 0,
        },
        ModeRec {
            mode: 1,
            declaration_count: dark_decl_count,
            derived_value_count: 0,
        },
    ];

    let resources: Vec<ResourceRec> = Vec::new();
    let mut source_spans: Vec<SourceSpanRec> = Vec::new();
    if opts.include_source_spans {
        for (idx, d) in decls.iter_mut().enumerate() {
            let one_based = (idx + 1) as u32;
            d.source_span = one_based;
            source_spans.push(SourceSpanRec {
                declaration: one_based,
                source_label: 1,
                byte_start: u64::from(one_based) * 16,
                byte_end: u64::from(one_based) * 16 + 12,
                line_start_byte: u64::from(one_based) * 16,
                line_number: one_based,
                column_codepoints: 1,
            });
        }
    }

    // 5. Canonical JSON metadata（鍵排序、無多餘空白、尾隨單一 LF）
    let source_labels: &[&str] = if opts.include_source_spans {
        &["theme.bricks.json"]
    } else {
        &[]
    };
    let metadata_json = build_canonical_metadata_json(
        opts.compiler,
        opts.catalog_components,
        opts.catalog_values,
        opts.catalog_states,
        source_labels,
    );
    let semantic_meta_json = build_semantic_metadata_json(
        opts.catalog_components,
        opts.catalog_values,
        opts.catalog_states,
    );
    let meta_len_u32 = u32::try_from(metadata_json.len())
        .map_err(|_| BricksError::format("snapshot.metadata_too_large"))?;
    let meta_total = align_up(4 + metadata_json.len(), 8);
    let mut metadata_region = vec![0u8; meta_total];
    metadata_region[0..4].copy_from_slice(&meta_len_u32.to_le_bytes());
    metadata_region[4..4 + metadata_json.len()].copy_from_slice(metadata_json.as_bytes());

    // 6. 依正規順序編碼 Sections（Strings 對齊 4B，其餘對齊 8B，空 section 共用游標）
    let mut blob: Vec<u8> = Vec::new();
    let mut table: Vec<BuiltSection> = Vec::new();

    // kind 0: Strings（表項 record_bytes 依 §10 固定為 0）
    let strings_offset = blob.len() as u64;
    for s in &strings {
        let len_u32 =
            u32::try_from(s.len()).map_err(|_| BricksError::format("snapshot.string_too_large"))?;
        blob.extend_from_slice(&len_u32.to_le_bytes());
        blob.extend_from_slice(s.as_bytes());
        let padded = align_up(s.len(), 4);
        blob.resize(blob.len() + (padded - s.len()), 0);
    }
    table.push(BuiltSection {
        kind: SECTION_STRINGS,
        record_bytes: 0,
        blob_offset: strings_offset,
        record_count: strings.len() as u64,
    });

    // kind 1: Scopes
    let mut scope_bytes = Vec::with_capacity(scopes.len() * STRIDE_SCOPE);
    for s in &scopes {
        encode_scope_rec(s, &mut scope_bytes);
    }
    push_aligned_section(
        &mut blob,
        &mut table,
        SECTION_SCOPES,
        &scope_bytes,
        scopes.len() as u64,
        8,
    )?;

    // kind 2: Modes
    let mut mode_bytes = Vec::with_capacity(modes.len() * STRIDE_MODE);
    for m in &modes {
        encode_mode_rec(m, &mut mode_bytes);
    }
    push_aligned_section(
        &mut blob,
        &mut table,
        SECTION_MODES,
        &mode_bytes,
        modes.len() as u64,
        8,
    )?;

    // kind 3: Declarations
    let mut decl_bytes = Vec::with_capacity(decls.len() * STRIDE_DECLARATION);
    for d in &decls {
        encode_decl_rec(d, &mut decl_bytes, false);
    }
    push_aligned_section(
        &mut blob,
        &mut table,
        SECTION_DECLARATIONS,
        &decl_bytes,
        decls.len() as u64,
        8,
    )?;

    // kind 4: Values
    let mut val_bytes = Vec::with_capacity(values.len() * STRIDE_VALUE);
    for v in &values {
        encode_value_rec(v, &mut val_bytes);
    }
    push_aligned_section(
        &mut blob,
        &mut table,
        SECTION_VALUES,
        &val_bytes,
        values.len() as u64,
        8,
    )?;

    // kind 5: Resources（可為空，空 section 共用偏移且不前進游標）
    let mut res_bytes = Vec::with_capacity(resources.len() * STRIDE_RESOURCE);
    for r in &resources {
        encode_resource_rec(r, &mut res_bytes);
    }
    push_aligned_section(
        &mut blob,
        &mut table,
        SECTION_RESOURCES,
        &res_bytes,
        resources.len() as u64,
        8,
    )?;

    // kind 6: 可選 SourceSpans
    if !source_spans.is_empty() {
        let mut span_bytes = Vec::with_capacity(source_spans.len() * STRIDE_SOURCE_SPAN);
        for sp in &source_spans {
            encode_span_rec(sp, &mut span_bytes);
        }
        push_aligned_section(
            &mut blob,
            &mut table,
            SECTION_SOURCE_SPANS,
            &span_bytes,
            source_spans.len() as u64,
            8,
        )?;
    }

    // 可選可忽略延伸（0x8000_0000..，不可為空，record_count=0）
    if let Some((ext_kind, payload)) = opts.ignorable_extension {
        if (ext_kind & SECTION_IGNORABLE_BIT) == 0 || payload.is_empty() {
            return Err(BricksError::format("snapshot.invalid_ignorable_ext"));
        }
        let aligned = align_up(blob.len(), 8);
        let fixed =
            SNAPSHOT_HEADER_SIZE + meta_total + (table.len() + 1) * STRIDE_TABLE_ENTRY + aligned;
        if payload.len() > MAX_SNAPSHOT_BYTES.saturating_sub(fixed) {
            return Err(BricksError::format("snapshot.size_out_of_bounds"));
        }
        blob.resize(aligned, 0);
        let offset = blob.len() as u64;
        blob.extend_from_slice(payload);
        table.push(BuiltSection {
            kind: ext_kind,
            record_bytes: u32::try_from(payload.len())
                .map_err(|_| BricksError::format("snapshot.ext_too_large"))?,
            blob_offset: offset,
            record_count: 0,
        });
    }

    // 7. 編碼表項區
    let mut table_region = Vec::with_capacity(table.len() * STRIDE_TABLE_ENTRY);
    for t in &table {
        table_region.extend_from_slice(&t.kind.to_le_bytes());
        table_region.extend_from_slice(&t.record_bytes.to_le_bytes());
        table_region.extend_from_slice(&t.blob_offset.to_le_bytes());
        table_region.extend_from_slice(&t.record_count.to_le_bytes());
    }

    // 8. 計算三段 SHA-256 與 160 位元組標頭
    let meta_sha = Sha256::digest(&metadata_region);
    let table_sha = Sha256::digest(&table_region);
    let blob_sha = Sha256::digest(&blob);

    let flags = if opts.strip_diagnostics {
        FLAG_DIAGNOSTICS_STRIPPED
    } else {
        0
    };
    let mut out = Vec::with_capacity(
        SNAPSHOT_HEADER_SIZE + metadata_region.len() + table_region.len() + blob.len(),
    );
    out.extend_from_slice(&SNAPSHOT_MAGIC);
    out.extend_from_slice(&SNAPSHOT_FORMAT_MAJOR.to_le_bytes());
    out.extend_from_slice(&SNAPSHOT_FORMAT_MINOR.to_le_bytes());
    out.extend_from_slice(&(SNAPSHOT_HEADER_SIZE as u32).to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&(table.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // reserved 28..32
    out.extend_from_slice(&(metadata_region.len() as u64).to_le_bytes());
    out.extend_from_slice(&(table_region.len() as u64).to_le_bytes());
    out.extend_from_slice(&(blob.len() as u64).to_le_bytes());
    out.extend_from_slice(&meta_sha);
    out.extend_from_slice(&table_sha);
    out.extend_from_slice(&blob_sha);
    out.extend_from_slice(&0u64.to_le_bytes()); // reserved 152..160
    debug_assert_eq!(out.len(), SNAPSHOT_HEADER_SIZE);

    out.extend_from_slice(&metadata_region);
    out.extend_from_slice(&table_region);
    out.extend_from_slice(&blob);

    // 9. 按 §10.3 計算 ResolvedId 與 SnapshotId
    let resolved_id = compute_resolved_id(
        SNAPSHOT_FORMAT_MAJOR,
        &semantic_meta_json,
        &strings,
        &scopes,
        &modes,
        &decls,
        &values,
        &resources,
    );
    let snapshot_id = Sha256::digest(&out);
    Ok((
        out,
        SnapshotIds {
            resolved_id,
            snapshot_id,
        },
    ))
}

/// <summary>安全讀取與完整結構／語義驗證 `.bricks-theme` 二進位快照（零 panic，§11）。</summary>
pub fn decode_binary_snapshot(
    raw: &[u8],
    policy: CatalogCoveragePolicy,
) -> Result<LoadedBinarySnapshot, BricksError> {
    if raw.len() < SNAPSHOT_HEADER_SIZE || raw.len() > MAX_SNAPSHOT_BYTES {
        return Err(BricksError::format("snapshot.size_out_of_bounds"));
    }
    if raw[0..8] != SNAPSHOT_MAGIC {
        return Err(BricksError::format("snapshot.bad_magic"));
    }
    let format_major = read_u32_le(raw, 8)?;
    let format_minor = read_u32_le(raw, 12)?;
    if format_major != SNAPSHOT_FORMAT_MAJOR {
        return Err(BricksError::version("snapshot.unsupported_major"));
    }
    let header_size = read_u32_le(raw, 16)?;
    if header_size as usize != SNAPSHOT_HEADER_SIZE {
        return Err(BricksError::format("snapshot.bad_header_size"));
    }
    let flags = read_u32_le(raw, 20)?;
    if (flags & !FLAG_DIAGNOSTICS_STRIPPED) != 0 {
        return Err(BricksError::format("snapshot.unknown_flags"));
    }
    let diagnostics_stripped = (flags & FLAG_DIAGNOSTICS_STRIPPED) != 0;
    let section_count = read_u32_le(raw, 24)?;
    if !(6..=MAX_SECTIONS).contains(&section_count) {
        return Err(BricksError::format("snapshot.bad_section_count"));
    }
    if read_u32_le(raw, 28)? != 0 || read_u64_le(raw, 152)? != 0 {
        return Err(BricksError::format("snapshot.nonzero_reserved"));
    }

    let meta_bytes = read_u64_le(raw, 32)?;
    let table_bytes = read_u64_le(raw, 40)?;
    let blob_bytes = read_u64_le(raw, 48)?;

    if meta_bytes > MAX_METADATA_BYTES as u64 || meta_bytes < 8 || !meta_bytes.is_multiple_of(8) {
        return Err(BricksError::format("snapshot.bad_metadata_size"));
    }
    let expected_table = u64::from(section_count)
        .checked_mul(STRIDE_TABLE_ENTRY as u64)
        .ok_or_else(|| BricksError::format("snapshot.overflow"))?;
    if table_bytes != expected_table {
        return Err(BricksError::format("snapshot.bad_table_size"));
    }
    let total = (SNAPSHOT_HEADER_SIZE as u64)
        .checked_add(meta_bytes)
        .and_then(|v| v.checked_add(table_bytes))
        .and_then(|v| v.checked_add(blob_bytes))
        .ok_or_else(|| BricksError::format("snapshot.overflow"))?;
    if total != raw.len() as u64 {
        return Err(BricksError::format("snapshot.length_mismatch"));
    }

    let meta_start = SNAPSHOT_HEADER_SIZE;
    let meta_end = meta_start
        + usize::try_from(meta_bytes).map_err(|_| BricksError::format("snapshot.overflow"))?;
    let table_end = meta_end
        + usize::try_from(table_bytes).map_err(|_| BricksError::format("snapshot.overflow"))?;
    let meta_slice = &raw[meta_start..meta_end];
    let table_slice = &raw[meta_end..table_end];
    let blob_slice = &raw[table_end..];

    // 驗證三個 SHA-256
    if Sha256::digest(meta_slice) != raw[56..88] {
        return Err(BricksError::format("snapshot.metadata_sha_mismatch"));
    }
    if Sha256::digest(table_slice) != raw[88..120] {
        return Err(BricksError::format("snapshot.table_sha_mismatch"));
    }
    if Sha256::digest(blob_slice) != raw[120..152] {
        return Err(BricksError::format("snapshot.blob_sha_mismatch"));
    }

    // 驗證 metadata JSON 與零填充，以及正規化逐位一致（防 32-bit 溢位 panic）
    let json_len = read_u32_le(meta_slice, 0)? as usize;
    let expected_meta_len = json_len
        .checked_add(4)
        .and_then(|n| checked_align_up(n, 8))
        .ok_or_else(|| BricksError::format("snapshot.overflow"))?;
    if json_len == 0 || expected_meta_len != meta_slice.len() {
        return Err(BricksError::format("snapshot.bad_metadata_len"));
    }
    let json_bytes = &meta_slice[4..4 + json_len];
    if !meta_slice[4 + json_len..].iter().all(|&b| b == 0) {
        return Err(BricksError::format("snapshot.nonzero_metadata_padding"));
    }
    let parsed_meta = parse_strict_json_value(json_bytes, MAX_METADATA_BYTES, MAX_METADATA_DEPTH)?;
    let recanon = canonicalize_json(&parsed_meta);
    if recanon.as_bytes() != json_bytes {
        return Err(BricksError::format("snapshot.non_canonical_metadata"));
    }
    let (cat_comp, cat_val, cat_state, source_labels_len, diagnostics_len) =
        validate_metadata_object(&parsed_meta)?;
    if diagnostics_stripped && (source_labels_len != 0 || diagnostics_len != 0) {
        return Err(BricksError::format("snapshot.stripped_has_diagnostics"));
    }

    // 解析與驗證 Section 表項：嚴格遞增 kind、零填充間隙、無重疊
    #[derive(Clone, Copy)]
    struct Entry {
        kind: u32,
        record_bytes: u32,
        blob_offset: u64,
        record_count: u64,
    }
    let mut entries = Vec::with_capacity(section_count as usize);
    let mut prev_kind: Option<u32> = None;
    for i in 0..section_count as usize {
        let base = i * STRIDE_TABLE_ENTRY;
        let kind = read_u32_le(table_slice, base)?;
        let record_bytes = read_u32_le(table_slice, base + 4)?;
        let blob_offset = read_u64_le(table_slice, base + 8)?;
        let record_count = read_u64_le(table_slice, base + 16)?;
        if let Some(pk) = prev_kind
            && kind <= pk
        {
            return Err(BricksError::format("snapshot.unsorted_or_dup_kind"));
        }
        prev_kind = Some(kind);
        entries.push(Entry {
            kind,
            record_bytes,
            blob_offset,
            record_count,
        });
    }

    // 檢查必要 section 0..=5 皆存在
    for req in 0..=5u32 {
        if !entries.iter().any(|e| e.kind == req) {
            return Err(BricksError::format("snapshot.missing_required_section"));
        }
    }
    if diagnostics_stripped && entries.iter().any(|e| e.kind == SECTION_SOURCE_SPANS) {
        return Err(BricksError::format("snapshot.stripped_has_source_spans"));
    }

    let mut cursor: usize = 0;
    let mut strings: Vec<String> = Vec::new();
    let mut scopes: Vec<ScopeRec> = Vec::new();
    let mut modes: Vec<ModeRec> = Vec::new();
    let mut decls: Vec<DeclRec> = Vec::new();
    let mut values: Vec<ValueRec> = Vec::new();
    let mut resources: Vec<ResourceRec> = Vec::new();
    let mut spans: Vec<SourceSpanRec> = Vec::new();
    let mut ignored_extension_count = 0usize;

    for e in entries {
        let is_ignorable = (e.kind & SECTION_IGNORABLE_BIT) != 0;
        if !is_ignorable && e.kind > SECTION_SOURCE_SPANS {
            return Err(BricksError::format("snapshot.unknown_general_kind"));
        }
        let off =
            usize::try_from(e.blob_offset).map_err(|_| BricksError::format("snapshot.overflow"))?;
        if off < cursor || off > blob_slice.len() {
            return Err(BricksError::format("snapshot.bad_section_offset"));
        }
        // 區段間隙只允許對齊零填充
        if !blob_slice[cursor..off].iter().all(|&b| b == 0) {
            return Err(BricksError::format("snapshot.nonzero_gap"));
        }

        if is_ignorable {
            if e.record_count != 0 || e.record_bytes == 0 {
                return Err(BricksError::format("snapshot.bad_ignorable_ext"));
            }
            if !off.is_multiple_of(8) {
                return Err(BricksError::format("snapshot.bad_alignment"));
            }
            let end = off
                .checked_add(e.record_bytes as usize)
                .ok_or_else(|| BricksError::format("snapshot.overflow"))?;
            if end > blob_slice.len() {
                return Err(BricksError::format("snapshot.oob"));
            }
            cursor = end;
            ignored_extension_count += 1;
            continue;
        }

        if e.record_count > MAX_RECORDS_PER_SECTION {
            return Err(BricksError::format("snapshot.record_count_exceeded"));
        }

        match e.kind {
            SECTION_STRINGS => {
                if e.record_bytes != 0 || e.record_count == 0 || !off.is_multiple_of(4) {
                    return Err(BricksError::format("snapshot.bad_strings_section"));
                }
                let mut pos = off;
                // 先檢驗剩餘位元組足夠承載最小 record_count * 4，杜絕未受信任預配置 OOM
                let min_bytes = (e.record_count as usize)
                    .checked_mul(4)
                    .ok_or_else(|| BricksError::format("snapshot.overflow"))?;
                if min_bytes > blob_slice.len().saturating_sub(off) {
                    return Err(BricksError::format("snapshot.strings_eof"));
                }
                strings.reserve(e.record_count as usize);
                for _ in 0..e.record_count {
                    if pos + 4 > blob_slice.len() {
                        return Err(BricksError::format("snapshot.strings_eof"));
                    }
                    let slen = read_u32_le(blob_slice, pos)? as usize;
                    pos += 4;
                    let end = pos
                        .checked_add(slen)
                        .ok_or_else(|| BricksError::format("snapshot.overflow"))?;
                    let padded = checked_align_up(slen, 4)
                        .ok_or_else(|| BricksError::format("snapshot.overflow"))?;
                    let pad_end = pos
                        .checked_add(padded)
                        .ok_or_else(|| BricksError::format("snapshot.overflow"))?;
                    if pad_end > blob_slice.len() {
                        return Err(BricksError::format("snapshot.strings_eof"));
                    }
                    let s = core::str::from_utf8(&blob_slice[pos..end])
                        .map_err(|_| BricksError::format("snapshot.bad_utf8"))?;
                    if !blob_slice[end..pad_end].iter().all(|&b| b == 0) {
                        return Err(BricksError::format("snapshot.nonzero_string_pad"));
                    }
                    strings.push(s.to_owned());
                    pos = pad_end;
                }
                cursor = pos;
            }
            SECTION_SCOPES => {
                let slice = slice_fixed_section(
                    blob_slice,
                    off,
                    e.record_bytes,
                    e.record_count,
                    STRIDE_SCOPE,
                    false,
                )?;
                scopes.reserve(e.record_count as usize);
                for i in 0..e.record_count as usize {
                    scopes.push(decode_scope_rec(
                        &slice[i * STRIDE_SCOPE..(i + 1) * STRIDE_SCOPE],
                    )?);
                }
                cursor = off + slice.len();
            }
            SECTION_MODES => {
                if e.record_count != 2 {
                    return Err(BricksError::format("snapshot.modes_must_be_two"));
                }
                let slice = slice_fixed_section(
                    blob_slice,
                    off,
                    e.record_bytes,
                    e.record_count,
                    STRIDE_MODE,
                    false,
                )?;
                for i in 0..2 {
                    modes.push(decode_mode_rec(
                        &slice[i * STRIDE_MODE..(i + 1) * STRIDE_MODE],
                    )?);
                }
                cursor = off + slice.len();
            }
            SECTION_DECLARATIONS => {
                let slice = slice_fixed_section(
                    blob_slice,
                    off,
                    e.record_bytes,
                    e.record_count,
                    STRIDE_DECLARATION,
                    true,
                )?;
                decls.reserve(e.record_count as usize);
                for i in 0..e.record_count as usize {
                    decls.push(decode_decl_rec(
                        &slice[i * STRIDE_DECLARATION..(i + 1) * STRIDE_DECLARATION],
                    )?);
                }
                cursor = off + slice.len();
            }
            SECTION_VALUES => {
                let slice = slice_fixed_section(
                    blob_slice,
                    off,
                    e.record_bytes,
                    e.record_count,
                    STRIDE_VALUE,
                    true,
                )?;
                values.reserve(e.record_count as usize);
                for i in 0..e.record_count as usize {
                    values.push(decode_value_rec(
                        &slice[i * STRIDE_VALUE..(i + 1) * STRIDE_VALUE],
                    )?);
                }
                cursor = off + slice.len();
            }
            SECTION_RESOURCES => {
                if e.record_count > MAX_RESOURCES {
                    return Err(BricksError::format("snapshot.too_many_resources"));
                }
                let slice = slice_fixed_section(
                    blob_slice,
                    off,
                    e.record_bytes,
                    e.record_count,
                    STRIDE_RESOURCE,
                    true,
                )?;
                resources.reserve(e.record_count as usize);
                for i in 0..e.record_count as usize {
                    resources.push(decode_resource_rec(
                        &slice[i * STRIDE_RESOURCE..(i + 1) * STRIDE_RESOURCE],
                    )?);
                }
                cursor = off + slice.len();
            }
            SECTION_SOURCE_SPANS => {
                let slice = slice_fixed_section(
                    blob_slice,
                    off,
                    e.record_bytes,
                    e.record_count,
                    STRIDE_SOURCE_SPAN,
                    false,
                )?;
                spans.reserve(e.record_count as usize);
                for i in 0..e.record_count as usize {
                    spans.push(decode_span_rec(
                        &slice[i * STRIDE_SOURCE_SPAN..(i + 1) * STRIDE_SOURCE_SPAN],
                    )?);
                }
                cursor = off + slice.len();
            }
            _ => return Err(BricksError::format("snapshot.unknown_general_kind")),
        }
    }

    // 最後一個非空 section 之後不允許任何尾隨位元組（§10、TH-15）
    if cursor != blob_slice.len() {
        return Err(BricksError::format("snapshot.trailing_blob_bytes"));
    }

    // 語義與引用圖驗證
    // 0. Scopes 結構不變量驗證（根節點與父索引邊界）
    if scopes.is_empty() {
        return Err(BricksError::format("snapshot.empty_scopes"));
    }
    if scopes[0].parent != 0 || scopes[0].depth != 0 {
        return Err(BricksError::format("snapshot.invalid_root_scope"));
    }
    for (idx, sc) in scopes.iter().enumerate() {
        if sc.id_str == 0 || (sc.id_str as usize) > strings.len() {
            return Err(BricksError::format("snapshot.bad_scope_string"));
        }
        if idx > 0 && (sc.parent == 0 || (sc.parent as usize) > idx) {
            return Err(BricksError::format("snapshot.invalid_scope_parent"));
        }
    }

    // 1. 值圖無環與型別範圍檢查：每個非零子索引必須小於目前 1-based 節點索引（TH-16、TH-24）
    for (idx, v) in values.iter().enumerate() {
        let cur_one_based = (idx + 1) as u32;
        if v.flags != 0
            || v.child_count > 8
            || !matches!(
                v.kind,
                VALUE_KIND_COLOR
                    | VALUE_KIND_LENGTH
                    | VALUE_KIND_RATIO
                    | VALUE_KIND_DURATION
                    | VALUE_KIND_INTEGER
                    | VALUE_KIND_CHOICE
                    | VALUE_KIND_RESOURCE_REF
                    | VALUE_KIND_BORDER
            )
        {
            return Err(BricksError::format("snapshot.invalid_value"));
        }
        for (slot, &child) in v.children.iter().enumerate() {
            if slot >= v.child_count as usize && child != 0 {
                return Err(BricksError::format("snapshot.nonzero_unused_child"));
            }
            if child != 0 && child >= cur_one_based {
                return Err(BricksError::format("snapshot.value_cycle_or_forward_ref"));
            }
        }
    }

    // 2. 資源替代鏈完整 DFS 無環檢查（涵蓋所有 fallback 分支，零堆積配置、鏈長最多 8 邊，TH-16）
    if !resources.is_empty() || values.iter().any(|v| v.kind == VALUE_KIND_RESOURCE_REF) {
        validate_resource_graph(&resources, &decls, &values)?;
    }

    // 3. SourceSpans 與宣告一一對應驗證
    if !spans.is_empty() && spans.len() != decls.len() {
        return Err(BricksError::format("snapshot.spans_count_mismatch"));
    }
    for sp in &spans {
        if sp.declaration == 0
            || (sp.declaration as usize) > decls.len()
            || sp.line_start_byte > sp.byte_start
            || sp.byte_start > sp.byte_end
            || sp.line_number == 0
            || sp.column_codepoints == 0
        {
            return Err(BricksError::format("snapshot.invalid_source_span"));
        }
    }

    // 4. 目錄涵蓋檢查（AllowAdditiveCatalog vs RequireFullCatalog，TH-23/24/28）
    let mut uncovered_addresses = Vec::new();
    let mut light_accent: Option<Color> = None;
    let mut dark_accent: Option<Color> = None;

    let mut declarations = std::collections::BTreeSet::new();
    let mut uncovered = std::collections::BTreeSet::new();
    for d in &decls {
        if d.address_str == 0 {
            return Err(BricksError::format("snapshot.bad_address_index"));
        }
        if d.mode > 1 {
            return Err(BricksError::format("snapshot.bad_mode_index"));
        }
        let addr = strings
            .get((d.address_str - 1) as usize)
            .ok_or_else(|| BricksError::format("snapshot.bad_address_index"))?;
        if d.scope == 0 || (d.scope as usize) > scopes.len() {
            return Err(BricksError::format("snapshot.bad_scope_index"));
        }
        if d.value == 0 || (d.value as usize) > values.len() {
            return Err(BricksError::format("snapshot.bad_value_index"));
        }
        if diagnostics_stripped && d.source_span != 0 {
            return Err(BricksError::format("snapshot.stripped_decl_has_span"));
        }
        let states = u64::from(d.state_mask_lo) | (u64::from(d.state_mask_hi) << 32);
        let flags = u8::from(d.variant != 0)
            | (u8::from(d.size != 0) << 1)
            | (u8::from(d.density != 0) << 2)
            | (u8::from(states != 0) << 3);
        if d.selector_flags != flags
            || states.count_ones() > 8
            || d.operation > 2
            || d.origin > 4
            || (d.operation == 0 && d.scope == 1)
        {
            return Err(BricksError::format("snapshot.invalid_selector"));
        }
        if !declarations.insert((
            d.mode,
            d.scope,
            addr.as_str(),
            d.variant,
            d.size,
            d.density,
            states,
        )) {
            return Err(BricksError::format("snapshot.duplicate_selector"));
        }
        if is_known_catalog_address(addr) {
            let val = &values[(d.value - 1) as usize];
            let expected = match addr.as_str() {
                "semantic.radius.md" => VALUE_KIND_LENGTH,
                "semantic.border.default" => VALUE_KIND_BORDER,
                _ => VALUE_KIND_COLOR,
            };
            if d.layer != 1 || flags != 0 || val.kind != expected {
                return Err(BricksError::format("snapshot.invalid_semantic_type"));
            }
            if d.scope == 1 && addr == "semantic.accent.background" && val.kind == VALUE_KIND_COLOR
            {
                let c = Color::rgba(
                    ((val.aux0 >> 24) & 0xFF) as u8,
                    ((val.aux0 >> 16) & 0xFF) as u8,
                    ((val.aux0 >> 8) & 0xFF) as u8,
                    (val.aux0 & 0xFF) as u8,
                );
                if d.mode == 0 {
                    light_accent = Some(c);
                } else {
                    dark_accent = Some(c);
                }
            }
        } else {
            // 未知 base/semantic 位址不可被允許（TH-24）；未知元件／獨立部位依政策決定
            if !additive_address(addr, d.layer) {
                return Err(BricksError::format("snapshot.unknown_semantic_address"));
            }
            if policy == CatalogCoveragePolicy::RequireFullCatalog {
                return Err(BricksError::capability(
                    "snapshot.uncovered_catalog_address",
                ));
            }
            if uncovered.insert(addr.as_str()) {
                uncovered_addresses.push(addr.clone());
            }
        }
    }

    let semantic_meta_json = build_semantic_metadata_json(cat_comp, cat_val, cat_state);
    let resolved_id = compute_resolved_id(
        format_major,
        &semantic_meta_json,
        &strings,
        &scopes,
        &modes,
        &decls,
        &values,
        &resources,
    );
    let snapshot_id = Sha256::digest(raw);

    Ok(LoadedBinarySnapshot {
        theme_id: strings[0].clone(),
        format_major,
        format_minor,
        diagnostics_stripped,
        catalog_components: cat_comp,
        catalog_values: cat_val,
        catalog_states: cat_state,
        ids: SnapshotIds {
            resolved_id,
            snapshot_id,
        },
        scope_count: scopes.len(),
        declaration_count: decls.len(),
        value_count: values.len(),
        resource_count: resources.len(),
        ignored_extension_count,
        uncovered_addresses,
        light_accent: light_accent
            .ok_or_else(|| BricksError::format("snapshot.missing_light_accent"))?,
        dark_accent: dark_accent
            .ok_or_else(|| BricksError::format("snapshot.missing_dark_accent"))?,
    })
}

/// <summary>只有獨立元件或部位可隔離。層號不能把語義位址轉成未知元件。</summary>
fn additive_address(addr: &str, layer: u8) -> bool {
    let prefix = match layer {
        2 => "components.",
        3 => "parts.",
        _ => return false,
    };
    addr.strip_prefix(prefix).is_some_and(|rest| {
        rest.contains('.')
            && rest.split('.').all(|s| {
                !s.is_empty()
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            })
    })
}

/// <summary>從宣告反向標記值，再追蹤使用中的資源。記憶每個節點下方的最大邊數，重複替代路徑只計算一次。</summary>
fn validate_resource_graph(
    resources: &[ResourceRec],
    decls: &[DeclRec],
    values: &[ValueRec],
) -> Result<(), BricksError> {
    /// <summary>呼叫前已核對整張表的槽數。最多走八條邊，已知子樹仍須加上目前深度。</summary>
    fn visit(
        id: u32,
        depth: u8,
        resources: &[ResourceRec],
        memo: &mut [u8],
    ) -> Result<u8, BricksError> {
        let idx = id
            .checked_sub(1)
            .filter(|i| (*i as usize) < resources.len())
            .ok_or_else(|| BricksError::format("snapshot.invalid_fallback_ref"))?
            as usize;
        if depth > 8 || memo[idx] == u8::MAX {
            return Err(BricksError::format("snapshot.resource_fallback_cycle"));
        }
        if memo[idx] != 0 {
            let tail = memo[idx] - 1;
            if depth + tail > 8 {
                return Err(BricksError::format("snapshot.resource_fallback_depth"));
            }
            return Ok(tail);
        }
        memo[idx] = u8::MAX;
        let r = &resources[idx];
        let mut longest = 0;
        for &next in &r.fallback[..r.fallback_count as usize] {
            let tail = visit(next, depth + 1, resources, memo)?;
            if resources[(next - 1) as usize].kind != r.kind {
                return Err(BricksError::format("snapshot.resource_kind_mismatch"));
            }
            longest = longest.max(tail + 1);
        }
        memo[idx] = longest + 1;
        Ok(longest)
    }
    // 先驗完每筆鄰接表，再走訪任何邊。後面的節點也必須遵守同一個槽數上限。
    for r in resources {
        if r.fallback_count > 8 || !(1..=2).contains(&r.kind) {
            return Err(BricksError::format("snapshot.bad_fallback_count"));
        }
        for &unused in &r.fallback[r.fallback_count as usize..] {
            if unused != 0 {
                return Err(BricksError::format("snapshot.nonzero_unused_fallback"));
            }
        }
    }
    let mut live = vec![false; values.len()];
    for d in decls {
        if d.value == 0 || d.value as usize > values.len() {
            return Err(BricksError::format("snapshot.bad_value_index"));
        }
        live[(d.value - 1) as usize] = true;
    }
    let mut memo = [0; MAX_RESOURCES as usize];
    for (i, v) in values.iter().enumerate().rev() {
        if !live[i] {
            continue;
        }
        if v.kind == VALUE_KIND_RESOURCE_REF {
            visit(v.aux0, 0, resources, &mut memo)?;
        }
        for &child in &v.children {
            if child != 0 {
                live[(child - 1) as usize] = true;
            }
        }
    }
    if memo[..resources.len()].contains(&0) {
        return Err(BricksError::format("snapshot.unreachable_resource"));
    }
    Ok(())
}

fn is_known_catalog_address(addr: &str) -> bool {
    matches!(
        addr,
        "semantic.accent.background"
            | "semantic.accent.foreground"
            | "semantic.surface.background"
            | "semantic.surface.text"
            | "semantic.radius.md"
            | "semantic.border.default"
    )
}

fn align_up(n: usize, align: usize) -> usize {
    let rem = n % align;
    if rem == 0 { n } else { n + (align - rem) }
}

fn checked_align_up(n: usize, align: usize) -> Option<usize> {
    let rem = n % align;
    if rem == 0 {
        Some(n)
    } else {
        n.checked_add(align - rem)
    }
}

fn push_aligned_section(
    blob: &mut Vec<u8>,
    table: &mut Vec<BuiltSection>,
    kind: u32,
    bytes: &[u8],
    record_count: u64,
    align: usize,
) -> Result<(), BricksError> {
    if bytes.is_empty() {
        table.push(BuiltSection {
            kind,
            record_bytes: 0,
            blob_offset: blob.len() as u64,
            record_count: 0,
        });
        return Ok(());
    }
    let aligned = align_up(blob.len(), align);
    blob.resize(aligned, 0);
    let off = blob.len() as u64;
    blob.extend_from_slice(bytes);
    let len_u32 = u32::try_from(bytes.len())
        .map_err(|_| BricksError::format("snapshot.section_too_large"))?;
    table.push(BuiltSection {
        kind,
        record_bytes: len_u32,
        blob_offset: off,
        record_count,
    });
    Ok(())
}

fn slice_fixed_section(
    blob: &[u8],
    off: usize,
    record_bytes: u32,
    record_count: u64,
    stride: usize,
    allow_empty: bool,
) -> Result<&[u8], BricksError> {
    if record_count == 0 {
        if !allow_empty || record_bytes != 0 {
            return Err(BricksError::format("snapshot.unexpected_empty_section"));
        }
        return Ok(&blob[off..off]);
    }
    if !off.is_multiple_of(8) {
        return Err(BricksError::format("snapshot.bad_alignment"));
    }
    let expected = record_count
        .checked_mul(stride as u64)
        .ok_or_else(|| BricksError::format("snapshot.overflow"))?;
    if expected != u64::from(record_bytes) {
        return Err(BricksError::format("snapshot.stride_mismatch"));
    }
    let len = usize::try_from(expected).map_err(|_| BricksError::format("snapshot.overflow"))?;
    let end = off
        .checked_add(len)
        .ok_or_else(|| BricksError::format("snapshot.overflow"))?;
    if end > blob.len() {
        return Err(BricksError::format("snapshot.oob"));
    }
    Ok(&blob[off..end])
}

fn read_u16_le(b: &[u8], off: usize) -> Result<u16, BricksError> {
    let s: [u8; 2] = b
        .get(off..off + 2)
        .ok_or_else(|| BricksError::format("snapshot.eof"))?
        .try_into()
        .map_err(|_| BricksError::format("snapshot.eof"))?;
    Ok(u16::from_le_bytes(s))
}

fn read_u32_le(b: &[u8], off: usize) -> Result<u32, BricksError> {
    let s: [u8; 4] = b
        .get(off..off + 4)
        .ok_or_else(|| BricksError::format("snapshot.eof"))?
        .try_into()
        .map_err(|_| BricksError::format("snapshot.eof"))?;
    Ok(u32::from_le_bytes(s))
}

fn read_u64_le(b: &[u8], off: usize) -> Result<u64, BricksError> {
    let s: [u8; 8] = b
        .get(off..off + 8)
        .ok_or_else(|| BricksError::format("snapshot.eof"))?
        .try_into()
        .map_err(|_| BricksError::format("snapshot.eof"))?;
    Ok(u64::from_le_bytes(s))
}

fn encode_scope_rec(s: &ScopeRec, out: &mut Vec<u8>) {
    out.extend_from_slice(&s.id_str.to_le_bytes());
    out.extend_from_slice(&s.parent.to_le_bytes());
    out.extend_from_slice(&s.depth.to_le_bytes());
    out.extend_from_slice(&s.flags.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
}

fn decode_scope_rec(b: &[u8]) -> Result<ScopeRec, BricksError> {
    if read_u32_le(b, 12)? != 0 {
        return Err(BricksError::format("snapshot.scope_reserved"));
    }
    Ok(ScopeRec {
        id_str: read_u32_le(b, 0)?,
        parent: read_u32_le(b, 4)?,
        depth: read_u16_le(b, 8)?,
        flags: read_u16_le(b, 10)?,
    })
}

fn encode_mode_rec(m: &ModeRec, out: &mut Vec<u8>) {
    out.push(m.mode);
    out.push(0);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&m.declaration_count.to_le_bytes());
    out.extend_from_slice(&m.derived_value_count.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
}

fn decode_mode_rec(b: &[u8]) -> Result<ModeRec, BricksError> {
    if b[1] != 0 || read_u16_le(b, 2)? != 0 || read_u32_le(b, 12)? != 0 {
        return Err(BricksError::format("snapshot.mode_reserved"));
    }
    Ok(ModeRec {
        mode: b[0],
        declaration_count: read_u32_le(b, 4)?,
        derived_value_count: read_u32_le(b, 8)?,
    })
}

fn encode_decl_rec(d: &DeclRec, out: &mut Vec<u8>, zero_source_span: bool) {
    out.extend_from_slice(&d.address_str.to_le_bytes());
    out.extend_from_slice(&d.scope.to_le_bytes());
    out.extend_from_slice(&d.source_scope.to_le_bytes());
    out.extend_from_slice(&d.value.to_le_bytes());
    out.extend_from_slice(&d.reference_path.to_le_bytes());
    out.extend_from_slice(&d.derivation.to_le_bytes());
    let span = if zero_source_span { 0 } else { d.source_span };
    out.extend_from_slice(&span.to_le_bytes());
    out.extend_from_slice(&d.variant.to_le_bytes());
    out.extend_from_slice(&d.size.to_le_bytes());
    out.extend_from_slice(&d.density.to_le_bytes());
    out.extend_from_slice(&d.state_mask_lo.to_le_bytes());
    out.extend_from_slice(&d.state_mask_hi.to_le_bytes());
    out.push(d.mode);
    out.push(d.layer);
    out.push(d.operation);
    out.push(d.selector_flags);
    out.push(d.origin);
    out.extend_from_slice(&[0u8; 3]);
    out.extend_from_slice(&0u64.to_le_bytes());
}

fn decode_decl_rec(b: &[u8]) -> Result<DeclRec, BricksError> {
    if b[53..56] != [0, 0, 0] || read_u64_le(b, 56)? != 0 {
        return Err(BricksError::format("snapshot.decl_reserved"));
    }
    Ok(DeclRec {
        address_str: read_u32_le(b, 0)?,
        scope: read_u32_le(b, 4)?,
        source_scope: read_u32_le(b, 8)?,
        value: read_u32_le(b, 12)?,
        reference_path: read_u32_le(b, 16)?,
        derivation: read_u32_le(b, 20)?,
        source_span: read_u32_le(b, 24)?,
        variant: read_u32_le(b, 28)?,
        size: read_u32_le(b, 32)?,
        density: read_u32_le(b, 36)?,
        state_mask_lo: read_u32_le(b, 40)?,
        state_mask_hi: read_u32_le(b, 44)?,
        mode: b[48],
        layer: b[49],
        operation: b[50],
        selector_flags: b[51],
        origin: b[52],
    })
}

fn encode_value_rec(v: &ValueRec, out: &mut Vec<u8>) {
    out.push(v.kind);
    out.push(v.flags);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&v.scalar0.to_le_bytes());
    out.extend_from_slice(&v.scalar1.to_le_bytes());
    out.extend_from_slice(&v.aux0.to_le_bytes());
    out.extend_from_slice(&v.aux1.to_le_bytes());
    out.extend_from_slice(&v.aux2.to_le_bytes());
    out.extend_from_slice(&v.child_count.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for c in v.children {
        out.extend_from_slice(&c.to_le_bytes());
    }
    out.extend_from_slice(&0u64.to_le_bytes());
}

fn decode_value_rec(b: &[u8]) -> Result<ValueRec, BricksError> {
    if read_u16_le(b, 2)? != 0 || read_u32_le(b, 36)? != 0 || read_u64_le(b, 72)? != 0 {
        return Err(BricksError::format("snapshot.value_reserved"));
    }
    let mut children = [0u32; 8];
    for (i, slot) in children.iter_mut().enumerate() {
        *slot = read_u32_le(b, 40 + i * 4)?;
    }
    Ok(ValueRec {
        kind: b[0],
        flags: b[1],
        scalar0: read_u64_le(b, 4)?,
        scalar1: read_u64_le(b, 12)?,
        aux0: read_u32_le(b, 20)?,
        aux1: read_u32_le(b, 24)?,
        aux2: read_u32_le(b, 28)?,
        child_count: read_u32_le(b, 32)?,
        children,
    })
}

fn encode_resource_rec(r: &ResourceRec, out: &mut Vec<u8>) {
    out.extend_from_slice(&r.key_str.to_le_bytes());
    out.extend_from_slice(&r.kind.to_le_bytes());
    out.extend_from_slice(&r.sha256);
    out.extend_from_slice(&r.format_ver_str.to_le_bytes());
    out.extend_from_slice(&r.license_str.to_le_bytes());
    out.extend_from_slice(&r.source_str.to_le_bytes());
    out.extend_from_slice(&r.metadata_val.to_le_bytes());
    for f in r.fallback {
        out.extend_from_slice(&f.to_le_bytes());
    }
    out.push(r.fallback_count);
    out.push(r.direction);
    out.extend_from_slice(&r.flags.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
}

fn decode_resource_rec(b: &[u8]) -> Result<ResourceRec, BricksError> {
    if read_u32_le(b, 92)? != 0 {
        return Err(BricksError::format("snapshot.resource_reserved"));
    }
    let mut sha = [0u8; 32];
    sha.copy_from_slice(&b[8..40]);
    let mut fb = [0u32; 8];
    for (i, slot) in fb.iter_mut().enumerate() {
        *slot = read_u32_le(b, 56 + i * 4)?;
    }
    Ok(ResourceRec {
        key_str: read_u32_le(b, 0)?,
        kind: read_u32_le(b, 4)?,
        sha256: sha,
        format_ver_str: read_u32_le(b, 40)?,
        license_str: read_u32_le(b, 44)?,
        source_str: read_u32_le(b, 48)?,
        metadata_val: read_u32_le(b, 52)?,
        fallback: fb,
        fallback_count: b[88],
        direction: b[89],
        flags: read_u16_le(b, 90)?,
    })
}

fn encode_span_rec(sp: &SourceSpanRec, out: &mut Vec<u8>) {
    out.extend_from_slice(&sp.declaration.to_le_bytes());
    out.extend_from_slice(&sp.source_label.to_le_bytes());
    out.extend_from_slice(&sp.byte_start.to_le_bytes());
    out.extend_from_slice(&sp.byte_end.to_le_bytes());
    out.extend_from_slice(&sp.line_start_byte.to_le_bytes());
    out.extend_from_slice(&sp.line_number.to_le_bytes());
    out.extend_from_slice(&sp.column_codepoints.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
}

fn decode_span_rec(b: &[u8]) -> Result<SourceSpanRec, BricksError> {
    if read_u64_le(b, 40)? != 0 {
        return Err(BricksError::format("snapshot.span_reserved"));
    }
    Ok(SourceSpanRec {
        declaration: read_u32_le(b, 0)?,
        source_label: read_u32_le(b, 4)?,
        byte_start: read_u64_le(b, 8)?,
        byte_end: read_u64_le(b, 16)?,
        line_start_byte: read_u64_le(b, 24)?,
        line_number: read_u32_le(b, 32)?,
        column_codepoints: read_u32_le(b, 36)?,
    })
}

#[allow(clippy::too_many_arguments)]
fn compute_resolved_id(
    format_major: u32,
    semantic_meta_json: &str,
    strings: &[String],
    scopes: &[ScopeRec],
    modes: &[ModeRec],
    decls: &[DeclRec],
    values: &[ValueRec],
    resources: &[ResourceRec],
) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"BRICKS_RESOLVED_V1\0");
    h.update(&format_major.to_le_bytes());
    h.update(&(semantic_meta_json.len() as u32).to_le_bytes());
    h.update(semantic_meta_json.as_bytes());

    h.update(&SECTION_STRINGS.to_le_bytes());
    h.update(&(strings.len() as u64).to_le_bytes());
    for s in strings {
        h.update(&(s.len() as u32).to_le_bytes());
        h.update(s.as_bytes());
    }

    let mut scratch = Vec::with_capacity(96);
    h.update(&SECTION_SCOPES.to_le_bytes());
    h.update(&(scopes.len() as u64).to_le_bytes());
    for s in scopes {
        scratch.clear();
        encode_scope_rec(s, &mut scratch);
        h.update(&scratch);
    }

    h.update(&SECTION_MODES.to_le_bytes());
    h.update(&(modes.len() as u64).to_le_bytes());
    for m in modes {
        scratch.clear();
        encode_mode_rec(m, &mut scratch);
        h.update(&scratch);
    }

    h.update(&SECTION_DECLARATIONS.to_le_bytes());
    h.update(&(decls.len() as u64).to_le_bytes());
    for d in decls {
        scratch.clear();
        // §10.3: 雜湊 Declarations 時將 source_span 暫時設為 0
        encode_decl_rec(d, &mut scratch, true);
        h.update(&scratch);
    }

    h.update(&SECTION_VALUES.to_le_bytes());
    h.update(&(values.len() as u64).to_le_bytes());
    for v in values {
        scratch.clear();
        encode_value_rec(v, &mut scratch);
        h.update(&scratch);
    }

    h.update(&SECTION_RESOURCES.to_le_bytes());
    h.update(&(resources.len() as u64).to_le_bytes());
    for r in resources {
        scratch.clear();
        encode_resource_rec(r, &mut scratch);
        h.update(&scratch);
    }

    h.finalize()
}

fn build_canonical_metadata_json(
    compiler: &str,
    comp: CatalogVersion,
    vals: CatalogVersion,
    states: CatalogVersion,
    source_labels: &[&str],
) -> String {
    let mut out = String::new();
    out.push_str("{\"catalog\":{\"components\":");
    write_json_str(&mut out, &comp.format_canonical());
    out.push_str(",\"states\":");
    write_json_str(&mut out, &states.format_canonical());
    out.push_str(",\"values\":");
    write_json_str(&mut out, &vals.format_canonical());
    out.push_str("},\"compiler\":");
    write_json_str(&mut out, compiler);
    out.push_str(",\"derivations\":[],\"diagnostics\":[],\"format\":\"bricks-theme-snapshot\",\"sourceLabels\":[");
    for (i, label) in source_labels.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_json_str(&mut out, label);
    }
    out.push_str("]}\n");
    out
}

fn build_semantic_metadata_json(
    comp: CatalogVersion,
    vals: CatalogVersion,
    states: CatalogVersion,
) -> String {
    let mut out = String::new();
    out.push_str("{\"catalog\":{\"components\":");
    write_json_str(&mut out, &comp.format_canonical());
    out.push_str(",\"states\":");
    write_json_str(&mut out, &states.format_canonical());
    out.push_str(",\"values\":");
    write_json_str(&mut out, &vals.format_canonical());
    out.push_str("},\"derivations\":[],\"format\":\"bricks-theme-snapshot\"}\n");
    out
}

fn validate_metadata_object(
    root: &JsonVal,
) -> Result<(CatalogVersion, CatalogVersion, CatalogVersion, usize, usize), BricksError> {
    let JsonVal::Object(entries) = root else {
        return Err(BricksError::format("snapshot.meta_not_object"));
    };
    let mut format_ok = false;
    let mut catalog: Option<(CatalogVersion, CatalogVersion, CatalogVersion)> = None;
    let mut source_labels_len = 0usize;
    let mut diagnostics_len = 0usize;

    for (k, v) in entries {
        match k.as_str() {
            "format" => {
                if matches!(v, JsonVal::Str(s) if s == "bricks-theme-snapshot") {
                    format_ok = true;
                }
            }
            "catalog" => {
                let JsonVal::Object(ce) = v else {
                    return Err(BricksError::format("snapshot.bad_catalog"));
                };
                let mut c = None;
                let mut va = None;
                let mut st = None;
                for (ck, cv) in ce {
                    let JsonVal::Str(s) = cv else {
                        return Err(BricksError::format("snapshot.bad_catalog_ver"));
                    };
                    let parsed = CatalogVersion::parse(s)?;
                    if parsed.major != 1 {
                        return Err(BricksError::version("snapshot.unsupported_catalog_major"));
                    }
                    match ck.as_str() {
                        "components" => c = Some(parsed),
                        "values" => va = Some(parsed),
                        "states" => st = Some(parsed),
                        _ => return Err(BricksError::format("snapshot.unknown_catalog_key")),
                    }
                }
                catalog = Some((
                    c.ok_or_else(|| BricksError::format("snapshot.missing_cat_comp"))?,
                    va.ok_or_else(|| BricksError::format("snapshot.missing_cat_val"))?,
                    st.ok_or_else(|| BricksError::format("snapshot.missing_cat_state"))?,
                ));
            }
            "sourceLabels" => {
                let JsonVal::Array(arr) = v else {
                    return Err(BricksError::format("snapshot.bad_source_labels"));
                };
                source_labels_len = arr.len();
            }
            "diagnostics" => {
                let JsonVal::Array(arr) = v else {
                    return Err(BricksError::format("snapshot.bad_diagnostics"));
                };
                diagnostics_len = arr.len();
            }
            "compiler" | "derivations" => {}
            _ => return Err(BricksError::format("snapshot.unknown_meta_key")),
        }
    }
    if !format_ok {
        return Err(BricksError::format("snapshot.missing_meta_format"));
    }
    let (c, v, s) = catalog.ok_or_else(|| BricksError::format("snapshot.missing_catalog"))?;
    Ok((c, v, s, source_labels_len, diagnostics_len))
}

pub(crate) fn canonicalize_json(val: &JsonVal) -> String {
    let mut out = String::new();
    write_canonical_val(&mut out, val);
    out.push('\n');
    out
}

fn write_canonical_val(out: &mut String, val: &JsonVal) {
    match val {
        JsonVal::Object(entries) => {
            let mut sorted: BTreeMap<&str, &JsonVal> = BTreeMap::new();
            for (k, v) in entries {
                sorted.insert(k.as_str(), v);
            }
            out.push('{');
            for (i, (k, v)) in sorted.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json_str(out, k);
                out.push(':');
                write_canonical_val(out, v);
            }
            out.push('}');
        }
        JsonVal::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical_val(out, item);
            }
            out.push(']');
        }
        JsonVal::Str(s) => write_json_str(out, s),
        JsonVal::Int(n) => out.push_str(&n.to_string()),
        JsonVal::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
    }
}

fn write_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use core::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// <summary>TH-16。八條替代邊合法，循環、未使用資源、過長鏈與超額子槽在建立索引前拒絕。</summary>
#[test]
fn resource_closure_has_bounded_paths() {
    let reference = ValueRec {
        kind: VALUE_KIND_RESOURCE_REF,
        flags: 0,
        scalar0: 0,
        scalar1: 0,
        aux0: 1,
        aux1: 0,
        aux2: 0,
        child_count: 0,
        children: [0; 8],
    };
    let decl = DeclRec {
        address_str: 1,
        scope: 1,
        source_scope: 1,
        value: 1,
        reference_path: 0,
        derivation: 0,
        source_span: 0,
        variant: 0,
        size: 0,
        density: 0,
        state_mask_lo: 0,
        state_mask_hi: 0,
        mode: 0,
        layer: 2,
        operation: 1,
        selector_flags: 0,
        origin: 0,
    };
    let node = ResourceRec {
        key_str: 1,
        kind: 1,
        sha256: [1; 32],
        format_ver_str: 1,
        license_str: 1,
        source_str: 1,
        metadata_val: 0,
        fallback: [0; 8],
        fallback_count: 0,
        direction: 0,
        flags: 0,
    };
    let mut nodes = [node; 10];
    for (i, r) in nodes.iter_mut().take(8).enumerate() {
        r.fallback[0] = i as u32 + 2;
        r.fallback_count = 1;
    }
    let check = |rs: &[ResourceRec]| validate_resource_graph(rs, &[decl], &[reference]);
    assert!(check(&nodes[..9]).is_ok());
    assert_eq!(
        check(&nodes).err().map_or("", |e| e.code),
        "snapshot.unreachable_resource"
    );
    nodes[8].fallback_count = 1;
    nodes[8].fallback[0] = 10;
    assert!(check(&nodes).is_err());
    nodes[8] = node;
    nodes[5].fallback[0] = 1;
    assert!(check(&nodes[..9]).is_err());
    nodes[5].fallback_count = 9;
    assert_eq!(
        check(&nodes).err().map_or("", |e| e.code),
        "snapshot.bad_fallback_count"
    );
    // 先走短路，之後較長的路共享尾段，不可跳過累加後的深度檢查。
    nodes[0].fallback_count = 2;
    nodes[0].fallback[0] = 3;
    nodes[0].fallback[1] = 2;
    nodes[5].fallback[0] = 7;
    nodes[5].fallback_count = 1;
    nodes[8].fallback[0] = 10;
    nodes[8].fallback_count = 1;
    assert_eq!(
        check(&nodes).err().map_or("", |e| e.code),
        "snapshot.resource_fallback_depth"
    );
}
