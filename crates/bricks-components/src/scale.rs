//! 雙端滑桿和評分的原生控制項協定。指標移動只產生預覽，放開才交付一次。
use crate::{
    Control, EditError, EditStamp,
    tokens::{BricksError, MountId},
};
#[cfg(feature = "range_slider")]
use crate::{
    RangeSliderSpec,
    behavior::{RangeSliderEngine, RangeThumb},
};
#[cfg(feature = "rate")]
use crate::{RateSpec, behavior::RateEngine};

/// <summary>只保存本輪值，不保存宿主座標、繪圖物件或字串。</summary>
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ScaleValue {
    #[cfg(feature = "range_slider")]
    Range(RangeSliderEngine),
    #[cfg(feature = "rate")]
    Stars(RateEngine),
}
/// <summary>區分實體水平方向和固定的數值增減方向。</summary>
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ScaleKey {
    Left,
    Right,
    Increase,
    Decrease,
    Home,
    End,
}
/// <summary>雙滑塊各自可取得焦點，評分只使用第一個焦點。</summary>
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum ScaleHandle {
    #[default]
    First,
    Last,
}

/// <summary>應用建立一次，宿主只取得不含借用的編輯快照。</summary>
#[derive(Debug)]
pub struct ScaleField<'a, T> {
    label: &'a str,
    state: Control<T>,
}
#[cfg(feature = "range_slider")]
pub type RangeState<'a> = ScaleField<'a, RangeSliderEngine>;
#[cfg(feature = "rate")]
pub type RatingState<'a> = ScaleField<'a, RateEngine>;

impl<'a, T: Copy> ScaleField<'a, T> {
    /// <summary>已有數值引擎時沿用它的格點、方向與權限。</summary>
    pub fn from_engine(mount: MountId, label: &'a str, value: T) -> Result<Self, BricksError> {
        Ok(Self {
            label,
            state: Control::new(mount, value)?,
        })
    }
    /// <summary>讀取應用提供的無障礙名稱。</summary>
    pub fn label(&self) -> &'a str {
        self.label
    }
    /// <summary>只回傳正式資料，未放開的拖曳不會改寫此值。</summary>
    pub fn value(&self) -> T {
        *self.state.value()
    }
    /// <summary>外部資料或唯讀權限改變時，即使值相同也要使舊的手勢失效。</summary>
    pub fn reset(&mut self, value: T) -> Result<(), EditError> {
        self.state.replace(value)
    }
    /// <summary>停用後再開啟不接受先前的按鍵或點選。</summary>
    pub fn set_enabled(&mut self, enabled: bool) -> Result<(), EditError> {
        self.state.set_enabled(enabled)
    }
}

#[cfg(feature = "range_slider")]
impl<'a> RangeState<'a> {
    /// <summary>同一份規格決定初值、格點及停用狀態，額外指定兩端的最小間距。</summary>
    pub fn new(spec: RangeSliderSpec<'a>, min_gap: i32) -> Result<Self, BricksError> {
        let value =
            RangeSliderEngine::new(spec.min, spec.max, spec.step, min_gap, spec.start, spec.end)?;
        let mut field = Self::from_engine(spec.mount, spec.label, value)?;
        if spec.disabled {
            field
                .set_enabled(false)
                .map_err(|_| BricksError::invalid("range_slider.disabled"))?;
        }
        Ok(field)
    }
    /// <summary>已確認的兩個端點。</summary>
    pub fn range(&self) -> (i32, i32) {
        self.value().range()
    }
}
#[cfg(feature = "rate")]
impl<'a> RatingState<'a> {
    /// <summary>初始零代表尚未評分。重按相同星數是否清除由應用決定。</summary>
    pub fn new(spec: RateSpec<'a>, allow_clear: bool) -> Result<Self, BricksError> {
        let mut value = RateEngine::new(spec.max_stars, spec.allow_half, allow_clear)?;
        if spec.value_tenths != 0 {
            value.select_tenths(spec.value_tenths);
        }
        value.readonly = spec.readonly;
        Self::from_engine(spec.mount, spec.label, value)
    }
    /// <summary>以十分位保存正式值，35 表示三顆半。</summary>
    pub fn value_tenths(&self) -> u8 {
        self.value().value_tenths()
    }
}
/// <summary>為兩種不同值型別提供相同的受控交付，禁止交叉套用不同種類或不同掛載的變更。</summary>
macro_rules! field {
    ($ty:ty,$kind:ident) => {
        impl ScaleField<'_, $ty> {
            /// <summary>捕捉來源版次，換色和重新量測不會撤銷同一筆輸入。</summary>
            pub fn editor(&self) -> ScaleEditor {
                ScaleEditor {
                    source: Some(self.state.stamp()),
                    value: ScaleValue::$kind(self.value()),
                    enabled: self.state.enabled(),
                }
            }
            /// <summary>核對來源與先前值，拒絕倒序、重播和撤銷前的事件。</summary>
            pub fn update(&mut self, change: ScaleChange) -> Result<(), EditError> {
                let source = change.source.ok_or(EditError::Invalid)?;
                self.state.check(source.propose(()))?;
                let current = self.editor();
                if !current.enabled() {
                    return Err(EditError::Disabled);
                }
                if change.before != current.value {
                    return Err(EditError::Stale);
                }
                match change.after {
                    ScaleValue::$kind(value) => self.state.replace(value),
                    #[cfg(all(feature = "range_slider", feature = "rate"))]
                    _ => Err(EditError::Invalid),
                }
            }
        }
    };
}
#[cfg(feature = "range_slider")]
field!(RangeSliderEngine, Range);
#[cfg(feature = "rate")]
field!(RateEngine, Stars);

/// <summary>由原始事件產生。只有狀態更新成功後才能作為應用的新值。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScaleChange {
    source: Option<EditStamp>,
    before: ScaleValue,
    after: ScaleValue,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScaleEditor {
    source: Option<EditStamp>,
    value: ScaleValue,
    enabled: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScaleDrag {
    origin: ScaleEditor,
    handle: ScaleHandle,
    preview: ScaleValue,
    #[cfg(feature = "range_slider")]
    grab_offset: u32,
}

#[cfg(feature = "range_slider")]
impl ScaleHandle {
    /// <summary>選定的把手在鏡射及越過另一端時均不交換。</summary>
    pub fn thumb(self) -> RangeThumb {
        match self {
            Self::First => RangeThumb::Start,
            Self::Last => RangeThumb::End,
        }
    }
}

impl ScaleEditor {
    /// <summary>兼容即時桌面介面。無憑據的操作僅能讀回本輪結果，無法交付給受控欄位。</summary>
    pub fn immediate(value: ScaleValue) -> Self {
        Self {
            source: None,
            value,
            enabled: true,
        }
    }
    /// <summary>取得來源，用於保持宿主焦點識別。</summary>
    pub fn stamp(self) -> Option<EditStamp> {
        self.source
    }
    /// <summary>取得目前編輯輪已完成的值。</summary>
    pub fn value(self) -> ScaleValue {
        self.value
    }
    /// <summary>唯讀評分既不可點選也不可用方向鍵修改。</summary>
    pub fn enabled(self) -> bool {
        self.enabled
            && match self.value {
                #[cfg(feature = "range_slider")]
                ScaleValue::Range(_) => true,
                #[cfg(feature = "rate")]
                ScaleValue::Stars(s) => !s.readonly,
            }
    }
    /// <summary>按實際寬度等分星形，滑桿保留圓形把手所需的兩側內距。</summary>
    pub fn dimensions(self, available: f32) -> (f32, f32) {
        let w = available.clamp(0., 1_000_000.);
        match self.value {
            #[cfg(feature = "range_slider")]
            ScaleValue::Range(_) => (w, 36.),
            #[cfg(feature = "rate")]
            ScaleValue::Stars(s) => (w.min(f32::from(s.max_tenths() / 10) * 38.), 40.),
        }
    }
    /// <summary>選最近的一端。兩端重合時以中央為界，兩個方向都能拖開。</summary>
    pub fn hit(self, x: f32, w: f32) -> Option<ScaleHandle> {
        if !self.enabled() || !x.is_finite() || !w.is_finite() || w <= 0. || !(0.0..=w).contains(&x)
        {
            return None;
        }
        match self.value {
            #[cfg(feature = "range_slider")]
            ScaleValue::Range(s) => {
                let (a, b) = range_points(s, w);
                if (x > (a + b) * 0.5) != s.rtl {
                    Some(ScaleHandle::Last)
                } else {
                    Some(ScaleHandle::First)
                }
            }
            #[cfg(feature = "rate")]
            ScaleValue::Stars(_) => Some(ScaleHandle::First),
        }
    }
    /// <summary>同一幀內可能有多個按鍵，下一筆必須接在上一筆成功提交後。</summary>
    fn change(&mut self, after: ScaleValue) -> Option<ScaleChange> {
        if !self.enabled() || self.value == after {
            return None;
        }
        let c = ScaleChange {
            source: self.source,
            before: self.value,
            after,
        };
        if let Some(source) = self.source {
            self.source = Some(source.next()?);
        }
        self.value = after;
        Some(c)
    }
    /// <summary>方向鍵、首尾鍵與讀屏增減共用同一套合法格點。</summary>
    pub fn key(&mut self, handle: ScaleHandle, key: ScaleKey) -> Option<ScaleChange> {
        self.key_steps(handle, key, 1)
    }
    /// <summary>一次鍵盤事件只交付一個變更。頁鍵和加速鍵在格點合併後才計步，星形評分仍為單步。</summary>
    pub fn key_steps(
        &mut self,
        handle: ScaleHandle,
        key: ScaleKey,
        steps: u16,
    ) -> Option<ScaleChange> {
        #[cfg(not(feature = "range_slider"))]
        let _ = steps;
        if !self.enabled() {
            return None;
        }
        let increase = |rtl: bool| match key {
            ScaleKey::Left => rtl,
            ScaleKey::Right => !rtl,
            ScaleKey::Increase => true,
            _ => false,
        };
        let mut after = self.value;
        match &mut after {
            #[cfg(feature = "range_slider")]
            ScaleValue::Range(s) => {
                let thumb = handle.thumb();
                let (lo, hi) = s.limits(thumb);
                let before = s.range();
                s.active_thumb = thumb;
                match key {
                    ScaleKey::Home => {
                        s.set_thumb(thumb, lo);
                    }
                    ScaleKey::End => {
                        s.set_thumb(thumb, hi);
                    }
                    _ => {
                        let count = i32::from(steps.max(1));
                        s.step_active(if increase(s.rtl) != s.rtl {
                            count
                        } else {
                            -count
                        });
                    }
                }
                if s.range() == before {
                    return None;
                }
            }
            #[cfg(feature = "rate")]
            ScaleValue::Stars(s) => {
                if handle == ScaleHandle::Last {
                    return None;
                }
                match key {
                    ScaleKey::Home | ScaleKey::End => {
                        let floor = if s.allow_clear || s.value_tenths() == 0 {
                            0
                        } else if s.allow_half {
                            5
                        } else {
                            10
                        };
                        let target = if key == ScaleKey::Home {
                            floor
                        } else {
                            s.max_tenths()
                        };
                        if target != s.value_tenths() {
                            s.select_tenths(target);
                        }
                    }
                    _ => {
                        s.step_key(increase(s.rtl) != s.rtl);
                    }
                }
            }
        }
        self.change(after)
    }
    /// <summary>捕捉按下時的把手與資料版次。放棄此物件即撤銷整個手勢。</summary>
    pub fn press(self, x: f32, width: f32) -> Option<ScaleDrag> {
        let handle = self.hit(x, width)?;
        let mut drag = ScaleDrag {
            origin: self,
            handle,
            preview: self.value,
            #[cfg(feature = "range_slider")]
            grab_offset: match self.value {
                ScaleValue::Range(s) => {
                    let (a, b) = range_points(s, width);
                    let dx = x - if handle == ScaleHandle::First { a } else { b };
                    // 半徑十二點，保留按下位置相對圓心的偏移，避免第一幀跳動。
                    if dx.abs() <= 12. { dx.to_bits() } else { 0 }
                }
                #[cfg(feature = "rate")]
                ScaleValue::Stars(_) => 0,
            },
        };
        drag.move_to(self, x, width)?;
        Some(drag)
    }
}
/// <summary>兩種宿主都以同樣的邏輯點換算位置。零寬或非法座標在命中階段拒絕。</summary>
#[cfg(feature = "range_slider")]
pub fn range_points(s: RangeSliderEngine, w: f32) -> (f32, f32) {
    let pad = (w * 0.2).min(12.);
    let (min, max) = s.bounds();
    let ratio = |v: i32| (f64::from(v) - f64::from(min)) / (f64::from(max) - f64::from(min));
    let point = |v| pad + (w - 2. * pad) * if s.rtl { 1. - ratio(v) } else { ratio(v) } as f32;
    let (a, b) = s.range();
    (point(a), point(b))
}
impl ScaleDrag {
    /// <summary>僅在仍屬原掛載、權限、版次與數值時顯示預覽。</summary>
    pub fn preview(self, editor: ScaleEditor) -> Option<ScaleValue> {
        (self.origin == editor).then_some(self.preview)
    }
    /// <summary>指標捕捉期間保留最初的把手，明確允許交越時對外回報交換後的焦點。</summary>
    pub fn handle(self) -> ScaleHandle {
        #[cfg(feature = "range_slider")]
        match self.preview {
            ScaleValue::Range(s) if s.swap == crate::behavior::RangeSwap::Allow => {
                return if s.active_thumb == RangeThumb::Start {
                    ScaleHandle::First
                } else {
                    ScaleHandle::Last
                };
            }
            _ => {}
        }
        self.handle
    }
    /// <summary>每次都由按下時的正式值重算，避免評分在同一顆星內反覆清除。</summary>
    pub fn move_to(&mut self, editor: ScaleEditor, x: f32, width: f32) -> Option<()> {
        self.preview(editor)?;
        if !x.is_finite() || !width.is_finite() || width <= 0. {
            return None;
        }
        self.preview = self.origin.value;
        match &mut self.preview {
            #[cfg(feature = "range_slider")]
            ScaleValue::Range(s) => {
                let pad = (width * 0.2).min(12.);
                let center = f64::from(x) - f64::from(f32::from_bits(self.grab_offset));
                let fraction =
                    ((center - f64::from(pad)) / f64::from(width - 2. * pad)).clamp(0., 1.);
                let (min, max) = s.bounds();
                let v = f64::from(min)
                    + (f64::from(max) - f64::from(min))
                        * if s.rtl { 1. - fraction } else { fraction };
                // 非負偏移量四捨五入，全跨度使用雙精度，無須標準函式庫。
                let distance = v - f64::from(min);
                let base = distance as i64;
                // 指標恰在半點時保留較低的整數，越過才前進，避免末格在半點抖動。
                let offset = base + i64::from(distance - base as f64 > 0.5);
                s.set_thumb(self.handle.thumb(), (i64::from(min) + offset) as i32);
            }
            #[cfg(feature = "rate")]
            ScaleValue::Stars(s) => {
                let step = if s.allow_half { 5 } else { 10 };
                let units = s.max_tenths() / step;
                let x = if s.rtl { width - x } else { x };
                let index = ((x / width).clamp(0., 1.) * f32::from(units)) as u8;
                s.select_tenths((index + 1).min(units) * step);
            }
        }
        Some(())
    }
    /// <summary>只在原資料仍有效且數值變動時交付，失焦或退出時直接丟棄預覽。</summary>
    pub fn release(mut self, editor: &mut ScaleEditor, x: f32, width: f32) -> Option<ScaleChange> {
        self.move_to(*editor, x, width)?;
        match (self.origin.value, self.preview) {
            #[cfg(feature = "range_slider")]
            (ScaleValue::Range(a), ScaleValue::Range(b)) if a.range() == b.range() => None,
            _ => editor.change(self.preview),
        }
    }
}
