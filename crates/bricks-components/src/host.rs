//! 五類目標宿主（egui、GTK4/Relm4、iced、GPUI、Tauri）能力宣告與分級模型（INV-20）。

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HostKind {
    Egui,
    Gtk4,
    Iced,
    Gpui,
    Tauri,
    HeadlessReference,
    /// 供 Slint、Dioxus、Makepad、Xilem、Floem 或自訂 wgpu/vello 引擎接入之通用原生宿主。
    CustomNative,
}

/// <summary>擴展 Rust UI 生態系宿主預設檔案（透過 `CapabilityRecord::for_ecosystem` 查詢）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EcosystemHost {
    Slint,
    DioxusDesktop,
    Makepad,
    Xilem,
    CustomWgpu,
}

/// <summary>位元旗標形式保存宿主當下可用能力，零配置查詢。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CapabilityFlags(u32);

impl CapabilityFlags {
    pub const NATIVE_IME: u32 = 1 << 0;
    pub const ACCESSIBILITY_TREE: u32 = 1 << 1;
    pub const MODAL_FOCUS_TRAP: u32 = 1 << 2;
    pub const BACKDROP_BLUR_GLASS: u32 = 1 << 3;
    pub const VIRTUAL_LIST_A11Y: u32 = 1 << 4;
    pub const KEYBOARD_REORDER: u32 = 1 << 5;
    pub const ATOMIC_FRAME_PUBLISH: u32 = 1 << 6;

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn has(self, flag: u32) -> bool {
        (self.0 & flag) == flag
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// <summary>單一宿主的公開能力記錄：明確區分已驗收能力與必須降級的替代呈現。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapabilityRecord {
    pub host: HostKind,
    pub flags: CapabilityFlags,
    pub fallback_glass_to_flat: bool,
    pub fallback_virtual_to_paged: bool,
}

impl CapabilityRecord {
    /// 依能力位元旗標自動推導一致的降級旗標，避免自訂宿主構造矛盾狀態。
    pub const fn from_flags(host: HostKind, flags: CapabilityFlags) -> Self {
        Self {
            host,
            flags,
            fallback_glass_to_flat: !flags.has(CapabilityFlags::BACKDROP_BLUR_GLASS),
            fallback_virtual_to_paged: !flags.has(CapabilityFlags::VIRTUAL_LIST_A11Y),
        }
    }

    /// 首批五類宿主與無頭參考實作的基線能力檔案（能力旗標與降級布林 100% 一致）。
    pub const fn baseline(host: HostKind) -> Self {
        match host {
            HostKind::Egui => Self::from_flags(
                host,
                CapabilityFlags::from_bits(
                    CapabilityFlags::NATIVE_IME
                        | CapabilityFlags::KEYBOARD_REORDER
                        | CapabilityFlags::ATOMIC_FRAME_PUBLISH,
                ),
            ),
            HostKind::Gtk4 => Self::from_flags(
                host,
                CapabilityFlags::from_bits(
                    CapabilityFlags::NATIVE_IME
                        | CapabilityFlags::ACCESSIBILITY_TREE
                        | CapabilityFlags::MODAL_FOCUS_TRAP
                        | CapabilityFlags::KEYBOARD_REORDER
                        | CapabilityFlags::ATOMIC_FRAME_PUBLISH,
                ),
            ),
            HostKind::Iced => Self::from_flags(
                host,
                CapabilityFlags::from_bits(
                    CapabilityFlags::KEYBOARD_REORDER | CapabilityFlags::ATOMIC_FRAME_PUBLISH,
                ),
            ),
            HostKind::Gpui => Self::from_flags(
                host,
                CapabilityFlags::from_bits(
                    CapabilityFlags::NATIVE_IME
                        | CapabilityFlags::ACCESSIBILITY_TREE
                        | CapabilityFlags::BACKDROP_BLUR_GLASS
                        | CapabilityFlags::KEYBOARD_REORDER
                        | CapabilityFlags::ATOMIC_FRAME_PUBLISH,
                ),
            ),
            HostKind::Tauri => Self::from_flags(
                host,
                CapabilityFlags::from_bits(
                    CapabilityFlags::NATIVE_IME
                        | CapabilityFlags::ACCESSIBILITY_TREE
                        | CapabilityFlags::MODAL_FOCUS_TRAP
                        | CapabilityFlags::BACKDROP_BLUR_GLASS
                        | CapabilityFlags::VIRTUAL_LIST_A11Y
                        | CapabilityFlags::KEYBOARD_REORDER,
                ),
                // Tauri Rust 與 WebView 無共同像素提交，不標示 ATOMIC_FRAME_PUBLISH；DOM 支援 ARIA 虛擬清單
            ),
            HostKind::HeadlessReference => Self::from_flags(
                host,
                CapabilityFlags::from_bits(
                    CapabilityFlags::NATIVE_IME
                        | CapabilityFlags::ACCESSIBILITY_TREE
                        | CapabilityFlags::MODAL_FOCUS_TRAP
                        | CapabilityFlags::VIRTUAL_LIST_A11Y
                        | CapabilityFlags::KEYBOARD_REORDER
                        | CapabilityFlags::ATOMIC_FRAME_PUBLISH,
                ),
            ),
            HostKind::CustomNative => Self::from_flags(
                host,
                CapabilityFlags::from_bits(
                    CapabilityFlags::KEYBOARD_REORDER | CapabilityFlags::ATOMIC_FRAME_PUBLISH,
                ),
            ),
        }
    }

    /// 為更廣泛的 Rust UI 生態系框架提供開箱即用、保守安全且無矛盾之基線能力與降級設定。
    pub const fn for_ecosystem(eco: EcosystemHost) -> Self {
        match eco {
            EcosystemHost::Slint => Self::from_flags(
                HostKind::CustomNative,
                CapabilityFlags::from_bits(
                    CapabilityFlags::NATIVE_IME
                        | CapabilityFlags::ACCESSIBILITY_TREE
                        | CapabilityFlags::KEYBOARD_REORDER
                        | CapabilityFlags::ATOMIC_FRAME_PUBLISH,
                ),
            ),
            EcosystemHost::DioxusDesktop => Self::from_flags(
                HostKind::CustomNative,
                CapabilityFlags::from_bits(
                    CapabilityFlags::NATIVE_IME
                        | CapabilityFlags::ACCESSIBILITY_TREE
                        | CapabilityFlags::MODAL_FOCUS_TRAP
                        | CapabilityFlags::BACKDROP_BLUR_GLASS
                        | CapabilityFlags::VIRTUAL_LIST_A11Y
                        | CapabilityFlags::KEYBOARD_REORDER,
                ),
            ),
            EcosystemHost::Makepad | EcosystemHost::Xilem | EcosystemHost::CustomWgpu => {
                Self::from_flags(
                    HostKind::CustomNative,
                    CapabilityFlags::from_bits(
                        CapabilityFlags::KEYBOARD_REORDER | CapabilityFlags::ATOMIC_FRAME_PUBLISH,
                    ),
                )
            }
        }
    }
}
