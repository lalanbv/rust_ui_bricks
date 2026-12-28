//! Rust UI Bricks 五類官方宿主適配契約與跨程序橋接狀態機套件。
//!
//! 實作《Tauri、GPUI、egui、iced、GTK4 適配規格》之密封介面（`HostAdapter`）：
//! - `egui`：LIFO 區域作用域堆疊與毛玻璃降級投影（E-01..E-07）
//! - `gtk4`（含 Relm4）：顯示裝置級 Provider 參考計數、`freeze_notify`/`thaw_notify` 成對守衛、延後錯誤回復與 Relm4 世代守衛（G-01..G-08）
//! - `iced`：單一仲裁點與統一按鈕啟動守門點（I-01..I-07）
//! - `gpui`：弱實體過期過濾、多行文字防 panic 路由器與 `UniformList` 等高契約（P-01..P-07）
//! - `tauri`：跨程序 `PageId`/`PageToken` 握手、`sequence`+SHA-256 防竄改、`Preparing → Committing → AppliedAck` 與白名單變數清單（§8）

#![forbid(unsafe_code)]

/// 所有宿主使用同一份主題編譯與發布介面。
pub use bricks_resolve as theme;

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

use bricks_tokens::BricksError;

/// <summary>失敗時只回報批次內的位置與固定診斷，不保存輸入字串。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecipeError {
    pub index: usize,
    pub cause: BricksError,
}

/// <summary>白名單欄位依宣告順序逐一檢查，數量固定且沒有字串副本。任何一項拒絕時，舊配方完整保留。</summary>
fn apply_recipe<T: Copy>(
    current: &mut T,
    fields: &[(&str, u16)],
    limit: usize,
    update: impl Fn(&mut T, &str, u16) -> Result<(), BricksError>,
) -> Result<(), RecipeError> {
    if fields.len() > limit {
        return Err(RecipeError {
            index: limit,
            cause: BricksError::limit_exceeded("style.fields"),
        });
    }
    let mut next = *current;
    for (index, &(name, value)) in fields.iter().enumerate() {
        if fields[..index].iter().any(|&(key, _)| key == name) {
            return Err(RecipeError {
                index,
                cause: BricksError::invalid("style.duplicate"),
            });
        }
        update(&mut next, name, value).map_err(|cause| RecipeError { index, cause })?;
    }
    *current = next;
    Ok(())
}

/// <summary>只指定目前階段的游標形狀。開始拖曳、讓出捲動與恢復游標都由手勢擁有者負責。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DragCursor {
    #[default]
    Grab,
    Grabbing,
    Move,
    Horizontal,
    Vertical,
}

/// <summary>固定容量的拖曳與邊緣手勢外觀。只用於繪製階段，不形成新命中節點或輔助樹節點。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DragDecoration {
    radius: u16,
    shadow: u16,
    line: u16,
    cursor: DragCursor,
}
impl Default for DragDecoration {
    /// <summary>未設定時沿用原生圓角與二點指示線。</summary>
    fn default() -> Self {
        Self {
            radius: 8,
            shadow: 4,
            line: 2,
            cursor: DragCursor::default(),
        }
    }
}
impl DragDecoration {
    /// <summary>按零起始索引回報錯誤，拒絕不可見線條和所有行為屬性。</summary>
    pub fn apply(&mut self, fields: &[(&str, u16)]) -> Result<(), RecipeError> {
        apply_recipe(self, fields, 4, |next, name, value| {
            match name {
                "radius" if value <= 48 => next.radius = value,
                "shadow" if value <= 32 => next.shadow = value,
                "line-width" if (1..=8).contains(&value) => next.line = value,
                "cursor" => {
                    next.cursor = match value {
                        0 => DragCursor::Grab,
                        1 => DragCursor::Grabbing,
                        2 => DragCursor::Move,
                        3 => DragCursor::Horizontal,
                        4 => DragCursor::Vertical,
                        _ => return Err(BricksError::invalid("drag.cursor")),
                    }
                }
                _ => return Err(BricksError::invalid("drag.appearance")),
            }
            Ok(())
        })
    }
    /// <summary>預覽圓角不參與來源碰撞區計算。</summary>
    pub const fn radius(self) -> u16 {
        self.radius
    }
    /// <summary>系統強制色一律移除陰影。</summary>
    pub const fn shadow(self, forced_colors: bool) -> u16 {
        if forced_colors { 0 } else { self.shadow }
    }
    /// <summary>指示線向兩側繪製，保留核心的中心線。</summary>
    pub const fn line_width(self) -> u16 {
        self.line
    }
    /// <summary>宿主只在已經取得手勢的階段套用此形狀。</summary>
    pub const fn cursor(self) -> DragCursor {
        self.cursor
    }
}
