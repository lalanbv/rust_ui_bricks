//! 本機附件清單。只檢查容量、副檔名與檔頭，不解析文件，也不傳輸內容。
use crate::{
    View,
    behavior::{
        DropLocation, DropRejectionReason, DropzoneConfig, DropzoneEngine, EXT_PDF, EXT_PNG,
        ExternalDrop,
    },
    skin::*,
    tokens::UploadFileId,
};
use std::{
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    sync::Arc,
};

/// <summary>路徑只表示當次拖放的來源，日後開啟前仍須重新驗證。範例不代表實體檔案。</summary>
#[derive(Debug, Clone)]
pub enum DocumentSource {
    Path(PathBuf),
    Bytes(Arc<[u8]>),
    Sample,
}
/// <summary>畫面名稱只供顯示，儲存或開啟檔案時要取用原始來源。</summary>
#[derive(Debug, Clone)]
pub struct Document {
    pub id: UploadFileId,
    pub name: String,
    pub size: u64,
    pub source: DocumentSource,
}
/// <summary>區分讀取失敗和政策拒收，方便應用提供具體提示。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentError {
    Read(ErrorKind),
    Rejected(DropRejectionReason),
}
impl std::fmt::Display for DocumentError {
    /// <summary>提供可直接放入通知的短訊息，不洩露本機路徑。</summary>
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use DropRejectionReason::*;
        f.write_str(match self {
            Self::Read(_) => "無法讀取這份文件",
            Self::Rejected(TooManyFiles) => "附件已達件數上限",
            Self::Rejected(FileTooLarge) => "檔案超過 10 MiB",
            Self::Rejected(FileTooSmall) => "檔案過短，無法核對檔頭",
            Self::Rejected(InvalidType | UnsafeContent) => "請選擇副檔名與檔頭相符的 PDF 或 PNG",
            Self::Rejected(Disabled) => "目前無法新增附件",
            Self::Rejected(IdExhausted) => "附件識別已用盡",
        })
    }
}
impl std::error::Error for DocumentError {}
impl From<std::io::Error> for DocumentError {
    /// <summary>保留讀取錯誤種類，不把本機完整路徑寫進提示。</summary>
    fn from(error: std::io::Error) -> Self {
        Self::Read(error.kind())
    }
}
impl From<DropRejectionReason> for DocumentError {
    /// <summary>保留核心拒收理由。</summary>
    fn from(reason: DropRejectionReason) -> Self {
        Self::Rejected(reason)
    }
}
/// <summary>每次操作分別回報點擊、拖入成功與失敗件數，以及移除的項目。</summary>
#[derive(Default, Debug)]
pub struct DropEvent {
    pub location: Option<DropLocation>,
    pub clicked: bool,
    pub accepted: usize,
    pub rejected: usize,
    pub last_error: Option<DocumentError>,
    pub removed: Option<UploadFileId>,
}
/// <summary>固定件數的 PDF 與 PNG 附件。每件上限 10 MiB，接受後保留路徑或共用位元組。</summary>
pub struct Documents<const N: usize = 4> {
    external: ExternalDrop,
    zone: DropzoneEngine<N>,
    files: Vec<Document>,
}
impl<const N: usize> Default for Documents<N> {
    /// <summary>使用同一容量設定建立驗證器和附件清單。</summary>
    fn default() -> Self {
        Self {
            external: ExternalDrop::default(),
            zone: DropzoneEngine::new(DropzoneConfig {
                max_files: N,
                min_size_bytes: 8,
                max_size_bytes: 10 * 1024 * 1024,
                allowed_ext_mask: EXT_PDF | EXT_PNG,
                disabled: false,
            }),
            files: Vec::new(),
        }
    }
}
impl<const N: usize> Documents<N> {
    /// <summary>依加入順序讀取本機清單。</summary>
    pub fn entries(&self) -> &[Document] {
        &self.files
    }
    /// <summary>實際接收件數。</summary>
    pub fn len(&self) -> usize {
        self.files.len()
    }
    /// <summary>目前是否沒有附件。</summary>
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
    /// <summary>按穩定識別移除並釋放容量。過期識別不會影響其他檔案。</summary>
    pub fn remove(&mut self, id: UploadFileId) -> Option<Document> {
        let i = self.files.iter().position(|d| d.id == id)?;
        self.zone.remove(id);
        Some(self.files.remove(i))
    }
    /// <summary>先檢查容量與大小，再讀取固定長度檔頭。</summary>
    fn check_size(&self, size: u64) -> Result<(), DocumentError> {
        if self.len() >= N {
            return Err(DropRejectionReason::TooManyFiles.into());
        }
        if size > self.zone.config.max_size_bytes {
            return Err(DropRejectionReason::FileTooLarge.into());
        }
        if size < self.zone.config.min_size_bytes {
            return Err(DropRejectionReason::FileTooSmall.into());
        }
        Ok(())
    }
    /// <summary>名稱與檔頭必須相符，未通過驗證前不消耗識別或名額。</summary>
    fn insert(
        &mut self,
        name: &str,
        size: u64,
        header: &[u8],
        source: DocumentSource,
    ) -> Result<UploadFileId, DocumentError> {
        let bit = match Path::new(name).extension().and_then(|e| e.to_str()) {
            Some(e) if e.eq_ignore_ascii_case("pdf") && header.starts_with(b"%PDF-") => EXT_PDF,
            Some(e)
                if e.eq_ignore_ascii_case("png") && header.starts_with(b"\x89PNG\r\n\x1a\n") =>
            {
                EXT_PNG
            }
            _ => return Err(DropRejectionReason::InvalidType.into()),
        };
        let id = self.zone.accept_file(size, bit, Some(header))?;
        self.zone.set_progress(id, 100);
        let name = name
            .chars()
            .filter(|c| {
                !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
            .take(255)
            .collect();
        self.files.push(Document {
            id,
            name,
            size,
            source,
        });
        Ok(id)
    }
    /// <summary>拖入的本機檔案只取固定長度檔頭，限制大小、類型及數目，不打開文件檢視器。</summary>
    pub fn add_path(&mut self, path: impl AsRef<Path>) -> Result<UploadFileId, DocumentError> {
        let path = path.as_ref();
        let meta = path.symlink_metadata()?;
        if !meta.is_file() {
            return Err(DropRejectionReason::InvalidType.into());
        }
        self.check_size(meta.len())?;
        let mut file = std::fs::File::open(path)?;
        let meta = file.metadata()?;
        if !meta.is_file() {
            return Err(DropRejectionReason::InvalidType.into());
        }
        self.check_size(meta.len())?;
        let mut buf = [0; 8];
        file.read_exact(&mut buf)?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.insert(
            &name,
            meta.len(),
            &buf,
            DocumentSource::Path(path.to_owned()),
        )
    }
    /// <summary>只提供記憶體內容的宿主也經由相同驗證路徑。保留共用資料，不再複製整份文件。</summary>
    pub fn add_bytes(
        &mut self,
        name: &str,
        bytes: Arc<[u8]>,
    ) -> Result<UploadFileId, DocumentError> {
        let len = bytes.len() as u64;
        self.check_size(len)?;
        let mut header = [0; 8];
        header.copy_from_slice(&bytes[..8]);
        self.insert(name, len, &header, DocumentSource::Bytes(bytes))
    }
    /// <summary>新增範例只登記中繼資料，從不向外傳輸檔案。來源明確標為範例。</summary>
    pub fn sample_pdf(&mut self, name: &str, size: u64) -> Result<UploadFileId, DocumentError> {
        self.check_size(size)?;
        self.insert(name, size, b"%PDF-1.7", DocumentSource::Sample)
    }
}
impl Sheet<'_> {
    /// <summary>在實際可見、可互動且命中的區域消耗一次拖入事件，多個拖放區互不搶件。</summary>
    pub fn drop_zone<const N: usize>(
        &self,
        b: Box2,
        hint: &str,
        files: &mut Documents<N>,
    ) -> DropEvent {
        let mut event = DropEvent::default();
        let t = self.t;
        let (x, y, w, h) = b;
        if w < 48 || h < 72 {
            files.external.leave();
            return event;
        }
        let on = self.ui.is_enabled()
            && self.ui.memory(|m| m.allows_interaction(self.ui.layer_id()))
            && self.ui.rect_contains_pointer(self.rect(b));
        let origin = self.rect(b).min;
        let location = self.ui.input(|i| {
            if i.raw.hovered_files.is_empty() && i.raw.dropped_files.is_empty() {
                return None;
            }
            let p = i.pointer.hover_pos()?;
            let local = (p - origin) / self.zoom;
            let m = i.modifiers;
            Some(DropLocation {
                window: (p.x.round() as i32, p.y.round() as i32),
                local: (local.x.round() as i32, local.y.round() as i32),
                shift: m.shift,
                alt: m.alt,
                ctrl: m.ctrl,
                command: m.command,
            })
        });
        let active = files.external.drag_over(on, location);
        let hovered = active
            && self
                .ui
                .input(|i| !i.raw.hovered_files.is_empty() && i.raw.dropped_files.is_empty());
        self.tile(b, 15, if hovered { t.chosen } else { t.faint }, CLEAR);
        let edge = if hovered { t.blue } else { t.edge };
        for top in [y, y + h] {
            for left in (x + 14..x + w - 14).step_by(5) {
                self.path(&[(left, top), (left + 3, top)], 1., edge);
            }
        }
        for left in [x, x + w] {
            for top in (y + 14..y + h - 14).step_by(5) {
                self.path(&[(left, top), (left, top + 3)], 1., edge);
            }
        }
        for (cx, cy, start) in [
            (x + 14, y + 14, 2),
            (x + w - 14, y + 14, 3),
            (x + w - 14, y + h - 14, 0),
            (x + 14, y + h - 14, 1),
        ] {
            for j in 0..5 {
                let points = [j as f32, j as f32 + 0.55].map(|v| {
                    let a = (start as f32 + v / 5.) * std::f32::consts::FRAC_PI_2;
                    (
                        cx + (14. * a.cos()).round() as i32,
                        cy + (14. * a.sin()).round() as i32,
                    )
                });
                self.path(&points, 1., edge);
            }
        }
        let cx = x + w / 2;
        let cy = y + h / 4;
        self.path(
            &[
                (cx - 6, cy + 2),
                (cx - 6, cy + 6),
                (cx + 6, cy + 6),
                (cx + 6, cy + 2),
            ],
            1.4,
            t.text,
        );
        self.path(
            &[(cx - 4, cy - 2), (cx, cy - 6), (cx + 4, cy - 2)],
            1.4,
            t.text,
        );
        self.path(&[(cx, cy - 6), (cx, cy + 3)], 1.4, t.text);
        self.fitted((x + 9, y + h / 2 - 8, w - 18, 24), hint, 13.4, true, t.text);
        let note = if w >= 360 {
            format!("上限 {N} 檔 · 單檔 ≤ 10MB · 僅本機檢查檔頭")
        } else {
            format!("PDF / PNG · {N} 檔 · 每檔 10MB")
        };
        self.fitted((x + 9, y + h - 38, w - 18, 22), &note, 12.3, false, t.dim);
        event.clicked = self.click(b, hint);
        if active && self.ui.input(|i| !i.raw.dropped_files.is_empty()) {
            let incoming = self
                .ui
                .input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
            let Some((position, incoming)) = files
                .external
                .deliver(on, incoming, |pos, items| (pos, items))
            else {
                return event;
            };
            event.location = Some(position);
            for file in incoming {
                let result = match (file.path, file.bytes) {
                    (Some(path), _) => files.add_path(path),
                    (_, Some(bytes)) => files.add_bytes(&file.name, bytes),
                    _ => Err(DropRejectionReason::InvalidType.into()),
                };
                match result {
                    Ok(_) => {
                        event.accepted += 1;
                    }
                    Err(reason) => {
                        event.rejected += 1;
                        event.last_error = Some(reason);
                    }
                }
            }
        }
        if event.accepted != 0 {
            self.ui.ctx().request_repaint();
        }
        event
    }
    /// <summary>只繪製本幀已預留空間的文件列。新增項目將隨下幀排版一起顯示。</summary>
    pub fn document_rows<const N: usize>(
        &self,
        b: Box2,
        files: &mut Documents<N>,
    ) -> Option<UploadFileId> {
        let (x, top, w, h) = b;
        let t = self.t;
        let mut remove = None;
        if w < 128 {
            return None;
        }
        for (i, file) in files
            .entries()
            .iter()
            .take(h.max(0) as usize / 50)
            .enumerate()
        {
            let y = top + 24 + i as i32 * 50;
            self.tile((x, y - 24, w, 48), 13, t.faint, t.line);
            let right = x + w;
            let end = if w >= 340 { right - 167 } else { right - 68 };
            if w >= 250 {
                self.text(
                    (end, y),
                    R,
                    &format!("{} KB", file.size.div_ceil(1024)),
                    12.,
                    false,
                    t.dim,
                );
            }
            let width = end - x - if w >= 250 { 80 } else { 12 };
            self.leading((x + 11, y - 18, width, 36), &file.name, 13.2, true, t.text);
            if w >= 340 {
                self.tile(
                    (right - 123, y - 11, 54, 22),
                    11,
                    mix(t.paper, t.ok, 0.1),
                    CLEAR,
                );
                self.text((right - 96, y), C, "已完成", 11.8, true, t.ok);
            }
            self.text((right - 35, y), C, "移除", 12.4, true, t.dim);
            if self.click((right - 60, y - 18, 49, 36), &format!("移除 {}", file.name)) {
                remove = Some(file.id);
            }
        }
        if let Some(id) = remove {
            files.remove(id);
            self.ui.ctx().request_repaint();
        }
        remove
    }
}
impl View<'_> {
    /// <summary>拖入 PDF 或 PNG，點擊由應用決定是否開檔或插入範例。返回本幀變更。</summary>
    pub fn documents<const N: usize>(&mut self, hint: &str, files: &mut Documents<N>) -> DropEvent {
        let mut event = self.block("drop", 0., 113., |s, w| {
            s.drop_zone((0, 0, w, 113), hint, files)
        });
        event.removed = self.file_list(files);
        event
    }
    /// <summary>以按鈕接收應用提供的本機路徑。只有點擊時才呼叫選檔函式，取消不影響附件。元件不傳輸資料。</summary>
    pub fn upload<const N: usize>(
        &mut self,
        label: &str,
        files: &mut Documents<N>,
        choose: impl FnOnce() -> Option<PathBuf>,
    ) -> DropEvent {
        let mut event = DropEvent {
            clicked: self
                .toolbar_button(label, 112., true, files.len() < N)
                .clicked(),
            ..Default::default()
        };
        if event.clicked
            && let Some(path) = choose()
        {
            match files.add_path(path) {
                Ok(_) => event.accepted = 1,
                Err(e) => {
                    event.rejected = 1;
                    event.last_error = Some(e);
                }
            }
        }
        event.removed = self.file_list(files);
        event
    }
    /// <summary>按鈕選檔及拖放共用同一附件顯示、移除和穩定識別。</summary>
    fn file_list<const N: usize>(&mut self, files: &mut Documents<N>) -> Option<UploadFileId> {
        if !files.is_empty() {
            let height = files.len() as i32 * 50;
            return self.block("files", 0., height as f32, |s, w| {
                s.document_rows((0, 0, w, height), files)
            });
        }
        None
    }
}
