//! react-dropzone 風格 0GC 檔案拖放驗證與上傳生命週期引擎。
//!
//! 參考 `react-dropzone/react-dropzone` 並結合 Rust UI Bricks 安全邊界：
//! - 內建巢狀拖入深度計數器（`drag_depth`），徹底消除子節點 `dragenter`/`dragleave` 閃爍問題。
//! - 宣告式位元遮罩副檔名、檔案大小上下限、最大數量限制，並可整合 `validate_image_asset` 魔術位元組檢查防禦惡意 SVG/XSS。
//! - 每個已接受檔案具嚴格線性生命週期（`Queued → Uploading(pct) → Completed | Failed | Cancelled`）。

use bricks_tokens::{IdAllocator, ImageFormat, UploadFileId, validate_image_asset};

/// <summary>視窗與容器的邏輯座標及修飾鍵。宿主先完成縮放和命中測試。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct DropLocation {
    pub window: (i32, i32),
    pub local: (i32, i32),
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
    pub command: bool,
}

/// <summary>外部拖放只保存本視窗的懸停位置。檔案、類型、路徑和讀取政策留在應用。</summary>
#[derive(Debug, Default)]
pub struct ExternalDrop {
    over: Option<DropLocation>,
}
impl ExternalDrop {
    /// <summary>命中才提供座標。停用、離開或換窗時立即清除樣式。</summary>
    pub fn drag_over(&mut self, enabled: bool, location: Option<DropLocation>) -> bool {
        self.over = location.filter(|_| enabled);
        self.over.is_some()
    }
    /// <summary>離開或卸載無回呼，重複清理安全。</summary>
    pub fn leave(&mut self) {
        self.over = None;
    }
    /// <summary>交付前先清除懸停，重複放開不再回呼。泛型保留宿主原始檔名、類型及資料來源。</summary>
    pub fn deliver<T, R>(
        &mut self,
        enabled: bool,
        files: T,
        accept: impl FnOnce(DropLocation, T) -> R,
    ) -> Option<R> {
        let position = self.over.take().filter(|_| enabled)?;
        Some(accept(position, files))
    }
}

pub const EXT_PNG: u16 = 1 << 0;
pub const EXT_JPEG: u16 = 1 << 1;
pub const EXT_WEBP: u16 = 1 << 2;
pub const EXT_SVG: u16 = 1 << 3;
pub const EXT_PDF: u16 = 1 << 4;
pub const EXT_JSON: u16 = 1 << 5;
pub const EXT_CSV: u16 = 1 << 6;
pub const EXT_ANY_IMAGE: u16 = EXT_PNG | EXT_JPEG | EXT_WEBP | EXT_SVG;
pub const EXT_ALL: u16 = EXT_ANY_IMAGE | EXT_PDF | EXT_JSON | EXT_CSV;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DropzonePhase {
    Idle,
    DragAccept,
    DragReject,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DropRejectionReason {
    Disabled,
    TooManyFiles,
    FileTooLarge,
    FileTooSmall,
    InvalidType,
    UnsafeContent,
    IdExhausted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UploadFilePhase {
    Queued,
    Uploading(u8),
    Completed,
    Failed,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UploadFileRecord {
    pub id: UploadFileId,
    pub size_bytes: u64,
    pub ext_bit: u16,
    pub phase: UploadFilePhase,
    pub alive: bool,
}

impl UploadFileRecord {
    const EMPTY: Self = Self {
        id: match UploadFileId::from_raw(1) {
            Some(id) => id,
            None => unreachable!(),
        },
        size_bytes: 0,
        ext_bit: 0,
        phase: UploadFilePhase::Cancelled,
        alive: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropzoneConfig {
    pub max_files: usize,
    pub min_size_bytes: u64,
    pub max_size_bytes: u64,
    pub allowed_ext_mask: u16,
    pub disabled: bool,
}

impl Default for DropzoneConfig {
    fn default() -> Self {
        Self {
            max_files: 8,
            min_size_bytes: 1,
            max_size_bytes: 10 * 1024 * 1024,
            allowed_ext_mask: EXT_ALL,
            disabled: false,
        }
    }
}

/// <summary>固定容量、0GC 之檔案拖放驗證與上傳管理引擎。</summary>
#[derive(Debug)]
pub struct DropzoneEngine<const MAX_FILES: usize> {
    alloc: IdAllocator,
    pub config: DropzoneConfig,
    phase: DropzonePhase,
    drag_depth: u16,
    files: [UploadFileRecord; MAX_FILES],
}

impl<const MAX_FILES: usize> DropzoneEngine<MAX_FILES> {
    pub const fn new(config: DropzoneConfig) -> Self {
        Self {
            alloc: IdAllocator::new(),
            config,
            phase: DropzonePhase::Idle,
            drag_depth: 0,
            files: [UploadFileRecord::EMPTY; MAX_FILES],
        }
    }

    pub const fn phase(&self) -> DropzonePhase {
        self.phase
    }

    pub const fn drag_depth(&self) -> u16 {
        self.drag_depth
    }

    pub fn active_file_count(&self) -> usize {
        self.files.iter().filter(|f| f.alive).count()
    }

    pub fn get(&self, id: UploadFileId) -> Option<&UploadFileRecord> {
        self.files.iter().find(|f| f.alive && f.id == id)
    }

    /// 進入拖放區域（含子節點）：深度計數器遞增，避免子節點事件導致視覺閃爍。
    pub fn drag_enter(&mut self, matches_policy: bool) -> DropzonePhase {
        if self.config.disabled {
            self.drag_depth = 0;
            self.phase = DropzonePhase::Idle;
            return self.phase;
        }
        self.drag_depth = self.drag_depth.saturating_add(1);
        self.phase = if matches_policy {
            DropzonePhase::DragAccept
        } else {
            DropzonePhase::DragReject
        };
        self.phase
    }

    /// 離開拖放區域：僅在深度歸零時回到 `Idle`。
    pub fn drag_leave(&mut self) -> DropzonePhase {
        self.drag_depth = self.drag_depth.saturating_sub(1);
        if self.drag_depth == 0 {
            self.phase = DropzonePhase::Idle;
        }
        self.phase
    }

    /// 完成放置並重設拖曳視覺態。
    pub fn finish_drop_gesture(&mut self) {
        self.drag_depth = 0;
        self.phase = DropzonePhase::Idle;
    }

    /// 驗證並接受單一檔案：可選帶入前段或完整位元組，對圖片類執行魔術位元組與 SVG XSS 掃描。
    pub fn accept_file(
        &mut self,
        size_bytes: u64,
        ext_bit: u16,
        sample_bytes: Option<&[u8]>,
    ) -> Result<UploadFileId, DropRejectionReason> {
        if self.config.disabled {
            return Err(DropRejectionReason::Disabled);
        }
        if ext_bit == 0 || (ext_bit & !self.config.allowed_ext_mask) != 0 {
            return Err(DropRejectionReason::InvalidType);
        }
        if size_bytes < self.config.min_size_bytes {
            return Err(DropRejectionReason::FileTooSmall);
        }
        if size_bytes > self.config.max_size_bytes {
            return Err(DropRejectionReason::FileTooLarge);
        }
        if let Some(bytes) = sample_bytes.filter(|_| (ext_bit & EXT_ANY_IMAGE) != 0) {
            if (bytes.len() as u64) > self.config.max_size_bytes {
                return Err(DropRejectionReason::FileTooLarge);
            }
            let max_sample = usize::try_from(self.config.max_size_bytes).unwrap_or(usize::MAX);
            let detected = validate_image_asset(bytes, max_sample)
                .map_err(|_| DropRejectionReason::UnsafeContent)?;
            // 交叉核對偵測魔術位元組格式與宣告副檔名，防止 MIME/副檔名偽造
            let expected_bit = match detected {
                ImageFormat::Png => EXT_PNG,
                ImageFormat::Jpeg => EXT_JPEG,
                ImageFormat::Webp => EXT_WEBP,
                ImageFormat::SafeSvg => EXT_SVG,
            };
            if (ext_bit & expected_bit) == 0 {
                return Err(DropRejectionReason::InvalidType);
            }
        }

        let limit = self.config.max_files.min(MAX_FILES);
        if self.active_file_count() >= limit {
            return Err(DropRejectionReason::TooManyFiles);
        }

        let raw = self
            .alloc
            .next_raw()
            .map_err(|_| DropRejectionReason::IdExhausted)?;
        let id = UploadFileId::from_raw(raw).ok_or(DropRejectionReason::IdExhausted)?;
        let slot = self
            .files
            .iter_mut()
            .find(|f| !f.alive)
            .ok_or(DropRejectionReason::TooManyFiles)?;
        *slot = UploadFileRecord {
            id,
            size_bytes,
            ext_bit,
            phase: UploadFilePhase::Queued,
            alive: true,
        };
        Ok(id)
    }

    /// 更新上傳進度（僅限 `Queued` / `Uploading` 態且進度單調不倒退；終態不可回頭）。
    pub fn set_progress(&mut self, id: UploadFileId, percent: u8) -> bool {
        for f in &mut self.files {
            if f.alive && f.id == id {
                let prev = match f.phase {
                    UploadFilePhase::Queued => 0,
                    UploadFilePhase::Uploading(p) => p,
                    _ => return false,
                };
                let clamped = percent.min(100);
                if clamped < prev {
                    return false;
                }
                f.phase = if clamped >= 100 {
                    UploadFilePhase::Completed
                } else {
                    UploadFilePhase::Uploading(clamped)
                };
                return true;
            }
        }
        false
    }

    pub fn fail(&mut self, id: UploadFileId) -> bool {
        for f in &mut self.files {
            if f.alive
                && f.id == id
                && matches!(
                    f.phase,
                    UploadFilePhase::Queued | UploadFilePhase::Uploading(_)
                )
            {
                f.phase = UploadFilePhase::Failed;
                return true;
            }
        }
        false
    }

    pub fn cancel(&mut self, id: UploadFileId) -> bool {
        for f in &mut self.files {
            if f.alive
                && f.id == id
                && matches!(
                    f.phase,
                    UploadFilePhase::Queued | UploadFilePhase::Uploading(_)
                )
            {
                f.phase = UploadFilePhase::Cancelled;
                return true;
            }
        }
        false
    }

    pub fn remove(&mut self, id: UploadFileId) -> bool {
        for f in &mut self.files {
            if f.alive && f.id == id {
                f.alive = false;
                return true;
            }
        }
        false
    }

    pub fn clear(&mut self) {
        for f in &mut self.files {
            f.alive = false;
        }
        self.drag_depth = 0;
        self.phase = DropzonePhase::Idle;
    }
}
