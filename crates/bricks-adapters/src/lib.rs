//! Rust UI Bricks 五類官方宿主適配契約與跨程序橋接狀態機套件。
//!
//! 實作《Tauri、GPUI、egui、iced、GTK4 適配規格》之密封介面（`HostAdapter`）：
//! - `egui`：LIFO 區域作用域堆疊與毛玻璃降級投影（E-01..E-07）
//! - `gtk4`（含 Relm4）：顯示裝置級 Provider 參考計數、`freeze_notify`/`thaw_notify` 成對守衛、延後錯誤回復與 Relm4 世代守衛（G-01..G-08）
//! - `iced`：單一仲裁點與統一按鈕啟動守門點（I-01..I-07）
//! - `gpui`：弱實體過期過濾、多行文字防 panic 路由器與 `UniformList` 等高契約（P-01..P-07）
//! - `tauri`：跨程序 `PageId`/`PageToken` 握手、`sequence`+SHA-256 防竄改、`Preparing → Committing → AppliedAck` 與白名單變數清單（§8）

#![forbid(unsafe_code)]

pub mod egui;
pub mod gpui;
pub mod gtk4;
pub mod iced;
pub mod list;
pub mod overlay;
pub mod projection;
pub mod tauri;
pub mod tooltip;
mod tooltip_layout;

pub use projection::{
    ComponentHostPlan, EcosystemBridge, UniversalFrameTokens, plan_component_for_host,
    project_a11y_node, project_universal_tokens,
};

use bricks_components::{CapabilityRecord, HostKind};

mod sealed {
    pub trait Sealed {}
    impl<const N: usize> Sealed for crate::egui::EguiAdapter<N> {}
    impl<const N: usize> Sealed for crate::gtk4::Gtk4Adapter<N> {}
    impl Sealed for crate::iced::IcedAdapter {}
    impl Sealed for crate::gpui::GpuiAdapter {}
    impl<const N: usize> Sealed for crate::tauri::TauriBridge<N> {}
}

/// <summary>核心與第一方宿主適配器之間的密封介面（§1：第三方不得實作）。</summary>
pub trait HostAdapter: sealed::Sealed {
    fn host_kind(&self) -> HostKind;
    fn capability_record(&self) -> CapabilityRecord;
}

impl<const N: usize> HostAdapter for egui::EguiAdapter<N> {
    fn host_kind(&self) -> HostKind {
        HostKind::Egui
    }
    fn capability_record(&self) -> CapabilityRecord {
        self.capabilities()
    }
}

impl<const N: usize> HostAdapter for gtk4::Gtk4Adapter<N> {
    fn host_kind(&self) -> HostKind {
        HostKind::Gtk4
    }
    fn capability_record(&self) -> CapabilityRecord {
        self.capabilities()
    }
}

impl HostAdapter for iced::IcedAdapter {
    fn host_kind(&self) -> HostKind {
        HostKind::Iced
    }
    fn capability_record(&self) -> CapabilityRecord {
        self.capabilities()
    }
}

impl HostAdapter for gpui::GpuiAdapter {
    fn host_kind(&self) -> HostKind {
        HostKind::Gpui
    }
    fn capability_record(&self) -> CapabilityRecord {
        self.capabilities()
    }
}

impl<const N: usize> HostAdapter for tauri::TauriBridge<N> {
    fn host_kind(&self) -> HostKind {
        HostKind::Tauri
    }
    fn capability_record(&self) -> CapabilityRecord {
        self.capabilities()
    }
}
