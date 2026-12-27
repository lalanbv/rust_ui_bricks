//! 受控選擇元件。每個宿主只發出目標值，正式值由應用接納後在下一次投影更新。
#[cfg(feature = "checkbox")]
use crate::CheckboxSpec;
#[cfg(feature = "radio_group")]
use crate::RadioGroupSpec;
#[cfg(feature = "switch")]
use crate::SwitchSpec;
#[cfg(feature = "radio_group")]
use bricks_tokens::BricksError;
use bricks_tokens::MountId;

/// <summary>單選項必須同時保留群組及選項掛載，防止不同群組的同名選項相互取消。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceKind {
    Switch,
    Checkbox,
    Radio { group: MountId, index: usize },
}

/// <summary>部分選取是列表彙整的顯示狀態，使用者啟動時請求全選。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    Off,
    On,
    Mixed,
}

/// <summary>一次選擇的來源與目標值，用以拒絕被重複交付的切換。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChoiceChange {
    pub mount: MountId,
    pub kind: ChoiceKind,
    pub before: Checked,
    pub desired: bool,
}

/// <summary>各宿主可直接借用的選擇控制項，不持有編輯器或回呼。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChoiceSpec<'a> {
    pub mount: MountId,
    pub label: &'a str,
    pub kind: ChoiceKind,
    pub state: Checked,
    pub disabled: bool,
}

#[cfg(feature = "switch")]
impl<'a> From<SwitchSpec<'a>> for ChoiceSpec<'a> {
    /// <summary>開關只接受兩種布林狀態。</summary>
    fn from(spec: SwitchSpec<'a>) -> Self {
        Self {
            mount: spec.mount,
            label: spec.label,
            kind: ChoiceKind::Switch,
            state: if spec.checked {
                Checked::On
            } else {
                Checked::Off
            },
            disabled: !spec.operable(),
        }
    }
}

#[cfg(feature = "filter_chip")]
impl<'a> crate::FilterChipSpec<'a> {
    /// <summary>篩選可複選，每個條件獨立切換，沿用核取的變更票。停用由容器決定。</summary>
    pub fn choice(self, disabled: bool) -> ChoiceSpec<'a> {
        ChoiceSpec {
            mount: self.mount,
            label: self.label,
            kind: ChoiceKind::Checkbox,
            state: if self.pressed {
                Checked::On
            } else {
                Checked::Off
            },
            disabled,
        }
    }
}

#[cfg(feature = "checkbox")]
impl<'a> From<CheckboxSpec<'a>> for ChoiceSpec<'a> {
    /// <summary>部分選取優先於既有布林值，確保不同原生控制項對下一次點擊的解讀一致。</summary>
    fn from(spec: CheckboxSpec<'a>) -> Self {
        Self {
            mount: spec.mount,
            label: spec.label,
            kind: ChoiceKind::Checkbox,
            state: if spec.indeterminate {
                Checked::Mixed
            } else if spec.checked {
                Checked::On
            } else {
                Checked::Off
            },
            disabled: !spec.operable(),
        }
    }
}

#[cfg(feature = "radio_group")]
impl<'a> RadioGroupSpec<'a> {
    /// <summary>將單一群組投影成可定址的單選項。無效索引不會降為第一項。</summary>
    pub fn option(
        self,
        index: usize,
        mount: MountId,
        disabled: bool,
    ) -> Result<ChoiceSpec<'a>, BricksError> {
        if !self.mount.is_valid() || !mount.is_valid() || self.selected_index >= self.options.len()
        {
            return Err(BricksError::invalid("radio.group"));
        }
        let label = self
            .options
            .get(index)
            .ok_or_else(|| BricksError::invalid("radio.index"))?;
        Ok(ChoiceSpec {
            mount,
            label,
            kind: ChoiceKind::Radio {
                group: self.mount,
                index,
            },
            state: if self.selected_index == index {
                Checked::On
            } else {
                Checked::Off
            },
            disabled,
        })
    }
}

impl ChoiceSpec<'_> {
    /// <summary>供宿主建立初始值。混合狀態的原生核取方塊同時要設定不確定標記。</summary>
    pub const fn checked(self) -> bool {
        matches!(self.state, Checked::On)
    }

    /// <summary>停用、已選的單選項、無效掛載及不支援的混合值都不產生變更。</summary>
    pub fn activate(self) -> Option<ChoiceChange> {
        if self.disabled
            || !self.mount.is_valid()
            || (self.state == Checked::Mixed && self.kind != ChoiceKind::Checkbox)
            || matches!(self.kind, ChoiceKind::Radio {group,..} if !group.is_valid() || self.checked())
        {
            return None;
        }
        Some(ChoiceChange {
            mount: self.mount,
            kind: self.kind,
            before: self.state,
            desired: !self.checked(),
        })
    }

    /// <summary>交付前以當前畫面再核對。只接收尚未生效、仍有資格的選擇。</summary>
    pub fn accepts(self, change: ChoiceChange) -> bool {
        self.activate() == Some(change)
    }
}
