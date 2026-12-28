//! 金額、比例和計數使用同一套定點數動畫，呼叫端保留原始業務數值。
use crate::{View, behavior::NumberFlowEngine};
/// <summary>每個可變動數字持有獨立時鐘，沒有變化時不要求額外畫面。</summary>
pub struct AnimatedNumber {
    engine: NumberFlowEngine,
    last_ms: Option<u64>,
    pub reduced_motion: bool,
    pub duration_ms: u32,
}
impl AnimatedNumber {
    /// <summary>傳入已縮放的整數及小數位數（最多六位）。例如 192450 與 2 表示 1,924.50。</summary>
    pub fn new(initial: i64, decimals: u8) -> Self {
        Self {
            engine: NumberFlowEngine::new(initial, decimals),
            last_ms: None,
            reduced_motion: false,
            duration_ms: 320,
        }
    }
    /// <summary>取得當前顯示值。業務計算應使用原始目標值。</summary>
    pub fn displayed(&self) -> i64 {
        self.engine.current_scaled()
    }
    /// <summary>依視窗時間推進，在轉向前先取得當下畫面。多輪排版不會重複累計同一段時間。</summary>
    pub fn text(&mut self, ctx: &egui::Context, value: i64, prefix: &str, suffix: &str) -> String {
        self.text_in(ctx, value, prefix, suffix, false)
    }
    /// <summary>將區域要求套用到當次推進，不覆寫應用持有的開關。解除限制後由目前值起播。</summary>
    fn text_in(
        &mut self,
        ctx: &egui::Context,
        value: i64,
        prefix: &str,
        suffix: &str,
        reduced: bool,
    ) -> String {
        let now = ctx.input(|i| (i.time * 1000.).round() as u64);
        if let Some(last) = self.last_ms.replace(now) {
            self.engine
                .tick(now.saturating_sub(last).min(u32::MAX as u64) as u32);
        }
        let snap = reduced || self.reduced_motion || self.duration_ms == 0;
        if value != self.engine.target_scaled() || (snap && self.engine.is_animating()) {
            self.engine.set_target(value, self.duration_ms, snap);
        }
        if self.engine.is_animating() {
            ctx.request_repaint();
        }
        let mut buf = [0; 48];
        let len = self.engine.format_current("", "", true, &mut buf);
        // 先格式化有效數字，再附單位，長前綴不會佔用數字的固定緩衝區。
        let raw = std::str::from_utf8(&buf[..len]).unwrap_or_default();
        if let Some(magnitude) = raw.strip_prefix('-') {
            format!("-{prefix}{magnitude}{suffix}")
        } else {
            format!("{prefix}{raw}{suffix}")
        }
    }
}
impl View<'_> {
    /// <summary>繪製可中斷的動態數字。切換減少動效時，當幀直接顯示最新值。</summary>
    pub fn number_flow(
        &mut self,
        state: &mut AnimatedNumber,
        value: i64,
        prefix: &str,
        suffix: &str,
    ) {
        let label = state.text_in(self.ui.ctx(), value, prefix, suffix, self.reduced_motion());
        self.metric(&label);
    }
}
