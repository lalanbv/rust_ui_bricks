//! 完整展廳只連結圖鑑畫面，專案產生器和驗證工具保留在獨立命令列範例。
#[cfg(not(feature = "catalog"))]
#[path = "../../src/catalog.rs"]
mod browser;
#[cfg(not(feature = "catalog"))]
pub use browser::*;
#[cfg(feature = "catalog")]
pub use rust_ui_bricks::catalog::*;
