//! 可中斷動效時間軸與減少動效即時完成契約（對齊 `視覺資源與動態契約.md`）。

use bricks_tokens::BricksError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionPhase {
    Idle,
    Running,
    Completed,
    Cancelled,
}

/// <summary>單一可中斷動效時間軸：每個序號最多一次終態，減少動效下零中間幀直接完成（0GC）。</summary>
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionTimeline {
    generation: u64,
    phase: MotionPhase,
    from: f32,
    to: f32,
    current: f32,
    elapsed_ms: u32,
    duration_ms: u32,
}

impl MotionTimeline {
    pub const fn new(initial: f32) -> Self {
        let safe = if initial.is_finite() { initial } else { 0.0 };
        Self {
            generation: 0,
            phase: MotionPhase::Idle,
            from: safe,
            to: safe,
            current: safe,
            elapsed_ms: 0,
            duration_ms: 0,
        }
    }

    /// <summary>零代表初始狀態，最大值保留。額滿時保留最後一條仍可推進或取消的時間軸。</summary>
    fn advance_generation(&mut self) -> Result<(), BricksError> {
        if self.generation >= u64::MAX - 1 {
            return Err(BricksError::quota("motion.generation_exhausted"));
        }
        self.generation += 1;
        Ok(())
    }

    /// 重設時間軸至指定有限值並推進世代，使任何舊回呼自然失效。
    pub fn reset(&mut self, value: f32) -> Result<u64, BricksError> {
        if !value.is_finite() {
            return Err(BricksError::invalid("motion.non_finite"));
        }
        self.advance_generation()?;
        self.from = value;
        self.to = value;
        self.current = value;
        self.elapsed_ms = 0;
        self.duration_ms = 0;
        self.phase = MotionPhase::Idle;
        Ok(self.generation)
    }

    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub const fn phase(&self) -> MotionPhase {
        self.phase
    }

    pub const fn value(&self) -> f32 {
        self.current
    }

    /// 啟動或中斷重定位：拒絕非有限浮點數；`reduced_motion` 為真時立即到達終點。
    pub fn start(
        &mut self,
        target: f32,
        duration_ms: u32,
        reduced_motion: bool,
    ) -> Result<u64, BricksError> {
        if !target.is_finite() || !self.current.is_finite() {
            return Err(BricksError::invalid("motion.non_finite"));
        }
        self.advance_generation()?;
        self.from = self.current;
        self.to = target;
        self.elapsed_ms = 0;
        if reduced_motion || duration_ms == 0 {
            self.duration_ms = 0;
            self.current = target;
            self.phase = MotionPhase::Completed;
        } else {
            self.duration_ms = duration_ms;
            self.phase = MotionPhase::Running;
        }
        Ok(self.generation)
    }

    /// 推進單幀時間：舊世代回呼零效果；到達終點僅回傳一次 `true`。
    pub fn tick(&mut self, generation: u64, delta_ms: u32) -> bool {
        if generation != self.generation || self.phase != MotionPhase::Running {
            return false;
        }
        self.elapsed_ms = self.elapsed_ms.saturating_add(delta_ms);
        if self.elapsed_ms >= self.duration_ms {
            self.current = self.to;
            self.phase = MotionPhase::Completed;
            return true;
        }
        let t = f64::from(self.elapsed_ms) / f64::from(self.duration_ms);
        // 平滑 ease-out 曲線（1 - (1 - t)^3），極端端點仍保持有限不溢位
        let inv = 1.0 - t;
        let eased = 1.0 - inv * inv * inv;
        let delta = f64::from(self.to) - f64::from(self.from);
        let next = (f64::from(self.from) + delta * eased) as f32;
        self.current = if next.is_finite() { next } else { self.to };
        false
    }

    /// 取消進行中的動效：停留在目前位置並結案，後續舊 tick 零效果。
    pub fn cancel(&mut self, generation: u64) -> bool {
        if generation != self.generation || self.phase != MotionPhase::Running {
            return false;
        }
        self.phase = MotionPhase::Cancelled;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// <summary>最後一代仍可完成或取消。上限後不能重用舊世代，也不能原地破壞運行中的動效。</summary>
    #[test]
    fn exhausted_motion_preserves_the_last_timeline() -> Result<(), BricksError> {
        let mut timeline = MotionTimeline::new(2.0);
        timeline.generation = u64::MAX - 2;
        let last = timeline.start(7.0, 50, false)?;
        assert_eq!(last, u64::MAX - 1);
        assert!(!timeline.tick(last, 20));
        let before = timeline;
        let exhausted = Err(BricksError::quota("motion.generation_exhausted"));
        assert_eq!(timeline.start(9.0, 20, true), exhausted);
        assert_eq!(timeline, before);
        assert_eq!(timeline.reset(0.0), exhausted);
        assert_eq!(timeline, before);
        let mut cancelled = timeline;
        assert!(cancelled.cancel(last));
        assert!(!cancelled.tick(last, u32::MAX));
        assert!(timeline.tick(last, 30));
        assert!(!timeline.cancel(last));
        assert_eq!(timeline.value(), 7.0);
        Ok(())
    }
}
