//! Rust UI Bricks 共用驗收與回歸測試工具（供第一方宿主與契約測試使用）。

#![forbid(unsafe_code)]

use bricks_behavior::{ComponentIntent, IntentSink};

/// <summary>固定容量意圖記錄器，供斷言鎖外交付順序、次數與溢位計數（0GC）。</summary>
#[derive(Debug)]
pub struct RecordingSink {
    pub intents: Vec<ComponentIntent>,
    dropped: usize,
}

impl RecordingSink {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            intents: Vec::with_capacity(cap),
            dropped: 0,
        }
    }

    pub fn clear(&mut self) {
        self.intents.clear();
        self.dropped = 0;
    }

    pub const fn dropped_count(&self) -> usize {
        self.dropped
    }
}

impl IntentSink for RecordingSink {
    fn dispatch(&mut self, intent: ComponentIntent) {
        if self.intents.len() < self.intents.capacity() {
            self.intents.push(intent);
        } else {
            self.dropped = self.dropped.saturating_add(1);
        }
    }
}

/// <summary>按區塊刪除可重播步驟，最後反覆嘗試逐筆刪除，直到移除任一步都不再重現指定分歧。</summary>
/// 呼叫端須在每次判斷重建初始狀態，並比對同一種錯誤。此工具只用於測試，會配置候選序列。
pub fn shrink_replay<T: Clone>(
    steps: &[T],
    mut reproduces: impl FnMut(&[T]) -> bool,
) -> Option<Vec<T>> {
    if !reproduces(steps) {
        return None;
    }
    let mut result = steps.to_vec();
    let mut block = steps.len();
    while block > 0 {
        let mut offset = 0;
        while offset < result.len() {
            let end = offset.saturating_add(block).min(result.len());
            let mut candidate = Vec::with_capacity(result.len() - (end - offset));
            candidate.extend_from_slice(&result[..offset]);
            candidate.extend_from_slice(&result[end..]);
            if reproduces(&candidate) {
                result = candidate;
                // 刪除後，先前不可刪的前綴可能變得可省，因此重新從頭試。
                offset = 0;
            } else {
                offset = end;
            }
        }
        block /= 2;
    }
    Some(result)
}
