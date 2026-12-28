//! ARCH-34。單一寫入者重播五類工作，記錄所有被接受項目的最長等候輪數和時間。
use bricks_behavior::{
    CleanupKind, CleanupTicket, CompletionPool, ComponentIntent, FieldOwnership, Runtime,
    RuntimeBudget, RuntimeState, Terminal, TextField, TextQueue, WindowLifecycle,
    runtime::{TurnBudget, WorkClass, WorkCounts},
};
use bricks_tokens::{BricksError, WindowId};
use std::{collections::VecDeque, time::Instant};

/// <summary>零額度必須在初始化被拒絕。受阻的類別不得反覆重試或阻擋清理，回呼新增的工作留到下一輪。</summary>
#[test]
fn blocked_dispatch_and_new_work_do_not_displace_cleanup() -> Result<(), BricksError> {
    let mut limits = WorkCounts {
        control: 1,
        completion: 2,
        input: 3,
        dispatch: 4,
        cleanup: 5,
    };
    for index in 0..5 {
        let mut invalid = limits;
        *[
            &mut invalid.control,
            &mut invalid.completion,
            &mut invalid.input,
            &mut invalid.dispatch,
            &mut invalid.cleanup,
        ][index] = 0;
        assert_eq!(
            TurnBudget::new(invalid),
            Err(BricksError::invalid("turn.zero_budget"))
        );
    }
    let budget = TurnBudget::new(limits)?;
    limits.control = usize::MAX;
    limits.cleanup = 1;
    let mut order = Vec::new();
    let mut queued = limits;
    let done = budget.run(limits, |kind| {
        order.push(kind);
        match kind {
            WorkClass::Control => {
                queued.cleanup += 1;
            }
            WorkClass::Completion => {
                queued.cleanup += 1;
            }
            WorkClass::Dispatch => {
                return false;
            }
            WorkClass::Cleanup => {
                queued.cleanup -= 1;
            }
            WorkClass::Input => {}
        }
        true
    });
    assert_eq!(
        done,
        WorkCounts {
            control: 1,
            completion: 2,
            input: 3,
            dispatch: 0,
            cleanup: 1
        }
    );
    use WorkClass::*;
    assert_eq!(
        order,
        [
            Control, Completion, Completion, Input, Input, Input, Dispatch, Cleanup
        ]
    );
    assert_eq!(queued.cleanup, 3);
    let tail = WorkCounts {
        cleanup: queued.cleanup,
        ..Default::default()
    };
    assert_eq!(budget.run(tail, |kind| { kind == Cleanup }), tail);
    Ok(())
}

/// <summary>計時資料與實際佇列分離。每筆在提交前記下單調時間，未獲接受的項目只進拒絕計數。</summary>
#[derive(Default)]
struct Wait {
    count: usize,
    rounds: usize,
    nanos: u128,
}

impl Wait {
    /// <summary>輪差為零表示在同一輪交付。每一類保留最慢的一筆，不能用平均值掩蓋尾端。</summary>
    fn record(&mut self, now: usize, (round, at): (usize, Instant)) {
        self.count += 1;
        self.rounds = self.rounds.max(now - round);
        self.nanos = self.nanos.max(at.elapsed().as_nanos());
    }
    /// <summary>輸出固定欄位供隨包驗證，不列印實際編輯內容。</summary>
    fn report(&self, class: &str) {
        println!(
            "[MIX] {class} count={} max_rounds={} max_ns={}",
            self.count, self.rounds, self.nanos
        );
    }
}

/// <summary>以執行期的真實清理票登記完成資源。測試方只模擬已釋放後的回報時點。</summary>
fn resource(
    rt: &mut Runtime,
    id: WindowId,
    kind: CleanupKind,
) -> Result<CleanupTicket, BricksError> {
    rt.window_mut(id)
        .ok_or(BricksError::stale("test.no_window"))?
        .track_cleanup(kind)
}

/// <summary>INV-02。壓滿主視窗的文字、意圖、完成及控制佇列，同時讓另一視窗進入關閉。停止生產後排空並提交新文字。</summary>
#[test]
fn mixed_overload_preserves_every_accepted_item_and_closes_peer() -> Result<(), BricksError> {
    let budget = TurnBudget::default();
    let (mut rt, inbox) = Runtime::with_host(
        RuntimeBudget {
            max_windows: 2,
            max_mounts_per_window: 1,
            max_intents_per_window: 128,
            max_diagnostics: 4,
        },
        192,
    )?;
    let active = rt.create_window()?;
    let peer = rt.create_window()?;
    let mount = rt.mount(active, None)?;
    let peer_mount = rt.mount(peer, None)?;
    let mut field = TextField::new(mount, FieldOwnership::Local, "")?;
    let initial = field.stamp().revision();
    let mut text = TextQueue::<64>::default();
    let mut pool = CompletionPool::<64>::new()?;
    let mut cancel = VecDeque::with_capacity(32);
    let mut workers = VecDeque::with_capacity(64);
    let mut inputs = VecDeque::with_capacity(64);
    let mut intents = VecDeque::with_capacity(128);
    let mut releases = VecDeque::with_capacity(160);
    let mut waits: [Wait; 5] = std::array::from_fn(|_| Wait::default());
    let mut rejected = [0usize; 3];
    let mut peer_closed = None;
    let mut recovery = None;
    let mut job_id = 0usize;
    // 每筆恰好 256 個位元組，末尾中文字不得被截斷。每輪的首筆和上輪最後一筆必定不同。
    let corpus: [String; 64] = std::array::from_fn(|i| format!("{i:02}{}海", "a".repeat(251)));
    for _ in 0..48 {
        releases.push_back((
            resource(&mut rt, active, CleanupKind::Resource)?,
            (0, Instant::now()),
        ));
    }
    let mut round = 0;
    loop {
        let stamp = || (round, Instant::now());
        if round < 100 {
            if round == 50 {
                // 強制失效不排在滿載的普通輸入之後。宿主確認則仍要依序等候，不能提早宣告結案。
                for _ in 0..63 {
                    releases
                        .push_back((resource(&mut rt, peer, CleanupKind::Subscription)?, stamp()));
                }
                let session = rt.window_mut(peer).unwrap();
                let host = session.host_ticket().unwrap();
                session.begin_close();
                assert!(!session.is_mount_live(peer_mount));
                releases.push_back((host, stamp()));
            }
            for _ in 0..64 {
                let request = rt.next_request_id()?;
                let started = stamp();
                match pool.reserve(request) {
                    Ok(ticket) => {
                        let cleanup = resource(&mut rt, active, CleanupKind::Worker)?;
                        let cancelled = job_id.is_multiple_of(2);
                        if cancelled {
                            cancel.push_back((ticket, started));
                        }
                        workers.push_back((ticket, cleanup, cancelled, started));
                        job_id += 1;
                    }
                    Err(e) => {
                        assert_eq!(e, BricksError::quota("completion.full"));
                        rejected[0] += 1;
                    }
                }
            }
            for (i, value) in corpus.iter().enumerate() {
                let input_at = stamp();
                match field.edit(field.stamp(), value, &mut text) {
                    Ok(changed) => {
                        assert!(changed);
                        inputs.push_back((i, input_at));
                    }
                    Err(e) => {
                        assert_eq!(e, BricksError::quota("text.queue_full"));
                        rejected[1] += 1;
                    }
                }
                let value_raw = (round * 64 + i) as i64;
                let intent = ComponentIntent::ValueProposed {
                    window: active,
                    mount,
                    value_raw,
                };
                let intent_at = stamp();
                match rt.window_mut(active).unwrap().enqueue_intent(intent) {
                    Ok(()) => {
                        intents.push_back((intent, intent_at));
                    }
                    Err(e) => {
                        assert_eq!(e, BricksError::quota("intent.queue_full"));
                        rejected[2] += 1;
                    }
                }
            }
            for _ in 0..16 {
                releases.push_back((resource(&mut rt, active, CleanupKind::Resource)?, stamp()));
            }
        } else if round == 100 {
            recovery = Some(Instant::now());
        }
        let ready = WorkCounts {
            control: cancel.len(),
            completion: workers.len(),
            input: text.pending(),
            dispatch: rt.window(active).unwrap().pending_intent_count(),
            cleanup: releases.len(),
        };
        assert_eq!(ready.input, inputs.len());
        assert_eq!(ready.dispatch, intents.len());
        assert_eq!(ready.completion, pool.occupied());
        if ready == WorkCounts::default() {
            break;
        }
        assert!(round < 110, "待處理工作沒有排空");
        let done = budget.run(ready, |class| {
            match class {
                WorkClass::Control => {
                    let (ticket, started) = cancel.pop_front().unwrap();
                    waits[0].record(round, started);
                    assert!(pool.settle(ticket, Terminal::Cancelled));
                }
                WorkClass::Completion => {
                    let (ticket, cleanup, cancelled, started) = workers.pop_front().unwrap();
                    waits[1].record(round, started);
                    assert_eq!(pool.settle(ticket, Terminal::Completed), !cancelled);
                    assert!(pool.worker_exited(ticket));
                    releases.push_back((cleanup, stamp()));
                }
                WorkClass::Input => {
                    let (i, started) = inputs.pop_front().unwrap();
                    let notice = text.pop().unwrap();
                    waits[2].record(round, started);
                    assert_eq!(notice.text(), corpus[i]);
                    assert_eq!(notice.stamp.revision(), initial + waits[2].count as u64);
                }
                WorkClass::Dispatch => {
                    let (expected, started) = intents.pop_front().unwrap();
                    let delivered = rt.window_mut(active).unwrap().take_intent();
                    waits[3].record(round, started);
                    assert_eq!(delivered, Some(expected));
                }
                WorkClass::Cleanup => {
                    let (ticket, started) = releases.pop_front().unwrap();
                    waits[4].record(round, started);
                    assert!(rt.acknowledge_cleanup(ticket));
                    assert!(!rt.acknowledge_cleanup(ticket));
                }
            }
            true
        });
        if round < 100 {
            assert_eq!(
                done,
                WorkCounts {
                    control: 8,
                    completion: 16,
                    input: 32,
                    dispatch: 32,
                    cleanup: 32
                }
            );
        }
        if round >= 50 && peer_closed.is_none() {
            let peer = rt.window_mut(peer).unwrap();
            assert_eq!(peer.finish_close(), 0);
            if peer.state() == WindowLifecycle::Closed {
                peer_closed = Some(round);
            }
        }
        round += 1;
    }
    assert!(field.edit(field.stamp(), "恢復", &mut text)?);
    assert!(field.can_submit());
    assert_eq!(text.pop().unwrap().text(), "恢復");
    let recovery_ns = recovery.unwrap().elapsed().as_nanos();
    assert_eq!(rejected, [4752, 3168, 3104]);
    assert_eq!(pool.begin_close(), 0);
    assert!(pool.is_closed());
    let session = rt.window(active).unwrap();
    assert_eq!(
        session.close_progress().accepted,
        session.close_progress().delivered
    );
    let host = session.host_ticket().unwrap();
    rt.begin_shutdown();
    assert!(rt.acknowledge_cleanup(host));
    rt.finish_shutdown(None);
    assert_eq!(rt.state(), RuntimeState::Closed);
    assert!(inbox.monitor().report().is_some());
    for (class, wait) in ["control", "completion", "input", "dispatch", "cleanup"]
        .into_iter()
        .zip(&waits)
    {
        wait.report(class);
    }
    println!(
        "[MIX] rejected job={} text={} intent={} offered_each=6400",
        rejected[0], rejected[1], rejected[2]
    );
    println!(
        "[MIX] peer_close_rounds={} recovery_rounds={} recovery_ns={recovery_ns}",
        peer_closed.unwrap() - 50 + 1,
        round - 100
    );
    assert_eq!(
        waits.each_ref().map(|w| w.count),
        [824, 1648, 3232, 3296, 3360]
    );
    assert_eq!(waits.each_ref().map(|w| w.rounds), [3, 3, 1, 3, 4]);
    assert_eq!(peer_closed, Some(53));
    assert_eq!(round, 105);
    Ok(())
}
