//! embla-carousel 風格 0GC 流暢輪播與吸附引擎。
//!
//! 參考 `davidjerleke/embla-carousel` 核心設計：
//! - 支援 `Start` / `Center` / `End` 對齊、循環播放（`loop_mode`）、邊界狀態（`can_scroll_prev/next`）。
//! - 支援指標拖曳位移與速度吸附（`drag_start` / `drag_move` / `drag_end`）。
//! - 支援 RTL 鍵盤鏡射與安全自動播放（懸停／聚焦／拖曳中／`reduced_motion` 自動暫停）。

use bricks_tokens::BricksError;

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
        if self.slide_count == 0 {
            return 0;
        }
        self.selected_index = if self.loop_mode {
            index % self.slide_count
        } else {
            index.min(self.slide_count - 1)
        };
        self.autoplay_elapsed_ms = 0;
        self.selected_index
    }

    pub fn scroll_prev(&mut self) -> bool {
        if !self.can_scroll_prev() {
            return false;
        }
        if self.selected_index == 0 {
            self.selected_index = self.slide_count - 1;
        } else {
            self.selected_index -= 1;
        }
        self.autoplay_elapsed_ms = 0;
        true
    }

    pub fn scroll_next(&mut self) -> bool {
        if !self.can_scroll_next() {
            return false;
        }
        if self.selected_index + 1 >= self.slide_count {
            self.selected_index = 0;
        } else {
            self.selected_index += 1;
        }
        self.autoplay_elapsed_ms = 0;
        true
    }

    /// 鍵盤左右方向鍵切換（RTL 自動鏡射）。
    pub fn handle_arrow_key(&mut self, is_right: bool) -> bool {
        let go_next = if self.rtl { !is_right } else { is_right };
        if go_next {
            self.scroll_next()
        } else {
            self.scroll_prev()
        }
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

        if effective_vel <= -450 {
            let _ = self.scroll_next();
        } else if effective_vel >= 450 {
            let _ = self.scroll_prev();
        } else if effective_delta <= -threshold {
            let _ = self.scroll_next();
        } else if effective_delta >= threshold {
            let _ = self.scroll_prev();
        }
        self.drag_active = false;
        self.drag_delta_px = 0;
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
                return self.scroll_next();
            }
            // 非循環模式下到達末張不回捲，保持穩定
        }
        false
    }
}
