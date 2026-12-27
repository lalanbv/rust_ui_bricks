//! 純核心入列到接收器入口的單執行緒延遲，包含批次排隊，不含作業系統、繪製及業務工作。
use bricks_behavior::{ComponentIntent, IntentSink, Runtime, RuntimeBudget};
use bricks_tokens::{ActionId, BricksError, MountId, WindowId};
use std::time::Instant;

const CAPACITY: usize = 128;

struct Probe {
    starts: [Instant; CAPACITY],
    samples: Vec<u128>,
    delivered: usize,
}

impl IntentSink for Probe {
    /// <summary>在接收器入口停止計時，避免把後續業務處理或報表列印算入樣本。</summary>
    fn dispatch(&mut self, intent: ComponentIntent) {
        let arrived = Instant::now();
        std::hint::black_box(intent);
        self.samples
            .push((arrived - self.starts[self.delivered]).as_nanos());
        self.delivered += 1;
    }
}

/// <summary>固定順序入列，滿載後再發一筆應被拒絕，已接受的工作仍須完整交付。</summary>
fn batch(
    runtime: &mut Runtime,
    window: WindowId,
    mount: MountId,
    probe: &mut Probe,
    size: usize,
) -> Result<(), BricksError> {
    probe.delivered = 0;
    let session = runtime
        .window_mut(window)
        .ok_or(BricksError::stale("probe.no_window"))?;
    for (i, start) in probe.starts.iter_mut().take(size).enumerate() {
        let intent = ComponentIntent::ValueProposed {
            window,
            mount,
            value_raw: i as i64,
        };
        *start = Instant::now();
        session.enqueue_intent(intent)?;
    }
    if size == CAPACITY {
        let extra = ComponentIntent::ShortcutTriggered {
            window,
            action: ActionId::try_from(1)?,
        };
        assert_eq!(
            session.enqueue_intent(extra),
            Err(BricksError::quota("intent.queue_full"))
        );
    }
    assert_eq!(session.drain_intents(probe), size);
    assert_eq!(probe.delivered, size);
    Ok(())
}

/// <summary>以最接近的上位序數報告第九十九百分位，正常和突發樣本分開統計。</summary>
fn report(label: &str, samples: &mut [u128]) {
    samples.sort_unstable();
    let count = samples.len();
    let p99 = samples[(count * 99).div_ceil(100) - 1];
    println!(
        "{label}  n={count}  p99={p99}ns  max={}ns",
        samples[count - 1]
    );
}

/// <summary>一百個固定種子各測一百筆有效事件，另測一百輪滿載及恢復。</summary>
fn main() -> Result<(), BricksError> {
    let mut runtime = Runtime::new(RuntimeBudget {
        max_intents_per_window: CAPACITY,
        ..RuntimeBudget::default()
    })?;
    let window = runtime.create_window()?;
    let mount = runtime.mount(window, None)?;
    let mut probe = Probe {
        starts: [Instant::now(); CAPACITY],
        samples: Vec::with_capacity(100 * CAPACITY),
        delivered: 0,
    };
    for _ in 0..10 {
        batch(&mut runtime, window, mount, &mut probe, CAPACITY)?;
    }
    probe.samples.clear();
    for seed in 1..=100u64 {
        let mut state = seed;
        let mut remaining = 100;
        while remaining > 0 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let size = remaining.min(1 + ((state >> 32) as usize % 8));
            batch(&mut runtime, window, mount, &mut probe, size)?;
            remaining -= size;
        }
    }
    report("正常批次 1 至 8", &mut probe.samples);
    probe.samples.clear();
    for _ in 0..100 {
        batch(&mut runtime, window, mount, &mut probe, CAPACITY)?;
    }
    report("滿載 128 並拒絕第 129 筆", &mut probe.samples);
    runtime.finish_shutdown(None);
    Ok(())
}
