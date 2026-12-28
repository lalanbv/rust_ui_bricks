//! 主題規格解析、作用域繼承與重設、原子視窗發布、嚴格 `.bricks.json`、
//! 160 位元組 `.bricks-theme` 二進位快照與 DTCG 2025.10 匯入器。
//!
//! 實作固定管線：`ThemeSpec → ResolvedSnapshot → AssembledStyle → PublishedTheme`。
//! 整合 Ant Design 三階權杖、Naive UI 層級隔離與 Vuetify 前景配對規則，熱路徑查詢零配置。

#![cfg_attr(not(feature = "full"), no_std)]
#![forbid(unsafe_code)]

pub mod style;
pub use style::*;
#[cfg(feature = "full")]
mod assets;
#[cfg(feature = "full")]
pub use assets::{AssetCatalog, AssetInput, AssetKind};
#[cfg(feature = "full")]
mod declarations;
#[cfg(feature = "full")]
pub use declarations::{ButtonPaints, ThemeDeclarations};
#[cfg(feature = "full")]
pub mod decimal;
#[cfg(feature = "full")]
pub mod dtcg;
#[cfg(feature = "full")]
pub mod json;
#[cfg(feature = "full")]
pub mod publish;
#[cfg(feature = "full")]
pub mod sha256;
#[cfg(feature = "full")]
pub mod snapshot;
#[cfg(feature = "full")]
pub mod theme;

#[cfg(feature = "full")]
pub use decimal::{CatalogVersion, Decimal};
#[cfg(feature = "full")]
pub use dtcg::{DtcgValue, ImportedDtcgTokens, import_dtcg_2025_10};
#[cfg(feature = "full")]
pub use json::{
    ParsedThemeHeader, parse_and_compile_bricks_theme_json, parse_bricks_theme_json,
    parse_bricks_theme_with_assets, serialize_bricks_theme_json,
};
#[cfg(feature = "full")]
pub use publish::{PreparedPublication, PublishHealth, PublishedTheme, ThemePublisher};
#[cfg(feature = "full")]
pub use sha256::Sha256;
#[cfg(feature = "full")]
pub use snapshot::{
    CatalogCoveragePolicy, LoadedBinarySnapshot, PartCatalog, PartId, SNAPSHOT_HEADER_SIZE,
    SNAPSHOT_MAGIC, SnapshotBuildOptions, SnapshotIds, decode_binary_snapshot,
    encode_binary_snapshot,
};
#[cfg(feature = "full")]
pub use theme::{MAX_SCOPES, OverrideOp, ResolvedSnapshot, ScopeNode, ScopeOverrides, ThemeSpec};
