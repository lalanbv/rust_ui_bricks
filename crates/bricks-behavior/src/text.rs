//! 固定容量的局部文字、控制式提議與有界交付。
//! 宿主持有完整的編輯器文字，僅在預編輯結束後送入。降級時保留原文，
//! 以目前票重試或明確取消。應用的文字長度規則獨立於本模組的位元組容量。
use crate::FieldOwnership;
use bricks_tokens::{BricksError, MountId};
use core::fmt;
use core::sync::atomic::{AtomicU64, Ordering};

// 視窗可以各自重用掛載號，但同號的兩個控制式編輯器不可互相接受回覆。
static NEXT_TEXT: AtomicU64 = AtomicU64::new(1);

pub const TEXT_BYTES: usize = 256;

#[derive(Clone, Copy)]
pub(crate) struct Value {
    data: [u8; TEXT_BYTES],
    len: usize,
}

impl fmt::Debug for Value {
    /// <summary>診斷只提供長度，避免衍生的偵錯輸出洩露使用者文字。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Value").field("len", &self.len).finish()
    }
}

impl Value {
    /// <summary>只拷貝完整 UTF-8 字串。先檢查長度，超出容量時完全不寫入。</summary>
    pub(crate) fn copy(text: &str) -> Result<Self, BricksError> {
        if text.len() > TEXT_BYTES {
            return Err(BricksError::limit_exceeded("text.too_many_bytes"));
        }
        let mut data = [0; TEXT_BYTES];
        data[..text.len()].copy_from_slice(text.as_bytes());
        Ok(Self {
            data,
            len: text.len(),
        })
    }

    /// <summary>所有寫入皆來自完整字串，讀回時重新以安全介面檢查編碼。</summary>
    pub(crate) fn get(&self) -> &str {
        core::str::from_utf8(&self.data[..self.len]).unwrap_or_default()
    }
}

/// <summary>每次掛載由執行期配發唯一識別。同值重設僅作廢舊票，不推進正式版次。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextStamp {
    owner: u64,
    mount: MountId,
    revision: u64,
    generation: u64,
}

impl TextStamp {
    /// <summary>供宿主把交付路由到原掛載。新掛載必須使用新識別。</summary>
    pub const fn mount(self) -> MountId {
        self.mount
    }

    /// <summary>只有正式值改變才推進，可用於驗證依賴。</summary>
    pub const fn revision(self) -> u64 {
        self.revision
    }

    /// <summary>先檢查兩個計數的容量，確保失敗時既有值和待決票不受污染。</summary>
    fn next(mut self, changed: bool) -> Result<Self, BricksError> {
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("text.generation"))?;
        if changed {
            self.revision = self
                .revision
                .checked_add(1)
                .ok_or_else(|| BricksError::quota("text.revision"))?;
        }
        Ok(self)
    }
}

/// <summary>意圖和完整文字佔同一個槽，交付時移出，允許接收器再操作欄位。</summary>
#[derive(Debug)]
pub struct TextNotice {
    pub stamp: TextStamp,
    pub ownership: FieldOwnership,
    value: Value,
}

impl TextNotice {
    /// <summary>只在該通知存活期間借用文字，不保留宿主的暫存指標。</summary>
    pub fn text(&self) -> &str {
        self.value.get()
    }
}

/// <summary>每視窗可共用的文字通知環形佇列。容量在冷建立時確定。</summary>
#[derive(Debug)]
pub struct TextQueue<const N: usize = 64> {
    slots: [Option<TextNotice>; N],
    head: usize,
    len: usize,
}

impl<const N: usize> Default for TextQueue<N> {
    /// <summary>預留全部通知，不在輸入路徑增長容量。</summary>
    fn default() -> Self {
        Self {
            slots: [const { None }; N],
            head: 0,
            len: 0,
        }
    }
}

impl<const N: usize> TextQueue<N> {
    /// <summary>回報尚待交付的工作數，呼叫者可按每輪預算分批取出。</summary>
    pub const fn pending(&self) -> usize {
        self.len
    }

    /// <summary>在改動欄位前保留整筆通知。零容量合法且永遠拒絕新工作。</summary>
    fn enqueue(&mut self, notice: TextNotice) -> Result<(), BricksError> {
        if self.len == N {
            return Err(BricksError::quota("text.queue_full"));
        }
        self.slots[(self.head + self.len) % N] = Some(notice);
        self.len += 1;
        Ok(())
    }

    /// <summary>只移出一個已接受項目。重設和新提議不會刪掉仍待交付的舊通知。</summary>
    pub fn pop(&mut self) -> Option<TextNotice> {
        if self.len == 0 {
            return None;
        }
        let notice = self.slots[self.head].take();
        self.head = (self.head + 1) % N;
        self.len -= 1;
        notice
    }
}

/// <summary>一個掛載的一份正式文字及最多一個可裁決的提議。</summary>
#[derive(Debug)]
pub struct TextField {
    stamp: TextStamp,
    ownership: FieldOwnership,
    official: Value,
    proposal: Option<Value>,
    blocked: Option<BricksError>,
}

impl TextField {
    /// <summary>必須使用新掛載識別。只借語義的欄位沿用應用自己的文字所有權。</summary>
    pub fn new(
        mount: MountId,
        ownership: FieldOwnership,
        initial: &str,
    ) -> Result<Self, BricksError> {
        if !mount.is_valid() || ownership == FieldOwnership::BorrowedSemantics {
            return Err(BricksError::invalid("text.invalid_owner"));
        }
        let official = Value::copy(initial)?;
        let owner = NEXT_TEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| BricksError::quota("text.owner_exhausted"))?;
        Ok(Self {
            stamp: TextStamp {
                owner,
                mount,
                revision: 1,
                generation: 1,
            },
            ownership,
            official,
            proposal: None,
            blocked: None,
        })
    }

    /// <summary>取得已確認值。被阻擋期間不得用這個值自動覆寫宿主的全文。</summary>
    pub fn value(&self) -> &str {
        self.official.get()
    }

    /// <summary>在接收輸入或發起應用回填時取得，回呼不可重新取票冒充新輸入。</summary>
    pub const fn stamp(&self) -> TextStamp {
        self.stamp
    }

    /// <summary>容量不足或有待決提議時，表單應保留草稿並阻擋提交。</summary>
    pub const fn can_submit(&self) -> bool {
        self.proposal.is_none() && self.blocked.is_none()
    }

    /// <summary>非空時宿主須提供全文重試及取消選項，禁止默默截斷。</summary>
    pub const fn blocked(&self) -> Option<BricksError> {
        self.blocked
    }

    /// <summary>使用最新一次使用者輸入取代舊候選，正式值只在局部編輯或應用確認時改變。</summary>
    pub fn edit<const N: usize>(
        &mut self,
        base: TextStamp,
        text: &str,
        queue: &mut TextQueue<N>,
    ) -> Result<bool, BricksError> {
        self.check(base)?;
        if text == self.value() {
            if !self.can_submit() {
                self.cancel(base)?;
            }
            return Ok(false);
        }
        if self.proposal.as_ref().is_some_and(|v| v.get() == text) {
            return Ok(false);
        }
        let local = self.ownership == FieldOwnership::Local;
        let next = base.next(local)?;
        let copy = Value::copy(text).and_then(|value| {
            queue.enqueue(TextNotice {
                stamp: next,
                ownership: self.ownership,
                value,
            })?;
            Ok(value)
        });
        let value = match copy {
            Ok(value) => value,
            Err(reason) => {
                // 宿主已有較新的全文，舊提議不能再寫回。失敗不消耗正式值版次。
                self.stamp = base.next(false)?;
                self.proposal = None;
                self.blocked = Some(reason);
                return Err(reason);
            }
        };
        self.stamp = next;
        self.blocked = None;
        if local {
            self.official = value;
        } else {
            self.proposal = Some(value);
        }
        Ok(true)
    }

    /// <summary>只有最新控制式票能結案一次。拒絕不產生回填意圖。</summary>
    pub fn resolve(&mut self, stamp: TextStamp, accept: bool) -> Result<bool, BricksError> {
        self.check(stamp)?;
        let proposed = self
            .proposal
            .ok_or_else(|| BricksError::stale("text.no_proposal"))?;
        self.stamp = stamp.next(accept)?;
        self.proposal = None;
        if accept {
            self.official = proposed;
        }
        Ok(accept)
    }

    /// <summary>程式回填或明確重設。即使內容相同也撤銷待決票，且絕不生成使用者通知。</summary>
    pub fn reset(&mut self, base: TextStamp, value: &str) -> Result<bool, BricksError> {
        self.check(base)?;
        let next = Value::copy(value)?;
        let changed = self.value() != value;
        self.stamp = base.next(changed)?;
        self.official = next;
        self.blocked = None;
        self.proposal = None;
        Ok(changed)
    }

    /// <summary>明確取消宿主全文或待決提議，允許宿主重新顯示正式值。</summary>
    pub fn cancel(&mut self, base: TextStamp) -> Result<(), BricksError> {
        self.check(base)?;
        self.stamp = base.next(false)?;
        self.proposal = None;
        self.blocked = None;
        Ok(())
    }

    /// <summary>先核對掛載及基準，再做任何容量判斷，避免舊回呼干擾新編輯。</summary>
    fn check(&self, base: TextStamp) -> Result<(), BricksError> {
        if self.stamp != base {
            return Err(BricksError::stale("text.stale_stamp"));
        }
        Ok(())
    }
}

/// <summary>繪製不回填文字。要求重建時只保留最新字型，等輸入法結束後才交給宿主。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorUpdate {
    Repaint,
    Deferred,
    Rebuild(bricks_tokens::LayoutRevision),
}

/// <summary>量測票僅保存識別和版次。數值結果由宿主繪製，不保存任何原文。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextMeasure {
    layout: u64,
    text: TextStamp,
    font: bricks_tokens::LayoutRevision,
    geometry: bricks_tokens::GeometryRevision,
    serial: u64,
}

/// <summary>一個原生編輯器一份，與欄位一起卸載。同一文字欄位的兩個檢視也不能互換量測。</summary>
#[derive(Debug)]
pub struct EditorLayout {
    owner: u64,
    layout: u64,
    font: bricks_tokens::LayoutRevision,
    desired: bricks_tokens::LayoutRevision,
    composing: bool,
    serial: u64,
    pending: Option<TextMeasure>,
}

impl EditorLayout {
    /// <summary>從實際使用的字型開始，不持有編輯器或表單的借用。</summary>
    pub fn new(
        field: &TextField,
        font: bricks_tokens::LayoutRevision,
    ) -> Result<Self, BricksError> {
        if !font.is_valid() {
            return Err(BricksError::invalid("text.font"));
        }
        let layout = NEXT_TEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| BricksError::quota("text.owner_exhausted"))?;
        Ok(Self {
            owner: field.stamp().owner,
            layout,
            font,
            desired: font,
            composing: false,
            serial: 0,
            pending: None,
        })
    }

    /// <summary>純換色或組字通知傳入空字型。字型版次由宿主嚴格遞增，傳入舊版不改變預編輯狀態。</summary>
    pub fn update(
        &mut self,
        composing: bool,
        font: Option<bricks_tokens::LayoutRevision>,
    ) -> Result<EditorUpdate, BricksError> {
        if let Some(next) = font {
            if !next.is_valid() || next < self.desired {
                return Err(BricksError::stale("text.font"));
            }
            self.desired = next;
        }
        self.composing = composing;
        if composing || self.desired != self.font {
            self.pending = None;
        }
        if self.desired == self.font {
            return Ok(EditorUpdate::Repaint);
        }
        if composing {
            return Ok(EditorUpdate::Deferred);
        }
        self.font = self.desired;
        Ok(EditorUpdate::Rebuild(self.font))
    }

    /// <summary>只量測穩定的正式值。新一輪即使幾何和文字相同也會撤銷前一輪。</summary>
    pub fn measure(
        &mut self,
        field: &TextField,
        geometry: bricks_tokens::GeometryRevision,
    ) -> Result<TextMeasure, BricksError> {
        if self.composing
            || !field.can_submit()
            || self.owner != field.stamp().owner
            || !geometry.is_valid()
        {
            return Err(BricksError::invalid("text.not_measurable"));
        }
        self.serial = self
            .serial
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("text.measure"))?;
        let ticket = TextMeasure {
            layout: self.layout,
            text: field.stamp(),
            font: self.font,
            geometry,
            serial: self.serial,
        };
        self.pending = Some(ticket);
        Ok(ticket)
    }

    /// <summary>只交付一次，拒絕舊掛載、同值重設、預編輯、過期字型和幾何。</summary>
    pub fn accept(
        &mut self,
        ticket: TextMeasure,
        field: &TextField,
        geometry: bricks_tokens::GeometryRevision,
    ) -> bool {
        if self.pending != Some(ticket)
            || ticket.text != field.stamp()
            || !field.can_submit()
            || geometry != ticket.geometry
            || self.font != ticket.font
            || self.composing
        {
            return false;
        }
        self.pending = None;
        true
    }
}
