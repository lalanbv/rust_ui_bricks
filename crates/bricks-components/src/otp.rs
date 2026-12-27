//! 分格輸入的受控狀態。輸入、重新發送及檢查回覆分別核對各自的來源。
use crate::{Control, EditError, EditStamp, OtpInputSpec, Proposal};
use bricks_behavior::{OtpEngine, OtpPattern};
use bricks_tokens::{BricksError, MountId};

/// <summary>只有輸入期可編輯。應用決定何時開始檢查、宣告到期或重新發送。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OtpPhase {
    Editing,
    Checking,
    Accepted,
    Expired,
}

/// <summary>同一次繪製可依序發出多個操作。序號只在原始版次之內有效。</summary>
#[derive(Debug, Clone, Copy)]
pub struct OtpChange<const N: usize> {
    source: EditStamp,
    serial: u32,
    before: OtpEngine<N>,
    slots: OtpEngine<N>,
}

/// <summary>宿主在每次繪製前取得局部副本，原始狀態由應用獨佔。</summary>
#[derive(Debug)]
pub struct OtpEditor<const N: usize>(OtpChange<N>);

impl<const N: usize> OtpEditor<N> {
    /// <summary>以槽位引擎處理同一批按鍵。無變化、規格遭替換或內容不合法時不交付。</summary>
    pub fn edit(&mut self, change: impl FnOnce(&mut OtpEngine<N>)) -> Option<OtpChange<N>> {
        let mut next = self.0.slots;
        change(&mut next);
        if next == self.0.slots
            || next.disabled
            || next.pattern != self.0.slots.pattern
            || next.slot_count() != N
            || (0..N).any(|i| {
                next.slot_char(i)
                    .is_some_and(|c| !next.pattern.matches(c as u8))
            })
        {
            return None;
        }
        self.0.serial = self.0.serial.checked_add(1)?;
        self.0.before = self.0.slots;
        self.0.slots = next;
        Some(self.0)
    }
}

/// <summary>只在交給驗證服務的邊界讀取完整內容，診斷輸出不顯示原文。</summary>
pub struct OtpSubmission<const N: usize> {
    pub stamp: EditStamp,
    digits: [u8; N],
}

impl<const N: usize> OtpSubmission<N> {
    /// <summary>借用此次提交的完整英數字元，呼叫方負責傳送及敏感資料的儲存政策。</summary>
    pub const fn expose(&self) -> &[u8; N] {
        &self.digits
    }
}

impl<const N: usize> core::fmt::Debug for OtpSubmission<N> {
    /// <summary>不將送驗資料轉成可列印的陣列。</summary>
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("OtpSubmission(..)")
    }
}

/// <summary>每次掛載建立一次。挑戰識別跨按鍵保持穩定，輸入及回覆的版次則各自遞增。</summary>
#[derive(Debug)]
pub struct OtpState<const N: usize> {
    model: Control<OtpEngine<N>>,
    challenge: EditStamp,
    batch: Option<(EditStamp, u32)>,
    phase: OtpPhase,
}

impl<const N: usize> OtpState<N> {
    /// <summary>格數與既有規格的單位元組欄位一致。建構時檢查掛載及容量。</summary>
    pub fn new(mount: MountId, pattern: OtpPattern) -> Result<Self, BricksError> {
        if N > u8::MAX as usize {
            return Err(BricksError::invalid("otp.invalid_slot_count"));
        }
        let model = Control::new(mount, OtpEngine::new(N, pattern)?)?;
        Ok(Self {
            challenge: model.stamp(),
            model,
            batch: None,
            phase: OtpPhase::Editing,
        })
    }

    /// <summary>提供計時器在啟動當下保留識別。重新發送之後，先前的到期通知無效。</summary>
    pub const fn challenge(&self) -> EditStamp {
        self.challenge
    }

    /// <summary>區分已填滿、等待回覆及驗證通過。</summary>
    pub const fn phase(&self) -> OtpPhase {
        self.phase
    }

    /// <summary>供宿主繪製目前槽位，不允許繞過受控交付修改。</summary>
    pub const fn slots(&self) -> &OtpEngine<N> {
        self.model.value()
    }

    /// <summary>應用停用或不在輸入期時，按鍵及舊的回呼均不應被接受。</summary>
    pub fn editable(&self) -> bool {
        self.model.enabled() && self.phase == OtpPhase::Editing
    }

    /// <summary>投影不含驗證碼內容的欄位資訊，供主題及輔助節點使用。</summary>
    pub fn spec<'a>(&self, label: &'a str, helper_text: &'a str) -> OtpInputSpec<'a> {
        OtpInputSpec {
            mount: self.model.stamp().mount(),
            label,
            helper_text,
            slot_count: N as u8,
            active_slot: self.slots().active_slot() as u8,
            pattern: self.slots().pattern,
            completed: self.slots().is_complete(),
            disabled: !self.editable(),
        }
    }

    /// <summary>在檢視建立時捕捉來源，避免收到延遲訊息時套用新的版次。</summary>
    pub fn editor(&self) -> Option<OtpEditor<N>> {
        self.editable().then(|| {
            OtpEditor(OtpChange {
                source: self.model.stamp(),
                serial: 0,
                before: *self.slots(),
                slots: *self.slots(),
            })
        })
    }

    /// <summary>順序套用同一繪製回合的變更。只有填滿或改變完整內容才回傳真，移動游標不重複通知。</summary>
    pub fn update(&mut self, edit: OtpChange<N>) -> Result<bool, EditError> {
        if edit.source.mount() != self.challenge.mount() {
            return Err(EditError::ForeignMount);
        }
        if !self.editable() {
            return Err(EditError::Disabled);
        }
        // 只有上一個已收取的訊息能銜接下一個。同批的序號不能預支重新發送後的版次。
        let current = edit.source == self.model.stamp() && edit.serial == 1;
        if edit.before != *self.slots()
            || (!current && self.batch != Some((edit.source, edit.serial - 1)))
        {
            return Err(EditError::Stale);
        }
        let complete = edit.slots.is_complete()
            && (0..N).any(|i| edit.slots.slot_char(i) != self.slots().slot_char(i));
        self.model.replace(edit.slots)?;
        self.batch = Some((edit.source, edit.serial));
        Ok(complete)
    }

    /// <summary>送驗前確認全部槽位均有值。交付後清空顯示並撤銷舊輸入。</summary>
    pub fn submit(&mut self) -> Result<OtpSubmission<N>, EditError> {
        if !self.editable() {
            return Err(EditError::Disabled);
        }
        if !self.slots().is_complete() {
            return Err(EditError::Invalid);
        }
        let mut digits = [0; N];
        self.slots().write_filled(&mut digits);
        self.clear_to(OtpPhase::Checking, self.model.enabled())?;
        Ok(OtpSubmission {
            stamp: self.model.stamp(),
            digits,
        })
    }

    /// <summary>以送驗當時的憑據收取單次回覆。失敗後可以重新輸入。</summary>
    pub fn resolve(&mut self, reply: Proposal<bool>) -> Result<(), EditError> {
        let accepted = self.model.check(reply)?;
        if self.phase != OtpPhase::Checking {
            return Err(EditError::Invalid);
        }
        self.clear_to(
            if accepted {
                OtpPhase::Accepted
            } else {
                OtpPhase::Editing
            },
            true,
        )
    }

    /// <summary>只讓本次挑戰到期。輸入或等待回覆期間都要撤銷先前的結果。</summary>
    pub fn expire(&mut self, challenge: EditStamp) -> Result<(), EditError> {
        if challenge.mount() != self.challenge.mount() {
            return Err(EditError::ForeignMount);
        }
        if challenge != self.challenge {
            return Err(EditError::Stale);
        }
        if matches!(self.phase, OtpPhase::Accepted | OtpPhase::Expired) {
            return Err(EditError::Unchanged);
        }
        self.clear_to(OtpPhase::Expired, self.model.enabled())
    }

    /// <summary>由應用在新一輪發送成功時更新。沿用原掛載，不沿用驗證碼、計時器或回覆。</summary>
    pub fn resend(&mut self) -> Result<EditStamp, EditError> {
        self.clear_to(OtpPhase::Editing, self.model.enabled())?;
        self.challenge = self.model.stamp();
        Ok(self.challenge)
    }

    /// <summary>停用會清除未完成輸入及等待中的回覆，重新啟用不能恢復已到期或已通過的挑戰。</summary>
    pub fn set_enabled(&mut self, enabled: bool) -> Result<(), EditError> {
        if enabled != self.model.enabled() {
            let phase = if self.phase == OtpPhase::Checking {
                OtpPhase::Editing
            } else {
                self.phase
            };
            self.clear_to(phase, enabled)?;
        }
        Ok(())
    }

    /// <summary>先原子替換槽位及權限，成功後才切換階段。</summary>
    fn clear_to(&mut self, phase: OtpPhase, enabled: bool) -> Result<(), EditError> {
        let mut empty = *self.slots();
        empty.clear();
        self.model.replace_enabled(empty, enabled)?;
        self.batch = None;
        self.phase = phase;
        Ok(())
    }
}

/// <summary>共用的分格排版。每格最大 40 × 46 點，保留焦點環，窄窗以整格換行。</summary>
#[derive(Clone, Copy, Debug)]
pub struct OtpLayout {
    count: usize,
    columns: usize,
    cell: f32,
    inset: f32,
}

impl OtpLayout {
    /// <summary>用實際可用寬度算出可容納的欄數，避免不同宿主分別四捨五入後命中錯位。</summary>
    pub fn new(count: u8, available: f32) -> Self {
        let count = usize::from(count);
        let available = available.max(0.);
        let columns = ((available as usize).saturating_add(2) / 36)
            .min(count)
            .max(1);
        let cell = ((available + 2.) / columns as f32 - 8.).clamp(0., 40.);
        Self {
            count,
            columns,
            cell,
            inset: (available * 0.5).min(3.),
        }
    }

    /// <summary>外框包含四周各三點的焦點環。</summary>
    pub fn size(self) -> (f32, f32) {
        if self.count == 0 {
            return (0., 0.);
        }
        (
            self.cell * self.columns as f32 + 8. * (self.columns - 1) as f32 + self.inset * 2.,
            self.count.div_ceil(self.columns) as f32 * 54. - 2.,
        )
    }

    /// <summary>依順序回傳左上角與大小。繪製及指標命中使用同一個矩形。</summary>
    pub fn cell(self, index: usize) -> Option<(f32, f32, f32, f32)> {
        if index >= self.count {
            return None;
        }
        Some((
            self.inset + (index % self.columns) as f32 * (self.cell + 8.),
            3. + (index / self.columns) as f32 * 54.,
            self.cell,
            46.,
        ))
    }

    /// <summary>不讓點在兩格之間或最後一行空白處的指標改寫輸入位置。</summary>
    pub fn hit(self, x: f32, y: f32) -> Option<usize> {
        (0..self.count).find(|&i| {
            self.cell(i).is_some_and(|(left, top, w, h)| {
                x >= left && x < left + w && y >= top && y < top + h
            })
        })
    }
}
