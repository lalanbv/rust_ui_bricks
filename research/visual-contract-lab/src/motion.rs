use std::time::Duration;

/// <summary>列出研究模型需要驗證的兩種進度曲線。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    Linear,
    EaseInOutCubic,
}

/// <summary>保存動畫的邏輯時長與曲線，不持有宿主計時器。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionSpec {
    pub duration: Duration,
    pub curve: Curve,
}

/// <summary>標記一次已完成的時間軸，供呼叫端再核對掛載世代。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionCompletion {
    pub sequence: u64,
}

/// <summary>以單一數值重播時間軸、反轉、完成通知與減少動效。</summary>
#[derive(Clone, Copy, Debug)]
pub struct ScalarMotion {
    spec: MotionSpec,
    from: f32,
    target: f32,
    elapsed: Duration,
    sequence: u64,
    completed: bool,
    completion_pending: bool,
}

impl ScalarMotion {
    /// <summary>建立新的時間軸，序列號從一開始。</summary>
    pub fn start(from: f32, target: f32, spec: MotionSpec) -> Self {
        assert!(
            from.is_finite() && target.is_finite(),
            "motion endpoints must be finite"
        );

        Self {
            spec,
            from,
            target,
            elapsed: Duration::ZERO,
            sequence: 1,
            completed: false,
            completion_pending: true,
        }
    }

    /// <summary>回傳目前的邏輯值，完成後始終維持目標值。</summary>
    pub fn value(&self) -> f32 {
        if self.completed || self.spec.duration.is_zero() {
            return self.target;
        }

        let progress = self.elapsed.as_secs_f32() / self.spec.duration.as_secs_f32();
        let eased = match self.spec.curve {
            Curve::Linear => progress,
            Curve::EaseInOutCubic => {
                if progress < 0.5 {
                    4.0 * progress.powi(3)
                } else {
                    1.0 - ((-2.0 * progress + 2.0).powi(3) / 2.0)
                }
            }
        };
        // 加權兩端可避免先計算目標差值，讓有限端點在反號時發生中間溢位。
        self.from * (1.0 - eased) + self.target * eased
    }

    /// <summary>推進邏輯時間，只在本次到達終點時回傳一次完成通知。</summary>
    pub fn advance(&mut self, delta: Duration, reduce_motion: bool) -> Option<MotionCompletion> {
        if !self.completion_pending {
            return None;
        }

        self.elapsed = if reduce_motion {
            self.spec.duration
        } else {
            self.elapsed.saturating_add(delta).min(self.spec.duration)
        };
        if self.elapsed < self.spec.duration {
            return None;
        }

        self.completed = true;
        self.completion_pending = false;
        Some(MotionCompletion {
            sequence: self.sequence,
        })
    }

    /// <summary>從目前可見值轉向新目標，避免反轉時跳回動畫起點。</summary>
    pub fn retarget(&mut self, target: f32, spec: MotionSpec) -> u64 {
        assert!(target.is_finite(), "motion endpoints must be finite");

        self.from = self.value();
        self.target = target;
        self.spec = spec;
        self.elapsed = Duration::ZERO;
        self.sequence += 1;
        self.completed = false;
        self.completion_pending = true;
        self.sequence
    }

    /// <summary>取消後續完成通知，模擬卸載時不再發出生命週期回呼。</summary>
    pub fn cancel(&mut self) {
        self.completion_pending = false;
    }
}
