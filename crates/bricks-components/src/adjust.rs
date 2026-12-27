//! 分段控制器和整數步進器。宿主只提供事件、時鐘和繪圖，交付及命中使用相同座標。
#[cfg(feature = "segmented_control")]
use crate::SegmentedControlSpec;
use crate::{Control, EditError, EditStamp};
#[cfg(feature = "number_stepper")]
use crate::{NumberStep, NumberStepperSpec};
use bricks_tokens::{BricksError, Color, MountId, palette::SemanticPalette};

/// <summary>水平鍵表示實體方向，增減和上下鍵表示邏輯順序。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdjustAction {
    Left,
    Right,
    Next,
    Previous,
    First,
    Last,
    Select(usize),
}

/// <summary>操作產生時保留來源與順序，應用以原順序回填。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adjustment {
    source: EditStamp,
    serial: u32,
    before: i32,
    after: i32,
    number: bool,
}

#[derive(Debug)]
struct Model {
    value: Control<i32>,
    previous: Option<Adjustment>,
    rtl: bool,
}
impl Model {
    /// <summary>分開保存外觀方向與正式值，方向變更使先前的指標位置失效。</summary>
    fn new(mount: MountId, initial: i32) -> Result<Self, BricksError> {
        Ok(Self {
            value: Control::new(mount, initial)?,
            previous: None,
            rtl: false,
        })
    }
    /// <summary>同一輪可連續輸入。不同輪的第一筆必須精確符合目前版次。</summary>
    fn update(&mut self, c: Adjustment, number: bool) -> Result<(), EditError> {
        if self.value.stamp().mount() != c.source.mount() {
            return Err(EditError::ForeignMount);
        }
        if c.number != number {
            return Err(EditError::Invalid);
        }
        if !self.value.enabled() {
            return Err(EditError::Disabled);
        }
        let valid = if c.serial == 1 {
            self.value.stamp() == c.source
        } else {
            self.previous
                .is_some_and(|p| p.source == c.source && p.serial.checked_add(1) == Some(c.serial))
        };
        if !valid || c.before != *self.value.value() {
            return Err(EditError::Stale);
        }
        self.value.replace(c.after)?;
        self.previous = Some(c);
        Ok(())
    }
    /// <summary>初次繪製與重繪都由應用提供目前狀態，宿主無須保存另一份選項表。</summary>
    fn editor<'a>(&self, kind: Kind<'a>, label: &'a str) -> AdjustEditor<'a> {
        AdjustEditor {
            kind,
            label,
            enabled: self.value.enabled(),
            rtl: self.rtl,
            source: self.value.stamp(),
            serial: 0,
            previous: self.previous,
            value: *self.value.value(),
        }
    }
}

macro_rules! common {
    () => {
        /// <summary>停用和重新啟用都會撤銷未處理的事件。</summary>
        pub fn set_enabled(&mut self, enabled: bool) -> Result<(), EditError> {
            if self.model.value.enabled() != enabled {
                self.model.value.set_enabled(enabled)?;
                self.model.previous = None;
            }
            Ok(())
        }
        /// <summary>鏡射水平位置與左右鍵，保留選取索引與垂直方向。</summary>
        pub fn set_rtl(&mut self, rtl: bool) -> Result<(), EditError> {
            if self.model.rtl != rtl {
                self.model.value.invalidate()?;
                self.model.rtl = rtl;
                self.model.previous = None;
            }
            Ok(())
        }
        /// <summary>回填一筆變更。過期、重播、錯誤的掛載或失序都保留目前的值。</summary>
        pub fn update(&mut self, change: Adjustment) -> Result<(), EditError> {
            self.model.update(change, Self::NUMBER)
        }
    };
}

/// <summary>步進器把格點規則與畫面版次綁定。替換範圍時即使目前值相同也會撤銷舊訊息。</summary>
#[cfg(feature = "number_stepper")]
#[derive(Debug)]
pub struct NumberState<'a> {
    spec: NumberStepperSpec<'a>,
    model: Model,
}

#[cfg(feature = "number_stepper")]
impl<'a> NumberState<'a> {
    const NUMBER: bool = true;
    common!();
    /// <summary>最小接入入口。標題、目前值、範圍與步距會接受和完整規格相同的驗證。</summary>
    pub fn from_range(
        mount: MountId,
        label: &'a str,
        value: i32,
        range: core::ops::RangeInclusive<i32>,
        step: i32,
    ) -> Result<Self, BricksError> {
        Self::new(NumberStepperSpec {
            mount,
            label,
            value,
            min: *range.start(),
            max: *range.end(),
            step,
            disabled: false,
        })
    }
    /// <summary>允許以停用狀態建立，初值與兩端仍須落在同一組格點。</summary>
    pub fn new(spec: NumberStepperSpec<'a>) -> Result<Self, BricksError> {
        if !(NumberStepperSpec {
            disabled: false,
            ..spec
        })
        .operable()
        {
            return Err(BricksError::invalid("number.invalid_spec"));
        }
        let mut model = Model::new(spec.mount, spec.value)?;
        model
            .value
            .set_enabled(!spec.disabled)
            .map_err(|_| BricksError::invalid("number.initial"))?;
        Ok(Self { spec, model })
    }
    /// <summary>目前正式值。</summary>
    pub const fn value(&self) -> i32 {
        *self.model.value.value()
    }
    /// <summary>取得包含最新值及停用狀態的規格。</summary>
    pub fn spec(&self) -> NumberStepperSpec<'a> {
        NumberStepperSpec {
            value: self.value(),
            disabled: !self.model.value.enabled(),
            ..self.spec
        }
    }
    /// <summary>原子回填。既有掛載不得被悄悄替換。</summary>
    pub fn reset(&mut self, spec: NumberStepperSpec<'a>) -> Result<(), EditError> {
        if spec.mount != self.spec.mount {
            return Err(EditError::ForeignMount);
        }
        if !(NumberStepperSpec {
            disabled: false,
            ..spec
        })
        .operable()
        {
            return Err(EditError::Invalid);
        }
        self.model
            .value
            .replace_enabled(spec.value, !spec.disabled)?;
        self.spec = spec;
        self.model.previous = None;
        Ok(())
    }
    /// <summary>建立可交付多次按鍵的單輪編輯器。</summary>
    pub fn editor(&self) -> AdjustEditor<'a> {
        self.model
            .editor(Kind::Number(self.spec()), self.spec.label)
    }
}

/// <summary>借用文字和停用表，可在初始化後透過回填重排。正式值始終指向可用項目。</summary>
#[cfg(feature = "segmented_control")]
#[derive(Debug)]
pub struct SegmentState<'a> {
    spec: SegmentedControlSpec<'a>,
    disabled: &'a [bool],
    model: Model,
}

#[cfg(feature = "segmented_control")]
impl<'a> SegmentState<'a> {
    const NUMBER: bool = false;
    common!();
    /// <summary>停用表可留空，否則必須和選項一一對應。避免截斷用於交付的索引。</summary>
    fn valid(spec: SegmentedControlSpec<'_>, disabled: &[bool]) -> bool {
        spec.labels.len() <= i32::MAX as usize
            && spec.selected_index < spec.labels.len()
            && (disabled.is_empty()
                || disabled.len() == spec.labels.len() && !disabled[spec.selected_index])
            && spec.labels.iter().all(|s| !s.trim().is_empty())
    }
    /// <summary>建立填滿欄寬的分段欄，初始狀態下所有項目皆可用。</summary>
    pub fn from_labels(
        mount: MountId,
        labels: &'a [&'a str],
        selected_index: usize,
    ) -> Result<Self, BricksError> {
        Self::new(
            SegmentedControlSpec {
                mount,
                labels,
                selected_index,
                full_width: true,
            },
            &[],
        )
    }
    /// <summary>建立單一焦點群組。允許顯示名稱重複，命中以索引決定。</summary>
    pub fn new(spec: SegmentedControlSpec<'a>, disabled: &'a [bool]) -> Result<Self, BricksError> {
        if !Self::valid(spec, disabled) {
            return Err(BricksError::invalid("segments.invalid_spec"));
        }
        Ok(Self {
            spec,
            disabled,
            model: Model::new(spec.mount, spec.selected_index as i32)?,
        })
    }
    /// <summary>應用可以直接用正式索引切換資料。</summary>
    pub const fn selected(&self) -> usize {
        *self.model.value.value() as usize
    }
    /// <summary>當前規格的選取索引與正式值一致。</summary>
    pub fn spec(&self) -> SegmentedControlSpec<'a> {
        SegmentedControlSpec {
            selected_index: self.selected(),
            ..self.spec
        }
    }
    /// <summary>重新排序或替換停用條件時同步回填，不能重播舊索引。</summary>
    pub fn reset(
        &mut self,
        spec: SegmentedControlSpec<'a>,
        disabled: &'a [bool],
    ) -> Result<(), EditError> {
        if spec.mount != self.spec.mount {
            return Err(EditError::ForeignMount);
        }
        if !Self::valid(spec, disabled) {
            return Err(EditError::Invalid);
        }
        self.model.value.replace(spec.selected_index as i32)?;
        self.model.previous = None;
        self.spec = spec;
        self.disabled = disabled;
        Ok(())
    }
    /// <summary>群組名稱由宿主用於讀屏或版面說明。</summary>
    pub fn editor<'b>(&self, label: &'b str) -> AdjustEditor<'b>
    where
        'a: 'b,
    {
        self.model
            .editor(Kind::Segments(self.spec(), self.disabled), label)
    }
}

#[derive(Debug, Clone, Copy)]
enum Kind<'a> {
    #[cfg(feature = "segmented_control")]
    Segments(SegmentedControlSpec<'a>, &'a [bool]),
    #[cfg(feature = "number_stepper")]
    Number(NumberStepperSpec<'a>),
}

/// <summary>宿主同輪繪製使用輸入後的預覽。只有應用回填能更動正式值。</summary>
#[derive(Debug, Clone, Copy)]
pub struct AdjustEditor<'a> {
    kind: Kind<'a>,
    label: &'a str,
    source: EditStamp,
    previous: Option<Adjustment>,
    serial: u32,
    value: i32,
    enabled: bool,
    rtl: bool,
}
impl<'a> AdjustEditor<'a> {
    /// <summary>外觀和裝置切換時保留相同掛載。</summary>
    pub const fn stamp(&self) -> EditStamp {
        self.source
    }
    /// <summary>只有可用控制項才取得焦點。</summary>
    pub const fn enabled(&self) -> bool {
        self.enabled
    }
    /// <summary>可見的數字或選項索引。</summary>
    pub const fn value(&self) -> i32 {
        self.value
    }
    /// <summary>讀屏用名稱。</summary>
    pub const fn label(&self) -> &'a str {
        self.label
    }
    /// <summary>當前分段的完整標籤。</summary>
    pub fn selection(&self) -> Option<&'a str> {
        match self.kind {
            #[cfg(feature = "segmented_control")]
            Kind::Segments(s, _) => Some(s.labels[self.value as usize]),
            #[cfg(feature = "number_stepper")]
            Kind::Number(_) => None,
        }
    }
    /// <summary>將最小、最大和步距提供給無障礙樹。</summary>
    pub fn limits(&self) -> Option<(i32, i32, i32)> {
        match self.kind {
            #[cfg(feature = "segmented_control")]
            Kind::Segments(..) => None,
            #[cfg(feature = "number_stepper")]
            Kind::Number(s) => Some((s.min, s.max, s.step)),
        }
    }
    /// <summary>按下與長按都沿用既有步距規則，分段鍵盤導覽與固定容量引擎共用略過停用項的演算法。</summary>
    fn target(&self, action: AdjustAction) -> Option<i32> {
        use AdjustAction::*;
        if !self.enabled {
            return None;
        }
        let logical = match action {
            Left if self.rtl => Next,
            Right if self.rtl => Previous,
            Left => Previous,
            Right => Next,
            other => other,
        };
        match self.kind {
            #[cfg(feature = "number_stepper")]
            Kind::Number(mut s) => {
                s.value = self.value;
                let step = match logical {
                    First => NumberStep::Minimum,
                    Last => NumberStep::Maximum,
                    Next => NumberStep::Increment,
                    Previous => NumberStep::Decrement,
                    _ => return None,
                };
                s.change(step).map(|c| c.value)
            }
            #[cfg(feature = "segmented_control")]
            Kind::Segments(s, disabled) => {
                use bricks_behavior::{SegmentedKey as Key, segmented_target};
                let key = match logical {
                    First => Key::Home,
                    Last => Key::End,
                    Next => Key::Next,
                    Previous => Key::Prev,
                    Select(i)
                        if i < s.labels.len() && !disabled.get(i).copied().unwrap_or(false) =>
                    {
                        return Some(i as i32);
                    }
                    _ => return None,
                };
                segmented_target(s.labels.len(), self.value as usize, false, key, disabled)
                    .map(|v| v as i32)
            }
        }
    }
    /// <summary>同一輪內的後續操作在上一個有效值上計算，碰到邊界不發送事件。</summary>
    pub fn act(&mut self, action: AdjustAction) -> Option<Adjustment> {
        let after = self.target(action)?;
        if after == self.value {
            return None;
        }
        self.serial = self.serial.checked_add(1)?;
        let change = Adjustment {
            source: self.source,
            serial: self.serial,
            before: self.value,
            after,
            number: self.limits().is_some(),
        };
        self.value = after;
        self.previous = Some(change);
        Some(change)
    }
}

/// <summary>按下時綁定來源。長按只接受上一筆數字調整確實回填之後的續按。</summary>
#[derive(Clone, Copy, Debug)]
pub struct AdjustHold {
    action: AdjustAction,
    source: EditStamp,
    serial: u32,
    repeated: Option<Adjustment>,
    deadline: u64,
}
impl AdjustHold {
    /// <summary>短按等待放開，長按首次等待 420 毫秒，分段選取不自動連發。</summary>
    pub fn new(editor: &AdjustEditor<'_>, action: AdjustAction, now_ms: u64) -> Option<Self> {
        editor.target(action)?;
        Some(Self {
            action,
            source: editor.source,
            serial: editor.serial,
            repeated: None,
            deadline: now_ms.saturating_add(420),
        })
    }
    /// <summary>滑出、失焦和重新綁定資料會取消按下。只有上一筆交付仍是最後一步時才可連發。</summary>
    pub fn current(&self, editor: &AdjustEditor<'_>, hover: Option<AdjustAction>) -> bool {
        editor.enabled
            && Some(self.action) == hover
            && match self.repeated {
                None => self.source == editor.source && self.serial == editor.serial,
                Some(c) => editor.previous == Some(c),
            }
    }
    /// <summary>傳回距下次連發的毫秒數。到達邊界後不再要求宿主重繪。</summary>
    pub fn wait(&self, editor: &AdjustEditor<'_>, now_ms: u64) -> Option<u64> {
        if editor.limits().is_none() || !self.current(editor, Some(self.action)) {
            return None;
        }
        editor.target(self.action)?;
        Some(self.deadline.saturating_sub(now_ms))
    }
    /// <summary>每次時鐘事件至多產生一次調整，避免視窗恢復時補送積壓的連發。</summary>
    pub fn tick(
        &mut self,
        editor: &mut AdjustEditor<'_>,
        hover: Option<AdjustAction>,
        now_ms: u64,
    ) -> Option<Adjustment> {
        if !self.current(editor, hover) || self.wait(editor, now_ms) != Some(0) {
            return None;
        }
        let c = editor.act(self.action)?;
        self.repeated = Some(c);
        self.deadline = now_ms.saturating_add(85);
        Some(c)
    }
    /// <summary>已連發就不補送短按。指標放開必須仍在同一個按鈕。</summary>
    pub fn release(
        self,
        editor: &mut AdjustEditor<'_>,
        hover: Option<AdjustAction>,
    ) -> Option<Adjustment> {
        if self.repeated.is_some() || !self.current(editor, hover) {
            return None;
        }
        editor.act(self.action)
    }
}

/// <summary>控制項內的一個繪製區塊。位置以邏輯點表示，文字僅借用到本次繪製結束。</summary>
#[derive(Clone, Copy, Debug)]
pub struct AdjustTile<'a> {
    pub bounds: (i32, i32, i32, i32),
    pub text: &'a str,
    pub size: f32,
    pub ink: Color,
    pub align: core::fmt::Alignment,
    pub fill: Option<Color>,
    pub radius: u8,
    pub ring: Option<Color>,
    pub elevated: bool,
}
/// <summary>受限於宿主寬度時，先換行再依剩餘空間縮字。非拉丁文字預留完整字寬。</summary>
fn units(label: &str) -> i32 {
    label.chars().fold(0i32, |w, c| {
        w.saturating_add(if c.is_ascii() { 8 } else { 14 })
    })
}

/// <summary>以字元邊界借用原字串，不切斷 UTF-8。排版時只計行數，繪製時用相同規則再次走訪。</summary>
fn lines<'a>(label: &'a str, width: i32, mut emit: impl FnMut(&'a str, i32)) -> i32 {
    let (mut line, mut start, mut used) = (0i32, 0, 0i32);
    for (index, c) in label.char_indices() {
        let size = if c.is_ascii() { 8 } else { 14 };
        if index > start && used.saturating_add(size) > width.max(1) {
            emit(&label[start..index], line);
            line = line.saturating_add(1);
            start = index;
            used = 0;
        }
        used = used.saturating_add(size);
    }
    emit(&label[start..], line);
    line.saturating_add(1)
}
/// <summary>每增加一行保留十八點，第一行保留分段按鈕所需的完整命中高度。</summary>
fn extra(label: &str, width: i32) -> i32 {
    (lines(label, width, |_, _| {}) - 1).saturating_mul(18)
}
#[derive(Clone, Copy)]
struct Part<'a> {
    bounds: (i32, i32, i32, i32),
    text: &'a str,
    action: Option<AdjustAction>,
    size: f32,
    selected: bool,
    background: bool,
}
impl AdjustEditor<'_> {
    /// <summary>自然寬度由每個選項中最長者決定，數值區為上下界預留空間避免跳動。</summary>
    fn size(&self) -> (i32, i32) {
        match self.kind {
            #[cfg(feature = "segmented_control")]
            Kind::Segments(spec, _) => {
                let w = spec
                    .labels
                    .iter()
                    .map(|s| units(s))
                    .max()
                    .unwrap_or(0)
                    .saturating_add(22)
                    .max(64);
                (
                    w,
                    w.saturating_mul(spec.labels.len() as i32).saturating_add(4),
                )
            }
            #[cfg(feature = "number_stepper")]
            Kind::Number(spec) => {
                let digits = |n: i32| {
                    n.unsigned_abs().checked_ilog10().unwrap_or(0) as i32 + 1 + i32::from(n < 0)
                };
                let controls = (74 + digits(spec.min).max(digits(spec.max)) * 10).max(112);
                (
                    controls,
                    controls
                        .saturating_add(12)
                        .saturating_add(units(self.label)),
                )
            }
        }
    }
    /// <summary>寬度足夠時遵循規格的滿欄或內容寬度，窄欄改成直排以維持操作區。</summary>
    pub fn dimensions(&self, available: i32) -> (i32, i32) {
        let w = available.clamp(0, 1_000_000);
        let (_, natural) = self.size();
        match self.kind {
            #[cfg(feature = "segmented_control")]
            Kind::Segments(s, _) => {
                let height = if w < natural {
                    s.labels.iter().fold(4i32, |h, label| {
                        h.saturating_add(36).saturating_add(extra(label, w - 16))
                    })
                } else {
                    40
                };
                (if s.full_width { w } else { w.min(natural) }, height)
            }
            #[cfg(feature = "number_stepper")]
            Kind::Number(_) => (
                w,
                if w < natural {
                    64i32.saturating_add(extra(self.label, w - 10))
                } else {
                    36
                },
            ),
        }
    }
    /// <summary>共用繪製和點擊的半開區間，餘數分配給相鄰欄，避免某些寬度下最後一欄超出。</summary>
    fn parts(&self, width: i32, mut emit: impl FnMut(Part<'_>)) {
        use AdjustAction::*;
        let (w, h) = self.dimensions(width);
        if w < 6 {
            return;
        }
        match self.kind {
            #[cfg(feature = "segmented_control")]
            Kind::Segments(spec, _) => {
                emit(Part {
                    bounds: (0, 0, w, h),
                    text: "",
                    action: None,
                    size: 0.,
                    selected: false,
                    background: true,
                });
                let vertical = h > 40;
                let n = spec.labels.len();
                let mut top = 3i32;
                for (i, text) in spec.labels.iter().enumerate() {
                    let slot = if self.rtl && !vertical { n - 1 - i } else { i };
                    let edge = |j: usize| (((w - 4) as i64 * j as i64) / n as i64) as i32;
                    let bounds = if vertical {
                        let height = 34i32.saturating_add(extra(text, w - 16));
                        let b = (3, top, w - 6, height);
                        top = top.saturating_add(height).saturating_add(2);
                        b
                    } else {
                        (3 + edge(slot), 3, edge(slot + 1) - edge(slot) - 3, 34)
                    };
                    emit(Part {
                        bounds,
                        text,
                        action: Some(Select(i)),
                        size: 12.8,
                        selected: self.value == i as i32,
                        background: false,
                    });
                }
            }
            #[cfg(feature = "number_stepper")]
            Kind::Number(_) => {
                let controls = self.size().0.min(w);
                let x = if self.rtl { 0 } else { w - controls };
                let y = h - 33;
                emit(Part {
                    bounds: if h > 36 {
                        (0, 0, w, h - 39)
                    } else {
                        (
                            if self.rtl { controls + 8 } else { 0 },
                            0,
                            w - controls - 8,
                            36,
                        )
                    },
                    text: self.label,
                    action: None,
                    size: 13.,
                    selected: false,
                    background: false,
                });
                let b = 30.min(controls / 3);
                for (action, text, right) in [(Previous, "−", false), (Next, "+", true)] {
                    let left = if self.rtl != right {
                        x + controls - b
                    } else {
                        x
                    };
                    emit(Part {
                        bounds: (left, y, b, 30),
                        text,
                        action: Some(action),
                        size: 17.,
                        selected: false,
                        background: false,
                    });
                }
                // 最小整數也可完整顯示，最多需要十個數字和一個負號。
                let mut digits = [0u8; 11];
                let mut start = digits.len();
                let mut value = self.value.unsigned_abs();
                loop {
                    start -= 1;
                    digits[start] = b'0' + (value % 10) as u8;
                    value /= 10;
                    if value == 0 {
                        break;
                    }
                }
                if self.value < 0 {
                    start -= 1;
                    digits[start] = b'-';
                }
                emit(Part {
                    bounds: (x + b, y, controls - 2 * b, 30),
                    text: core::str::from_utf8(&digits[start..]).unwrap_or(""),
                    action: None,
                    size: 15.,
                    selected: true,
                    background: false,
                });
            }
        }
    }
    /// <summary>無效位置、停用項與已到達的數值端點不接收點按。</summary>
    pub fn hit(&self, width: i32, pos: (f32, f32)) -> Option<AdjustAction> {
        let mut found = None;
        self.parts(width, |part| {
            let (x, y, w, h) = part.bounds;
            if (x as f32..(x + w) as f32).contains(&pos.0)
                && (y as f32..y.saturating_add(h) as f32).contains(&pos.1)
            {
                found = part.action.filter(|a| self.target(*a).is_some());
            }
        });
        found
    }
    /// <summary>兩個原生宿主使用同一組選取、懸停、停用和鍵盤焦點顏色。</summary>
    pub fn tiles(
        &self,
        width: i32,
        pal: &SemanticPalette,
        focused: bool,
        hover: Option<AdjustAction>,
        mut paint: impl FnMut(AdjustTile<'_>),
    ) {
        let number = self.limits().is_some();
        self.parts(width, |p| {
            let disabled = !self.enabled || p.action.is_some_and(|a| self.target(a).is_none());
            let hot = !disabled && p.action.is_some() && p.action == hover;
            let elevated = !number && p.selected;
            // 深色與半透明卡片的表面容易和底色混在一起。選中項沿用品牌選取底色，焦點另有外框。
            let fill = if elevated {
                Some(pal.chosen)
            } else if hot {
                Some(if number { pal.chosen } else { pal.surface })
            } else if p.background || number && p.action.is_some() {
                Some(pal.neutral)
            } else {
                None
            };
            let ink = if elevated && self.enabled {
                pal.marked
            } else if disabled {
                pal.edge
            } else if hot {
                pal.accent
            } else if number || p.selected {
                pal.text
            } else {
                pal.sub
            };
            let space = (p.bounds.2 - 4).max(1) as f32;
            let size = p
                .size
                .min((space * 14. / units(p.text).max(1) as f32).max(9.));
            let label = number && !p.selected && p.action.is_none();
            let align = if !label {
                core::fmt::Alignment::Center
            } else if self.rtl {
                core::fmt::Alignment::Right
            } else {
                core::fmt::Alignment::Left
            };
            let tile = AdjustTile {
                align,
                bounds: p.bounds,
                text: p.text,
                size,
                ink,
                fill,
                radius: if p.background { 12 } else { 9 },
                ring: (self.enabled && focused && p.selected).then_some(pal.accent),
                elevated,
            };
            let (x, y, w, h) = p.bounds;
            if (label && h > 36) || (!number && h > 34 && !p.background) {
                // 多行文字只畫一次選取底和焦點框，每行文字仍共用整顆按鈕的命中區。
                paint(AdjustTile { text: "", ..tile });
                let padding = if label { 3 } else { 8 };
                lines(p.text, w - 10, |text, index| {
                    paint(AdjustTile {
                        bounds: (
                            x,
                            y.saturating_add(padding)
                                .saturating_add(index.saturating_mul(18)),
                            w,
                            18,
                        ),
                        size: p.size,
                        text,
                        fill: None,
                        ring: None,
                        elevated: false,
                        ..tile
                    });
                });
            } else {
                paint(tile);
            }
        });
    }
}
