//! 分類錯誤與無配置熱路徑診斷碼（INV-09、INV-18）。

/// <summary>穩定的錯誤分類，外部輸入與容量耗盡一律以值回報而不 panic。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// 識別或預留槽位配額耗盡（INV-01、INV-12）。
    QuotaExhausted,
    /// 目標掛載、視窗、請求或執行期已過期或已關閉（INV-04、INV-11）。
    StaleHandle,
    /// 同掛載同動作已有在途操作（INV-06）。
    ActionBusy,
    /// 結構或狀態轉移違反契約（例如循環作用域、非法拖放）。
    InvalidState,
    /// 外部主題或 JSON 輸入語法／結構／深度違法（INV-09、INV-25）。
    InvalidFormat,
    /// 色彩對比未達 WCAG 門檻。
    ContrastViolation,
    /// 能力受限或環境版次過期（INV-20、INV-24）。
    CapabilityUnavailable,
    /// 不支援的格式、快照或元件目錄主要版次（TH-12、TH-25）。
    VersionUnsupported,
    /// 執行期跨程序橋接（如 Tauri）或介面協議不符（§12.1）。
    ProtocolMismatch,
    /// 系統處於降級或宿主失敗隔離狀態。
    HostFailure,
    /// 檔案大小、陣列長度、作用域數或資源配額超限（主題規格 §8）。
    LimitExceeded,
    /// 外部字型、圖示或圖片資源驗證／解析失敗（主題規格 §8）。
    Resource,
}

/// <summary>核心操作回傳的輕量錯誤值，不攜帶任意使用者文字以符合隱私不變量 INV-18。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BricksError {
    pub kind: ErrorKind,
    pub code: &'static str,
}

impl BricksError {
    pub const fn new(kind: ErrorKind, code: &'static str) -> Self {
        Self { kind, code }
    }

    pub const fn quota(code: &'static str) -> Self {
        Self::new(ErrorKind::QuotaExhausted, code)
    }

    pub const fn stale(code: &'static str) -> Self {
        Self::new(ErrorKind::StaleHandle, code)
    }

    pub const fn action_busy(code: &'static str) -> Self {
        Self::new(ErrorKind::ActionBusy, code)
    }

    pub const fn invalid(code: &'static str) -> Self {
        Self::new(ErrorKind::InvalidState, code)
    }

    pub const fn format(code: &'static str) -> Self {
        Self::new(ErrorKind::InvalidFormat, code)
    }

    pub const fn contrast(code: &'static str) -> Self {
        Self::new(ErrorKind::ContrastViolation, code)
    }

    pub const fn capability(code: &'static str) -> Self {
        Self::new(ErrorKind::CapabilityUnavailable, code)
    }

    pub const fn version(code: &'static str) -> Self {
        Self::new(ErrorKind::VersionUnsupported, code)
    }

    pub const fn protocol(code: &'static str) -> Self {
        Self::new(ErrorKind::ProtocolMismatch, code)
    }

    pub const fn host_failure(code: &'static str) -> Self {
        Self::new(ErrorKind::HostFailure, code)
    }

    pub const fn limit_exceeded(code: &'static str) -> Self {
        Self::new(ErrorKind::LimitExceeded, code)
    }

    pub const fn resource(code: &'static str) -> Self {
        Self::new(ErrorKind::Resource, code)
    }
}

impl core::fmt::Display for BricksError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{:?}({})", self.kind, self.code)
    }
}

impl core::error::Error for BricksError {}

/// <summary>可固定容量保存的診斷記錄，不含個資或任意欄位內容（INV-18）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub kind: ErrorKind,
    pub code: &'static str,
    pub subject_id: u64,
    pub revision: u64,
}

impl Diagnostic {
    pub const fn new(kind: ErrorKind, code: &'static str, subject_id: u64, revision: u64) -> Self {
        Self {
            kind,
            code,
            subject_id,
            revision,
        }
    }
}
