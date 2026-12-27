//! embla-carousel 風格 0GC 流暢輪播與吸附引擎。
//!
//! 參考 `davidjerleke/embla-carousel` 核心設計：
//! - 支援 `Start` / `Center` / `End` 對齊、循環播放（`loop_mode`）、邊界狀態（`can_scroll_prev/next`）。
//! - 支援指標拖曳位移與速度吸附（`drag_start` / `drag_move` / `drag_end`）。
//! - 支援 RTL 鍵盤鏡射與安全自動播放（懸停／聚焦／拖曳中／`reduced_motion` 自動暫停）。

use bricks_tokens::BricksError;

/// <summary>區分直接操作、應用指定頁碼、計時器與重新量測。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexChangeSource {
    Gesture,
    Programmatic,
    Auto,
    Resize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexChange {
    pub from: usize,
    pub to: usize,
    pub source: IndexChangeSource,
}

/// <summary>以按下位置為原點取樣，鎖定水平後以每秒邏輯像素計速。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EdgeGesture {
    last_ms: u64,
    offset: i32,
    speed: i32,
    horizontal: Option<bool>,
}

impl EdgeGesture {
    /// <summary>每次按下重設方向與速度。</summary>
    pub const fn new(now_ms: u64) -> Self {
        Self {
            last_ms: now_ms,
            offset: 0,
            speed: 0,
            horizontal: None,
        }
    }
    /// <summary>斜向等距時等待方向明確。縱向一經判定即交還捲動容器，回頭也不再次搶占。</summary>
    pub fn sample(&mut self, dx: i32, dy: i32, now_ms: u64) -> Option<bool> {
        if now_ms < self.last_ms || self.horizontal == Some(false) {
            return self.horizontal;
        }
        if self.horizontal.is_none() {
            let (x, y) = (dx.unsigned_abs(), dy.unsigned_abs());
            if x.max(y) <= 3 || x == y {
                return None;
            }
            self.horizontal = Some(x > y);
            if x < y {
                return self.horizontal;
            }
        }
        let elapsed = now_ms - self.last_ms;
        if elapsed > 0 {
            let distance = i64::from(dx) - i64::from(self.offset);
            let sample = distance * 1000 / elapsed.min(i64::MAX as u64) as i64;
            // 前一速度佔四成，本次取樣佔六成。長時間停下不繼承上一段甩動。
            let old = if elapsed > 120 {
                0
            } else {
                i64::from(self.speed)
            };
            self.speed =
                ((2 * old + 3 * sample) / 5).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        }
        self.last_ms = now_ms;
        self.offset = dx;
        self.horizontal
    }
    /// <summary>讀取濾波後的每秒位移。</summary>
    pub const fn velocity(&self) -> i32 {
        self.speed
    }

    /// <summary>距離與甩動取其一，恰在門檻上時回彈。比例以千分數表達。</summary>
    pub fn commits(&self, extent: u32, threshold: u16, min_speed: u32) -> bool {
        self.horizontal == Some(true)
            && extent != 0
            && threshold <= 1000
            && (self.speed.unsigned_abs() > min_speed
                || u64::from(self.offset.unsigned_abs()) * 1000
                    > u64::from(threshold) * u64::from(extent))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CarouselAlign {
    Start,
    Center,
    End,
}

/// <summary>純值型 0GC 輪播狀態機。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarouselEngine {
    slide_count: usize,
    selected_index: usize,
    pub loop_mode: bool,
    pub rtl: bool,
    pub align: CarouselAlign,
    pub snap_threshold_px: i32,
    pub autoplay_interval_ms: u32,
    autoplay_elapsed_ms: u32,
    autoplay_paused: bool,
    drag_active: bool,
    drag_delta_px: i32,
    last_change: Option<IndexChange>,
}

impl CarouselEngine {
    pub const fn new(slide_count: usize, loop_mode: bool) -> Result<Self, BricksError> {
        if slide_count == 0 {
            return Err(BricksError::invalid("carousel.empty_slides"));
        }
        Ok(Self {
            slide_count,
            selected_index: 0,
            loop_mode,
            rtl: false,
            align: CarouselAlign::Center,
            snap_threshold_px: 48,
            autoplay_interval_ms: 0,
            autoplay_elapsed_ms: 0,
            autoplay_paused: false,
            drag_active: false,
            drag_delta_px: 0,
            last_change: None,
        })
    }

    pub const fn slide_count(&self) -> usize {
        self.slide_count
    }

    pub const fn selected_index(&self) -> usize {
        self.selected_index
    }

    pub const fn is_dragging(&self) -> bool {
        self.drag_active
    }

    pub const fn drag_delta_px(&self) -> i32 {
        self.drag_delta_px
    }

    pub const fn can_scroll_prev(&self) -> bool {
        self.slide_count > 1 && (self.loop_mode || self.selected_index > 0)
    }

    pub const fn can_scroll_next(&self) -> bool {
        self.slide_count > 1 && (self.loop_mode || self.selected_index + 1 < self.slide_count)
    }

    /// 滾動進度千分比（0..=1000），供進度條或圓點指示器使用（u128 防溢位）。
    pub const fn progress_permille(&self) -> u16 {
        if self.slide_count <= 1 {
            return 1000;
        }
        ((self.selected_index as u128 * 1000) / (self.slide_count as u128 - 1)) as u16
    }

    /// 依對齊模式（`Start` / `Center` / `End`）計算單張卡片於視口中之錨點偏移量（0GC）。
    pub const fn align_offset_px(&self, viewport_width: i32, slide_width: i32) -> i32 {
        match self.align {
            CarouselAlign::Start => 0,
            CarouselAlign::Center => viewport_width.saturating_sub(slide_width) / 2,
            CarouselAlign::End => viewport_width.saturating_sub(slide_width),
        }
    }

    pub fn scroll_to(&mut self, index: usize) -> usize {
        self.select(index, IndexChangeSource::Programmatic)
    }

    /// <summary>僅交付最近的實際換頁一次，無變更不覆寫尚未取走的訊息。</summary>
    pub fn take_change(&mut self) -> Option<IndexChange> {
        self.last_change.take()
    }

    /// <summary>資料長度或視口重測後取消舊手勢。刪除尾頁時保留最接近的合法頁。</summary>
    pub fn resize(&mut self, count: usize) -> Result<usize, BricksError> {
        if count == 0 {
            return Err(BricksError::invalid("carousel.empty_slides"));
        }
        self.slide_count = count;
        Ok(self.select(
            self.selected_index.min(count - 1),
            IndexChangeSource::Resize,
        ))
    }

    /// <summary>任何明確換頁都終止未放開的指標，避免同一次輸入重複套用。</summary>
    fn select(&mut self, index: usize, source: IndexChangeSource) -> usize {
        self.drag_cancel();
        let from = self.selected_index;
        if self.slide_count == 0 {
            return 0;
        }
        self.selected_index = if self.loop_mode {
            index % self.slide_count
        } else {
            index.min(self.slide_count - 1)
        };
        self.autoplay_elapsed_ms = 0;
        if from != self.selected_index {
            self.last_change = Some(IndexChange {
                from,
                to: self.selected_index,
                source,
            });
        }
        self.selected_index
    }

    pub fn scroll_prev(&mut self) -> bool {
        self.advance(false, IndexChangeSource::Programmatic)
    }

    pub fn scroll_next(&mut self) -> bool {
        self.advance(true, IndexChangeSource::Programmatic)
    }

    /// <summary>只跨相鄰的一頁，循環時向後從零移到末頁，向前由選取入口取餘數。</summary>
    fn advance(&mut self, next: bool, source: IndexChangeSource) -> bool {
        self.drag_cancel();
        if (next && !self.can_scroll_next()) || (!next && !self.can_scroll_prev()) {
            return false;
        }
        let target = if next {
            self.selected_index + 1
        } else if self.selected_index == 0 {
            self.slide_count - 1
        } else {
            self.selected_index - 1
        };
        self.select(target, source);
        true
    }

    /// 鍵盤左右方向鍵切換（RTL 自動鏡射）。
    pub fn handle_arrow_key(&mut self, is_right: bool) -> bool {
        let go_next = if self.rtl { !is_right } else { is_right };
        self.advance(go_next, IndexChangeSource::Gesture)
    }

    pub fn drag_start(&mut self) {
        self.drag_active = true;
        self.drag_delta_px = 0;
        self.autoplay_elapsed_ms = 0;
    }

    pub fn drag_move(&mut self, delta_px: i32) {
        if self.drag_active {
            self.drag_delta_px = delta_px;
        }
    }

    /// 結束拖曳並依慣性速度優先、位移門檻次之決定吸附至上一張、下一張或彈回原位。
    pub fn drag_end(&mut self, velocity_px_per_sec: i32) -> usize {
        if !self.drag_active {
            return self.selected_index;
        }
        let threshold = self.snap_threshold_px.max(12);
        let dir_factor = if self.rtl { -1 } else { 1 };
        let effective_delta = self.drag_delta_px.saturating_mul(dir_factor);
        let effective_vel = velocity_px_per_sec.saturating_mul(dir_factor);

        if effective_vel.unsigned_abs() >= 450 {
            self.advance(effective_vel < 0, IndexChangeSource::Gesture);
        } else if effective_delta.unsigned_abs() >= threshold as u32 {
            self.advance(effective_delta < 0, IndexChangeSource::Gesture);
        }
        self.drag_cancel();
        self.selected_index
    }

    /// <summary>將每秒速度投影兩秒，限定在本次位移所跨的相鄰區間。反手甩回最多返回原頁。</summary>
    pub fn release_gesture(
        &mut self,
        gesture: EdgeGesture,
        extent: u32,
        hysteresis: u16,
        min_speed: u32,
    ) -> usize {
        if self.drag_active && gesture.commits(extent, hysteresis, min_speed) {
            let delta = i64::from(gesture.offset);
            let projected = delta + 2 * i64::from(gesture.speed);
            if (projected < 0 && delta < 0) || (projected > 0 && delta > 0) {
                self.advance((projected < 0) != self.rtl, IndexChangeSource::Gesture);
            }
        }
        self.drag_cancel();
        self.selected_index
    }

    /// 取消進行中的拖曳手勢（例如 pointercancel／失焦），彈回目前卡片不換頁。
    pub fn drag_cancel(&mut self) {
        self.drag_active = false;
        self.drag_delta_px = 0;
    }

    pub const fn set_autoplay_paused(&mut self, paused: bool) {
        self.autoplay_paused = paused;
    }

    /// 推進自動播放計時器：若開啟 `reduced_motion`、正在拖曳或懸停暫停，絕不跳轉。
    pub fn tick_autoplay(&mut self, delta_ms: u32, reduced_motion: bool) -> bool {
        if reduced_motion
            || self.autoplay_interval_ms == 0
            || self.autoplay_paused
            || self.drag_active
            || self.slide_count <= 1
        {
            return false;
        }
        self.autoplay_elapsed_ms = self.autoplay_elapsed_ms.saturating_add(delta_ms);
        if self.autoplay_elapsed_ms >= self.autoplay_interval_ms {
            self.autoplay_elapsed_ms = 0;
            if self.can_scroll_next() {
                return self.advance(true, IndexChangeSource::Auto);
            }
            // 非循環模式下到達末張不回捲，保持穩定
        }
        false
    }
}
