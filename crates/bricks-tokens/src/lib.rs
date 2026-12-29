//! Rust UI Bricks 核心權杖、不可回繞識別、不透明／半透明 sRGB 色彩與 WCAG 2.2 對比驗算。
//!
//! 本套件完全純 Rust、`#![no_std]`、零外部依賴、禁止 `unsafe`，所有熱路徑查詢皆為零堆積配置（0GC）。

#![no_std]
#![forbid(unsafe_code)]

pub mod color;
pub mod custom;
pub mod error;
pub mod id;
pub mod palette;
mod sizing;
pub use sizing::{ResizeTicket, SizeLimits, SizeValue};
pub mod visual;

pub use color::{Color, ContrastThreshold, auto_foreground};
pub use custom::{
    BackgroundSpec, CustomColorSeed, CustomStylePack, ImageAnchor, ImageBlend, ImageFit,
    ImageFormat, ImageLayerSpec, PatternKind, StyleArchetype, derive_custom_palette,
    validate_image_asset,
};
pub use error::{BricksError, Diagnostic, ErrorKind};
pub use id::{
    ActionId, BlockId, BricksId, CollectionId, CollectionRevision, CommandId, DismissGeneration,
    EnvironmentRevision, FieldKey, GeometryRevision, IdAllocator, ImageAssetId, InputId,
    LayoutRevision, ManipulationId, MountId, NotificationId, OpenIncarnation, OverlayId, PageId,
    PayloadHandle, PointerSerial, PublicationId, RequestId, RowIncarnation, RuntimeId, ScopeId,
    UploadFileId, WindowId, ZoneId,
};
pub use palette::{
    AppearanceInput, BrandPreset, Density, Direction, RadiusScale, RadiusTokens, SemanticPalette,
    SemanticTone, SpacingTokens, SurfaceStyle, ThemeMode, TypographyRole, TypographySpec,
};
pub use visual::{
    BorderSpec, FocusRingSpec, GlassStyle, IconChoice, IconDirectionRule, IconSize, MotionCurve,
    MotionPreset, MotionSpec, SemanticIcon, ShadowSpec, TextResourceState, TextRoleSpec,
};
