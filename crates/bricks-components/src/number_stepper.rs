//! 受控整數步進器。按鍵與指標只產生意圖，宿主回填時不重送操作。
use crate::NumberStepperSpec;
use bricks_tokens::MountId;

/// <summary>操作方向、範圍端點與明確輸入值。輸入越界或不在格點時拒收。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberStep {
    Decrement,
    Increment,
    Minimum,
    Maximum,
    Set(i32),
}

/// <summary>來源、先前值及目標值。若同一掛載可重用，應用還要核對當時的視窗及投影版次。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberChange {
    pub mount: MountId,
    pub before: i32,
    pub value: i32,
}

impl NumberStepperSpec<'_> {
    /// <summary>格點從最小值起算，最大值必須可達。以較寬的整數避免跨負數邊界時溢位。</summary>
    fn on_grid(&self, value: i32) -> bool {
        self.step > 0
            && (self.min..=self.max).contains(&value)
            && (i64::from(value) - i64::from(self.min)) % i64::from(self.step) == 0
    }

    /// <summary>所有宿主共用的有效性檢查，無效範圍一律不可操作。</summary>
    pub fn operable(self) -> bool {
        !self.disabled
            && self.mount.is_valid()
            && !self.label.trim().is_empty()
            && self.min < self.max
            && self.on_grid(self.max)
            && self.on_grid(self.value)
    }

    /// <summary>上下鍵與增減按鈕共用步距。邊界、同值和畸形規格均不會產生變更。</summary>
    pub fn change(self, step: NumberStep) -> Option<NumberChange> {
        if !self.operable() {
            return None;
        }
        let value = match step {
            NumberStep::Decrement => self.value.checked_sub(self.step)?,
            NumberStep::Increment => self.value.checked_add(self.step)?,
            NumberStep::Minimum => self.min,
            NumberStep::Maximum => self.max,
            NumberStep::Set(value) => value,
        };
        (value != self.value && self.on_grid(value)).then_some(NumberChange {
            mount: self.mount,
            before: self.value,
            value,
        })
    }

    /// <summary>按當前正式值及範圍重驗，停用後的延遲操作與錯誤來源均不接收。</summary>
    pub fn accepts(self, change: NumberChange) -> bool {
        self.change(NumberStep::Set(change.value)) == Some(change)
    }
}
