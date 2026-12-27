//! ARCH-07、28、29、30。以手動推進的完成訊息檢查每個中間狀態，不依賴計時或執行緒排程。
use bricks_behavior::{
    CleanupKind, CleanupTicket, CloseProgress, ComponentIntent, HealthState, IntentSink, Runtime,
    RuntimeBudget, RuntimeState, WindowLifecycle, WindowSession,
};
use bricks_testkit::RecordingSink;
use bricks_tokens::{ActionId, BricksError, WindowId};
use std::cell::RefCell;

/// <summary>限制一般意圖容量，以一筆滿載時驗證緊急位置仍獨立存在。</summary>
fn budget() -> RuntimeBudget {
    RuntimeBudget {
        max_windows: 1,
        max_mounts_per_window: 1,
        max_intents_per_window: 1,
        max_diagnostics: 4,
    }
}

/// <summary>找不到預期的視窗即測試失敗。</summary>
fn session(rt: &mut Runtime, id: WindowId) -> Result<&mut WindowSession, BricksError> {
    rt.window_mut(id).ok_or(BricksError::stale("test.window"))
}

/// <summary>實體視窗必須具有獨立的銷毀票。</summary>
fn host(rt: &mut Runtime, id: WindowId) -> Result<CleanupTicket, BricksError> {
    session(rt, id)?
        .host_ticket()
        .ok_or(BricksError::stale("test.host"))
}

/// <summary>已接受的操作在關閉之前填滿一般佇列。</summary>
fn fill(rt: &mut Runtime, id: WindowId) -> Result<ComponentIntent, BricksError> {
    let event = ComponentIntent::ShortcutTriggered {
        window: id,
        action: ActionId::try_from(1)?,
    };
    session(rt, id)?.enqueue_intent(event)?;
    assert_eq!(
        session(rt, id)?.enqueue_intent(event),
        Err(BricksError::quota("intent.queue_full"))
    );
    Ok(event)
}

/// <summary>四種清理的全部 24 種到達順序，最後一項之前不能回收或回報已關閉。</summary>
#[test]
fn every_cleanup_order_blocks_shutdown_until_the_last_ack() -> Result<(), BricksError> {
    let mut cases = 0;
    for order in 0..256usize {
        let indices: [usize; 4] = std::array::from_fn(|i| (order >> (i * 2)) & 3);
        if indices.iter().fold(0, |mask, i| mask | 1 << i) != 15 {
            continue;
        }
        cases += 1;
        let (mut rt, inbox) = Runtime::with_host(budget(), 3)?;
        let monitor = inbox.monitor();
        let w = rt.create_window()?;
        let mount = rt.mount(w, None)?;
        let tickets = [
            host(&mut rt, w)?,
            session(&mut rt, w)?.track_cleanup(CleanupKind::Worker)?,
            session(&mut rt, w)?.track_cleanup(CleanupKind::Subscription)?,
            session(&mut rt, w)?.track_cleanup(CleanupKind::Resource)?,
        ];
        assert!(!rt.acknowledge_cleanup(tickets[0]));
        assert_eq!(
            session(&mut rt, w)?.track_cleanup(CleanupKind::Worker),
            Err(BricksError::quota("cleanup.full"))
        );
        let mut seen = [1usize; 4];
        for index in indices {
            rt.begin_shutdown();
            rt.finish_shutdown(None);
            rt.finish_shutdown(None);
            assert_eq!(rt.state(), RuntimeState::Quiescing);
            assert!(monitor.report().is_none() && inbox.try_take().is_none());
            let s = session(&mut rt, w)?;
            assert_eq!(
                (s.close_generation(), s.state()),
                (1, WindowLifecycle::Closing)
            );
            assert!(!s.is_mount_live(mount));
            assert!(s.track_cleanup(CleanupKind::Worker).is_err());
            assert!(rt.create_window().is_err() && rt.mount(w, None).is_err());
            let p = rt.close_progress();
            assert_eq!([p.hosts, p.workers, p.subscriptions, p.resources], seen);
            assert!(rt.acknowledge_cleanup(tickets[index]));
            assert!(!rt.acknowledge_cleanup(tickets[index]));
            seen[index] = 0;
        }
        rt.finish_shutdown(None);
        assert_eq!(rt.state(), RuntimeState::Closed);
        drop(rt);
        assert!(inbox.try_take().is_none());
        assert!(monitor.report().is_some_and(|r| {
            !r.transferred
                && r.progress == CloseProgress::default()
                && r.state == RuntimeState::Closed
                && r.diagnostic.is_none()
        }));
    }
    assert_eq!(cases, 24);
    Ok(())
}

/// <summary>移交前可以已經在關閉中。滿載時不複製佇列，沒有接收器的回合仍保留未交付意圖。</summary>
#[test]
fn full_queue_moves_once_and_continues_the_original_shutdown() -> Result<(), BricksError> {
    for started in [false, true] {
        let (mut rt, inbox) = Runtime::with_host(budget(), 1)?;
        let w = rt.create_window()?;
        let t = host(&mut rt, w)?;
        let worker = session(&mut rt, w)?.track_cleanup(CleanupKind::Worker)?;
        let event = fill(&mut rt, w)?;
        let mut sink = RecordingSink::with_capacity(2);
        if started {
            rt.finish_shutdown(None);
        }
        drop(rt);
        assert!(inbox.monitor().report().is_none());
        let mut adopted = inbox
            .try_take()
            .ok_or(BricksError::invalid("test.transfer"))?;
        assert!(inbox.try_take().is_none());
        assert_eq!(session(&mut adopted, w)?.close_generation(), 1);
        assert!(adopted.acknowledge_cleanup(t));
        assert!(adopted.acknowledge_cleanup(worker));
        adopted.finish_shutdown(None);
        assert_eq!(adopted.state(), RuntimeState::Quiescing);
        assert_eq!(
            adopted.close_progress(),
            CloseProgress {
                accepted: 1,
                pending: 1,
                ..CloseProgress::default()
            }
        );
        assert!(sink.intents.is_empty());
        adopted.finish_shutdown(Some(&mut sink));
        adopted.finish_shutdown(Some(&mut sink));
        assert_eq!(sink.intents, [event]);
        assert_eq!(
            adopted.close_progress(),
            CloseProgress {
                accepted: 1,
                delivered: 1,
                ..CloseProgress::default()
            }
        );
        drop(adopted);
        assert!(inbox.try_take().is_none());
        assert!(inbox.monitor().report().is_some_and(|r| {
            r.transferred && r.state == RuntimeState::Closed && r.progress.abandoned == 0
        }));
    }
    Ok(())
}

/// <summary>宿主在移交前、移交完成但未取回、取回後停止，三種情況都保留未確認項及拋棄原因。</summary>
#[test]
fn stopped_writer_never_forges_delivery_or_destruction() -> Result<(), BricksError> {
    for timing in 0..3 {
        let (mut rt, inbox) = Runtime::with_host(budget(), 1)?;
        let w = rt.create_window()?;
        let monitor = inbox.monitor();
        let _subscription = session(&mut rt, w)?.track_cleanup(CleanupKind::Subscription)?;
        fill(&mut rt, w)?;
        if timing == 0 {
            drop(inbox);
            drop(rt);
        } else {
            drop(rt);
            if timing == 2 {
                let adopted = inbox
                    .try_take()
                    .ok_or(BricksError::invalid("test.adoption"))?;
                drop(adopted);
            }
            drop(inbox);
        }
        let r = monitor
            .report()
            .ok_or(BricksError::invalid("test.receipt"))?;
        assert_eq!(r.transferred, timing != 0);
        assert_eq!(r.state, RuntimeState::Quiescing);
        assert_eq!(
            r.progress,
            CloseProgress {
                hosts: 1,
                subscriptions: 1,
                abandoned: 1,
                accepted: 1,
                ..CloseProgress::default()
            }
        );
        assert!(
            r.diagnostic
                .is_some_and(|d| { d.code == "runtime.host_unavailable" && d.revision == 1 })
        );
    }
    Ok(())
}

/// <summary>跨執行期、同視窗重用清理槽與視窗換代的舊票均失效，歷史意圖仍納入總計。</summary>
#[test]
fn stale_cleanup_cannot_release_the_next_owner() -> Result<(), BricksError> {
    let (mut rt, _inbox) = Runtime::with_host(budget(), 1)?;
    let (mut other, _receiver) = Runtime::with_host(budget(), 1)?;
    let w = rt.create_window()?;
    let peer = other.create_window()?;
    assert_eq!(w, peer);
    let t = host(&mut rt, w)?;
    let stale = session(&mut rt, w)?.track_cleanup(CleanupKind::Resource)?;
    let current = session(&mut other, peer)?.track_cleanup(CleanupKind::Resource)?;
    other.begin_shutdown();
    assert!(!other.acknowledge_cleanup(t) && !other.acknowledge_cleanup(stale));
    assert!(other.acknowledge_cleanup(current));
    let foreign = host(&mut other, peer)?;
    assert!(other.acknowledge_cleanup(foreign));
    other.finish_shutdown(None);
    assert!(rt.acknowledge_cleanup(stale));
    let live = session(&mut rt, w)?.track_cleanup(CleanupKind::Worker)?;
    assert!(!rt.acknowledge_cleanup(stale));
    fill(&mut rt, w)?;
    let mut sink = RecordingSink::with_capacity(1);
    assert_eq!(rt.dispatch_guarded(w, &mut sink, 1)?, 1);
    session(&mut rt, w)?.finish_close();
    assert!(rt.acknowledge_cleanup(t));
    assert!(rt.create_window().is_err());
    assert!(rt.acknowledge_cleanup(live));
    session(&mut rt, w)?.finish_close();
    let next = rt.create_window()?;
    let own = host(&mut rt, next)?;
    let resource = session(&mut rt, next)?.track_cleanup(CleanupKind::Worker)?;
    rt.begin_shutdown();
    assert!(!rt.acknowledge_cleanup(t) && !rt.acknowledge_cleanup(stale));
    assert_eq!(
        rt.close_progress(),
        CloseProgress {
            hosts: 1,
            workers: 1,
            accepted: 1,
            delivered: 1,
            ..CloseProgress::default()
        }
    );
    assert!(rt.acknowledge_cleanup(own) && rt.acknowledge_cleanup(resource));
    rt.finish_shutdown(None);
    assert_eq!(rt.state(), RuntimeState::Closed);
    Ok(())
}

struct Resource<'a>(i32, &'a RefCell<Vec<i32>>);
impl Drop for Resource<'_> {
    /// <summary>使用負號代表該次取得的唯一釋放。</summary>
    fn drop(&mut self) {
        self.1.borrow_mut().push(-self.0);
    }
}

/// <summary>依次注入三個取得點與發布前失敗。每次都檢查逆序釋放、舊世代保留和重試。</summary>
#[test]
fn construction_failure_leaves_no_new_window() -> Result<(), BricksError> {
    let mut rt = Runtime::new(budget())?;
    let mut prior = rt.create_window()?;
    session(&mut rt, prior)?.finish_close();
    for fail in 1..=4 {
        let trace = RefCell::new(Vec::with_capacity(6));
        let mut rejected = None;
        let attempt = rt.try_create_window(|id| {
            rejected = Some(id);
            let get = |key| {
                if fail == key {
                    return Err(BricksError::resource("test.injected"));
                }
                trace.borrow_mut().push(key);
                Ok(Resource(key, &trace))
            };
            let _first = get(1)?;
            let _second = get(2)?;
            let _third = get(3)?;
            Err::<(), _>(BricksError::resource("test.before_publish"))
        });
        assert!(attempt.is_err());
        let expected: Vec<_> = (1..fail).chain((1..fail).rev().map(|key| -key)).collect();
        assert_eq!(*trace.borrow(), expected);
        let missing = rejected.ok_or(BricksError::invalid("test.missing"))?;
        assert!(rt.window(missing).is_none());
        assert_eq!(session(&mut rt, prior)?.state(), WindowLifecycle::Closed);
        let (next, resource) = rt.try_create_window(Ok)?;
        assert!(next == resource && next != missing);
        prior = next;
        session(&mut rt, prior)?.finish_close();
    }
    let (mut invalid, _) = Runtime::with_host(budget(), usize::MAX)?;
    let reserved = invalid.try_create_window::<()>(|_| panic!("預留失敗不應進入建立者"));
    assert_eq!(reserved, Err(BricksError::quota("runtime.reserve_failed")));
    assert_eq!(invalid.close_progress(), CloseProgress::default());
    Ok(())
}

struct Broken(usize);
impl IntentSink for Broken {
    /// <summary>模擬控制項中斷。已進入業務回呼的操作不可重送。</summary>
    fn dispatch(&mut self, _: ComponentIntent) {
        self.0 += 1;
        panic!("模擬接收器展開");
    }
}

/// <summary>回呼失敗立即隔離，保留尚未交付的尾端，健康視窗仍能接收輸入和交付。</summary>
#[test]
#[cfg_attr(panic = "abort", ignore = "由 verify_core.py 隔離執行並核對中止原因")]
fn receiver_unwind_quarantines_only_the_faulty_window() -> Result<(), BricksError> {
    let (mut rt, inbox) = Runtime::with_host(
        RuntimeBudget {
            max_windows: 2,
            max_intents_per_window: 2,
            ..budget()
        },
        1,
    )?;
    let w = rt.create_window()?;
    let good = rt.create_window()?;
    let node = host(&mut rt, w)?;
    let other = host(&mut rt, good)?;
    let cleanup = session(&mut rt, w)?.track_cleanup(CleanupKind::Subscription)?;
    let mount = rt.mount(w, None)?;
    let event = ComponentIntent::ShortcutTriggered {
        window: w,
        action: ActionId::try_from(1)?,
    };
    let tail = ComponentIntent::ShortcutTriggered {
        window: w,
        action: ActionId::try_from(2)?,
    };
    session(&mut rt, w)?.enqueue_intent(event)?;
    session(&mut rt, w)?.enqueue_intent(tail)?;
    let mut sink = Broken(0);
    assert!(rt.dispatch_guarded(w, &mut sink, 2).is_err());
    assert!(rt.dispatch_guarded(w, &mut sink, 2).is_err());
    let failed = session(&mut rt, w)?;
    assert_eq!(failed.health(), HealthState::Failed);
    assert!(!failed.is_mount_live(mount));
    assert!(failed.enqueue_intent(event).is_err());
    assert_eq!(failed.close_progress().pending, 1);
    assert_eq!(rt.diagnostics().len(), 1);
    assert_eq!(rt.diagnostics()[0].code, "host.dispatch_failed");
    let live = rt.mount(good, None)?;
    let second = ComponentIntent::ValueProposed {
        window: good,
        mount: live,
        value_raw: 5,
    };
    session(&mut rt, good)?.enqueue_intent(second)?;
    let mut recovery = RecordingSink::with_capacity(2);
    assert_eq!(rt.dispatch_guarded(good, &mut recovery, 1)?, 1);
    rt.finish_shutdown(Some(&mut sink));
    assert_eq!(sink.0, 1);
    assert!(rt.recover_pending(good, &mut recovery, 1).is_err());
    assert_eq!(rt.recover_pending(w, &mut recovery, 1)?, 1);
    assert_eq!(rt.recover_pending(w, &mut recovery, 1)?, 0);
    assert_eq!(recovery.intents, [second, tail]);
    for ticket in [node, other, cleanup] {
        assert!(rt.acknowledge_cleanup(ticket));
    }
    rt.finish_shutdown(None);
    assert_eq!(rt.state(), RuntimeState::Closed);
    assert!(
        inbox
            .monitor()
            .report()
            .is_some_and(|r| { r.progress.delivered == 3 && r.progress.accepted == 3 })
    );
    Ok(())
}

/// <summary>區分可恢復輸入錯誤、原生錯誤與可展開失敗。隔離後再次呼叫不進入宿主。</summary>
fn check_host_fault(unwind: bool) -> Result<(), BricksError> {
    let mut rt = Runtime::new(RuntimeBudget::default())?;
    let w = rt.create_window()?;
    let good = rt.create_window()?;
    let bad = BricksError::invalid("test.input");
    assert_eq!(rt.run_host_callback(w, || { Err::<(), _>(bad) }), Err(bad));
    assert_eq!(session(&mut rt, w)?.health(), HealthState::Healthy);
    let result = rt.run_host_callback(w, || {
        if unwind {
            panic!("模擬外部介面展開");
        }
        Err::<(), _>(BricksError::host_failure("test.foreign"))
    });
    let code = if unwind {
        "host.callback_unwind"
    } else {
        "test.foreign"
    };
    assert_eq!(result, Err(BricksError::host_failure(code)));
    assert!(
        rt.run_host_callback::<()>(w, || { panic!("不應再次進入") })
            .is_err()
    );
    assert_eq!(session(&mut rt, w)?.health(), HealthState::Failed);
    assert_eq!(rt.diagnostics().len(), 1);
    assert_eq!(rt.diagnostics()[0].code, "host.callback_failed");
    assert_eq!(rt.run_host_callback(good, || { Ok(42) })?, 42);
    rt.finish_shutdown(None);
    assert_eq!(rt.state(), RuntimeState::Closed);
    Ok(())
}

/// <summary>所有目標都能使用明確的宿主錯誤回報，無須依賴可展開的恐慌。</summary>
#[test]
fn host_faults_have_fixed_diagnostics() -> Result<(), BricksError> {
    check_host_fault(false)
}

/// <summary>可展開時捕捉故障。中止型目標須由獨立實例觀察終止，不能在本實例繼續斷言。</summary>
#[test]
#[cfg_attr(panic = "abort", ignore = "由 verify_core.py 隔離執行並核對中止原因")]
fn host_unwind_has_fixed_diagnostics() -> Result<(), BricksError> {
    check_host_fault(true)
}

/// <summary>不依賴展開。分別在交付第一筆之前、之後報錯。故障視窗由獨立接收器接手，健康視窗照常結案。</summary>
#[test]
fn explicit_host_failure_preserves_only_the_undelivered_tail() -> Result<(), BricksError> {
    for delivered in [0, 1] {
        let (mut rt, inbox) = Runtime::with_host(
            RuntimeBudget {
                max_windows: 2,
                max_intents_per_window: 2,
                ..budget()
            },
            1,
        )?;
        let failed = rt.create_window()?;
        let live = rt.create_window()?;
        let failed_ticket = host(&mut rt, failed)?;
        let live_ticket = host(&mut rt, live)?;
        let worker = session(&mut rt, failed)?.track_cleanup(CleanupKind::Worker)?;
        let first = ComponentIntent::ShortcutTriggered {
            window: failed,
            action: ActionId::try_from(1)?,
        };
        let last = ComponentIntent::ShortcutTriggered {
            window: failed,
            action: ActionId::try_from(2)?,
        };
        let healthy = ComponentIntent::ShortcutTriggered {
            window: live,
            action: ActionId::try_from(3)?,
        };
        for item in [first, last] {
            session(&mut rt, failed)?.enqueue_intent(item)?;
        }
        let mut original = RecordingSink::with_capacity(2);
        assert_eq!(
            rt.dispatch_guarded(failed, &mut original, delivered)?,
            delivered
        );
        let fault = BricksError::host_failure("test.offline");
        assert_eq!(
            rt.run_host_callback(failed, || { Err::<(), _>(fault) }),
            Err(fault)
        );
        assert!(rt.dispatch_guarded(failed, &mut original, 2).is_err());
        assert_eq!(original.intents, [first, last][..delivered]);
        assert_eq!(session(&mut rt, failed)?.health(), HealthState::Failed);
        // 失敗後才加入另一視窗的操作，檢查全域關閉不會重送或清掉被隔離的尾端。
        session(&mut rt, live)?.enqueue_intent(healthy)?;
        let mut normal = RecordingSink::with_capacity(1);
        rt.finish_shutdown(Some(&mut normal));
        assert_eq!(normal.intents, [healthy]);
        assert_eq!(rt.close_progress().pending, 2 - delivered);
        assert!(rt.acknowledge_cleanup(failed_ticket));
        assert!(rt.acknowledge_cleanup(live_ticket));
        let mut recovery = RecordingSink::with_capacity(2);
        assert_eq!(rt.recover_pending(failed, &mut recovery, 2)?, 2 - delivered);
        assert_eq!(rt.recover_pending(failed, &mut recovery, 2)?, 0);
        assert_eq!(recovery.intents, [first, last][delivered..]);
        rt.finish_shutdown(None);
        assert_eq!(rt.state(), RuntimeState::Quiescing);
        assert!(inbox.monitor().report().is_none());
        assert!(rt.acknowledge_cleanup(worker));
        rt.finish_shutdown(None);
        assert_eq!(rt.state(), RuntimeState::Closed);
        assert_eq!(
            inbox.monitor().report().map(|r| r.progress),
            Some(CloseProgress {
                accepted: 3,
                delivered: 3,
                ..CloseProgress::default()
            })
        );
    }
    Ok(())
}

/// <summary>關閉時同一接收器跨窗共用。首次展開必須立即返回，避免第二扇視窗也遭同一故障污染。</summary>
#[test]
#[cfg_attr(panic = "abort", ignore = "由 verify_core.py 隔離執行並核對中止原因")]
fn shutdown_stops_using_a_faulty_shared_receiver() -> Result<(), BricksError> {
    let (mut rt, inbox) = Runtime::with_host(
        RuntimeBudget {
            max_windows: 2,
            ..budget()
        },
        0,
    )?;
    let bad = rt.create_window()?;
    let good = rt.create_window()?;
    let a = host(&mut rt, bad)?;
    let b = host(&mut rt, good)?;
    fill(&mut rt, bad)?;
    let expected = fill(&mut rt, good)?;
    let mut broken = Broken(0);
    rt.finish_shutdown(Some(&mut broken));
    assert_eq!(broken.0, 1);
    assert_eq!(session(&mut rt, good)?.health(), HealthState::Healthy);
    assert_eq!(rt.close_progress().pending, 1);
    assert!(rt.acknowledge_cleanup(a) && rt.acknowledge_cleanup(b));
    let mut fresh = RecordingSink::with_capacity(1);
    rt.finish_shutdown(Some(&mut fresh));
    assert_eq!(fresh.intents, [expected]);
    assert_eq!(rt.state(), RuntimeState::Closed);
    assert!(
        inbox
            .monitor()
            .report()
            .is_some_and(|r| r.progress.delivered == 2)
    );
    Ok(())
}
