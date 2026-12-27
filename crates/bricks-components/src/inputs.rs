//! 跨宿主的表單輸入規則。資料由應用持有，宿主負責將操作轉成候選值。
#[cfg(feature = "textarea")]
impl crate::TextareaSpec<'_> {
    /// <summary>零列沒有可編輯區域，無效的欄位或掛載不能接收變更。</summary>
    pub fn editable(self) -> bool {
        self.rows > 0
            && self.mount.is_valid()
            && self.field.is_valid()
            && !self.label.trim_start().is_empty()
            && !self.disabled
    }

    /// <summary>允許換行，整筆檢查 Unicode 純量上限。超限時保留原草稿供使用者修改。</summary>
    pub fn accepts_text(self, candidate: &str) -> bool {
        self.editable()
            && candidate != self.value
            && !candidate.contains('\0')
            && self
                .max_chars
                .is_none_or(|max| candidate.chars().nth(max).is_none())
    }
}

/// <summary>敏感草稿及宿主訊息。包裝不複製內容，格式化時不輸出原文或長度。</summary>
#[cfg(feature = "password")]
#[derive(Clone, Default, PartialEq, Eq)]
pub struct PasswordText<T>(T);

#[cfg(feature = "password")]
impl<T> PasswordText<T> {
    /// <summary>接收應用持有的文字。遮蔽診斷輸出不會清除底層記憶體。</summary>
    pub fn new(text: T) -> Self {
        Self(text)
    }

    /// <summary>在交付或提交邊界顯式借用原文。</summary>
    pub fn expose(&self) -> &T {
        &self.0
    }

    /// <summary>讓宿主編輯既有緩衝區，不額外建立副本。</summary>
    pub fn expose_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

#[cfg(feature = "password")]
impl<T> core::fmt::Debug for PasswordText<T> {
    /// <summary>應用即使對整個訊息列舉使用衍生除錯格式，也不會印出草稿。</summary>
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("PasswordText(..)")
    }
}

#[cfg(feature = "password")]
impl core::fmt::Debug for crate::PasswordSpec<'_> {
    /// <summary>僅保留定位所需的識別與旗標，顯示模式也不記錄內容。</summary>
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PasswordSpec")
            .field("mount", &self.mount)
            .field("field", &self.field)
            .field("revealed", &self.revealed)
            .field("disabled", &self.disabled)
            .finish_non_exhaustive()
    }
}

#[cfg(feature = "password")]
impl crate::PasswordSpec<'_> {
    /// <summary>只接受來自有效掛載及可編輯欄位的輸入。</summary>
    pub fn editable(self) -> bool {
        self.mount.is_valid()
            && self.field.is_valid()
            && !self.label.trim_start().is_empty()
            && !self.disabled
    }

    /// <summary>視窗失焦或停用立即撤銷顯示。重新取得焦點不會自動重新顯示。</summary>
    pub fn protect(&mut self, window_focused: bool) {
        self.revealed &= window_focused && self.editable();
    }

    /// <summary>拒絕換行及空字元，不自動裁切空白或正規化原文。其他規則由應用決定。</summary>
    pub fn accepts_text(self, candidate: &str) -> bool {
        self.editable() && candidate != self.value && !candidate.contains(['\r', '\n', '\0'])
    }
}

#[cfg(feature = "checkbox")]
impl<'a> crate::CheckboxSpec<'a> {
    /// <summary>部分選取與選取採互斥表示，原有雙旗標輸入仍可讀取。</summary>
    pub const fn new(mount: crate::tokens::MountId, label: &'a str, state: crate::Checked) -> Self {
        Self {
            mount,
            label,
            checked: matches!(state, crate::Checked::On),
            indeterminate: matches!(state, crate::Checked::Mixed),
            disabled: false,
        }
    }

    /// <summary>無可讀標籤時不能互動。用同一判準控制樣式和事件。</summary>
    pub fn operable(self) -> bool {
        !self.disabled && self.mount.is_valid() && !self.label.trim_start().is_empty()
    }

    /// <summary>混合狀態啟動後轉為全選，成功時清除部分選取標記。</summary>
    pub fn apply(&mut self, change: crate::ChoiceChange) -> bool {
        if !crate::ChoiceSpec::from(*self).accepts(change) {
            return false;
        }
        self.checked = change.desired;
        self.indeterminate = false;
        true
    }
}

#[cfg(feature = "radio_group")]
impl crate::RadioGroupSpec<'_> {
    /// <summary>群組必須有可讀標題與合法選項。重新排序時由應用撤銷先前索引。</summary>
    pub fn operable(self) -> bool {
        self.mount.is_valid()
            && !self.legend.trim_start().is_empty()
            && self.selected_index < self.options.len()
            && self
                .options
                .iter()
                .all(|label| !label.trim_start().is_empty())
    }

    /// <summary>同一項目重選無變更，越界不得折回第一項。</summary>
    pub fn accepts_index(self, index: usize) -> bool {
        self.operable() && index < self.options.len() && self.selected_index != index
    }
}

#[cfg(feature = "slider")]
impl crate::SliderSpec<'_> {
    /// <summary>限制不合法時不建立宿主滑桿。尾段不足一整步時仍允許選到上界。</summary>
    pub fn operable(self) -> bool {
        self.min < self.max
            && self.step > 0
            && !self.label.trim_start().is_empty()
            && self.snap(self.value) == self.value
    }

    /// <summary>以格點序號驅動宿主。最後一段不足一步也佔一格，方向鍵可逐格到達兩端。</summary>
    pub fn ticks(self) -> Option<(u32, u32)> {
        if !self.operable() {
            return None;
        }
        let index = |n: i32| (n.abs_diff(self.min)).div_ceil(self.step as u32);
        Some((index(self.value), index(self.max)))
    }

    /// <summary>完整有號範圍最多有 u32::MAX 個間隔。較寬整數可容納乘積及末段偏移。</summary>
    pub fn value_at(self, tick: u32) -> Option<i32> {
        let (_, end) = self.ticks()?;
        if tick > end {
            return None;
        }
        let value = i64::from(self.min) + i64::from(tick) * i64::from(self.step);
        Some(value.min(i64::from(self.max)) as i32)
    }

    /// <summary>拖動與鍵盤共用整數格點，乘減運算在核心以較寬型別執行。</summary>
    pub fn snap(self, raw: i32) -> i32 {
        crate::behavior::snap_slider_value(self.min, self.max, self.step, raw)
    }

    /// <summary>只接納格點上已經正規化的候選值，避免接收端自動修正過期輸入。</summary>
    pub fn accepts_value(self, value: i32) -> bool {
        self.operable() && value != self.value && self.snap(value) == value
    }
}

#[cfg(feature = "text_field")]
impl crate::TextFieldSpec<'_> {
    /// <summary>組字由原生編輯器保留，正式值須通過標識與編輯權限檢查。</summary>
    pub fn editable(self) -> bool {
        self.mount.is_valid()
            && self.field.is_valid()
            && !self.label.trim_start().is_empty()
            && !self.disabled
            && !self.readonly
    }

    /// <summary>單行欄位整筆驗證。字數按 Unicode 純量值計算，不在 UTF-8 位元組中間截斷。</summary>
    pub fn accepts_text(self, candidate: &str) -> bool {
        self.editable()
            && candidate != self.value
            && !candidate.contains(['\r', '\n', '\0'])
            && self
                .max_chars
                .is_none_or(|n| candidate.chars().nth(n).is_none())
    }
}

/// <summary>明確指定選取索引，避免同名項目被錯配。候選清單由呼叫端借出。</summary>
#[cfg(feature = "select")]
#[derive(Clone, Copy, Debug)]
pub struct SelectOptions<'a> {
    pub(crate) spec: crate::SelectSpec<'a>,
    pub(crate) labels: &'a [&'a str],
    pub(crate) selected: Option<usize>,
}

#[cfg(feature = "select")]
impl<'a> crate::SelectSpec<'a> {
    /// <summary>先核對摘要與索引。空清單只顯示提示，無效索引不能回退到第一項。</summary>
    pub fn bind(
        self,
        labels: &'a [&'a str],
        selected: Option<usize>,
    ) -> Result<SelectOptions<'a>, crate::tokens::BricksError> {
        let expected = match selected {
            Some(i) => Some(
                *labels
                    .get(i)
                    .ok_or_else(|| crate::tokens::BricksError::invalid("select.index"))?,
            ),
            None => None,
        };
        if !self.mount.is_valid()
            || self.label.trim_start().is_empty()
            || self.selected_label != expected
            || labels.iter().any(|label| label.trim_start().is_empty())
        {
            return Err(crate::tokens::BricksError::invalid("select.options"));
        }
        Ok(SelectOptions {
            spec: self,
            labels,
            selected,
        })
    }
}

#[cfg(feature = "select")]
impl<'a> SelectOptions<'a> {
    /// <summary>取得已核對的欄位規格。</summary>
    pub const fn spec(self) -> crate::SelectSpec<'a> {
        self.spec
    }
    /// <summary>選項順序即本版次的索引順序。</summary>
    pub const fn labels(self) -> &'a [&'a str] {
        self.labels
    }
    /// <summary>未選取時保留空值。</summary>
    pub const fn selected(self) -> Option<usize> {
        self.selected
    }
    /// <summary>空清單和停用清單皆不可開啟。</summary>
    pub fn operable(self) -> bool {
        !self.spec.disabled && !self.labels.is_empty()
    }
    /// <summary>重選與越界都不改變現值。</summary>
    pub fn accepts_index(self, index: usize) -> bool {
        self.operable() && index < self.labels.len() && Some(index) != self.selected
    }
}
