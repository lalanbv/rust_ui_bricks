//! 各視窗獨立關閉、回收與整體關閉共用同一份未交付計數。
use bricks_behavior::{ComponentIntent, Runtime, RuntimeBudget, RuntimeState};
use bricks_tokens::*;

/// <summary>同一個槽位關閉、換代、再關閉，三代未交付的意圖必須各自只計一次。</summary>
#[test]
fn closed_window_counts_survive_reuse() -> Result<(), BricksError> {
    let mut rt = Runtime::new(RuntimeBudget {
        max_windows: 1,
        max_mounts_per_window: 1,
        max_intents_per_window: 3,
        max_diagnostics: 2,
    })?;
    let mut count = 0;
    for size in 1..=3 {
        let w = rt.create_window()?;
        let m = rt.mount(w, None)?;
        assert_eq!(rt.abandoned_intents_total(), count);
        let session = rt.window_mut(w).ok_or(BricksError::stale("missing"))?;
        for n in 0..size {
            session.enqueue_intent(ComponentIntent::ValueProposed {
                window: w,
                mount: m,
                value_raw: n as i64,
            })?;
        }
        if size != 3 {
            assert_eq!(session.finish_close(), size);
            assert_eq!(session.finish_close(), 0);
            count += size;
            assert_eq!(rt.abandoned_intents_total(), count);
        }
    }
    rt.finish_shutdown(None);
    rt.finish_shutdown(None);
    assert_eq!(rt.abandoned_intents_total(), 6);
    assert_eq!(rt.diagnostic_overflow_count(), 1);
    assert_eq!(
        rt.diagnostics()
            .iter()
            .map(|d| d.revision)
            .collect::<Vec<_>>(),
        [1, 2]
    );
    Ok(())
}

/// <summary>診斷容量的前一筆、最後一筆及拒絕分支。低容量不能阻擋清理，也不能流失既有樣本。</summary>
#[test]
fn diagnostic_boundaries_and_shutdown() -> Result<(), BricksError> {
    for capacity in [0, 1, 2, 64] {
        let mut rt = Runtime::new(RuntimeBudget {
            max_diagnostics: capacity,
            ..RuntimeBudget::default()
        })?;
        let w = rt.create_window()?;
        let event = ComponentIntent::ShortcutTriggered {
            window: w,
            action: ActionId::try_from(1)?,
        };
        rt.window_mut(w)
            .ok_or(BricksError::stale("window"))?
            .enqueue_intent(event)?;
        for n in 0..=capacity {
            let diag = Diagnostic::new(ErrorKind::InvalidState, "test.boundary", w.raw(), n as u64);
            let result = rt.try_record_diagnostic(diag);
            if n < capacity {
                result?;
            } else {
                assert_eq!(result, Err(BricksError::quota("diagnostic.full")));
            }
            assert_eq!(rt.diagnostics().len(), capacity.min(n + 1));
        }
        assert_eq!(rt.diagnostic_overflow_count(), 1);
        rt.finish_shutdown(None);
        rt.finish_shutdown(None);
        assert_eq!(rt.diagnostic_overflow_count(), 2);
        assert_eq!(rt.abandoned_intents_total(), 1);
        assert_eq!(rt.state(), RuntimeState::Closed);
        assert!(
            rt.diagnostics()
                .iter()
                .enumerate()
                .all(|(i, d)| d.code == "test.boundary" && d.revision == i as u64)
        );
    }
    Ok(())
}

/// <summary>每種識別最後兩個合法值都要成功，下一次與再次嘗試均明確失敗。</summary>
fn exhaust<T: BricksId>() -> Result<(), BricksError> {
    let mut ids = IdAllocator::starting_at(u64::MAX - 2, u64::MAX);
    assert_eq!(ids.remaining(), 2);
    for raw in [u64::MAX - 2, u64::MAX - 1] {
        let id = ids.next_id::<T>()?;
        assert_eq!(id.raw_id(), raw);
        assert!(id.is_valid_id() && id != T::INVALID && id != T::SENTINEL);
    }
    for _ in 0..2 {
        assert_eq!(ids.next_id::<T>(), Err(BricksError::quota("id.exhausted")));
        assert_eq!(ids.remaining(), 0);
    }
    Ok(())
}

/// <summary>LC-09。按宣告逐一測試二十七種識別。包含不同子系統的掛載、輸入、版本與資產鍵。</summary>
#[test]
fn every_id_rejects_sentinel_and_wraparound() -> Result<(), BricksError> {
    exhaust::<RuntimeId>()?;
    exhaust::<WindowId>()?;
    exhaust::<MountId>()?;
    exhaust::<ScopeId>()?;
    exhaust::<PublicationId>()?;
    exhaust::<EnvironmentRevision>()?;
    exhaust::<RequestId>()?;
    exhaust::<PageId>()?;
    exhaust::<ActionId>()?;
    exhaust::<CollectionId>()?;
    exhaust::<RowIncarnation>()?;
    exhaust::<OverlayId>()?;
    exhaust::<OpenIncarnation>()?;
    exhaust::<GeometryRevision>()?;
    exhaust::<DismissGeneration>()?;
    exhaust::<InputId>()?;
    exhaust::<PointerSerial>()?;
    exhaust::<ManipulationId>()?;
    exhaust::<FieldKey>()?;
    exhaust::<NotificationId>()?;
    exhaust::<CollectionRevision>()?;
    exhaust::<ImageAssetId>()?;
    exhaust::<ZoneId>()?;
    exhaust::<BlockId>()?;
    exhaust::<LayoutRevision>()?;
    exhaust::<CommandId>()?;
    exhaust::<UploadFileId>()
}

/// <summary>API-10、最後一個視窗與掛載耗盡時，仍允許讀取、取消、清理及查詢原紀錄。重用失敗不能提前轉移帳目。</summary>
#[test]
fn failed_reuse_preserves_old_window_until_shutdown() -> Result<(), BricksError> {
    use bricks_behavior::{CompletionPool, Terminal};
    let last = IdAllocator::starting_at(u64::MAX - 1, u64::MAX);
    let mut rt = Runtime::with_allocators(RuntimeBudget::default(), last, last, last, last)?;
    let mut pool = CompletionPool::<1>::new()?;
    let w = rt.create_window()?;
    let m = rt.mount(w, None)?;
    let request = rt.next_request_id()?;
    let ticket = pool.reserve(request)?;
    assert!(rt.next_request_id().is_err() && rt.mount(w, None).is_err());
    let win = rt.window_mut(w).ok_or(BricksError::stale("window"))?;
    assert!(win.is_mount_live(m));
    win.enqueue_intent(ComponentIntent::ValueProposed {
        window: w,
        mount: m,
        value_raw: 1,
    })?;
    win.finish_close();
    assert!(pool.settle(ticket, Terminal::Cancelled));
    assert!(pool.worker_exited(ticket));
    assert_eq!(pool.occupied(), 0);
    assert!(rt.create_window().is_err());
    assert_eq!(rt.abandoned_intents_total(), 1);
    assert!(rt.diagnostics().is_empty());
    assert!(
        rt.window(w)
            .is_some_and(|old| old.abandoned_intent_count() == 1)
    );
    rt.finish_shutdown(None);
    assert_eq!(rt.abandoned_intents_total(), 1);
    assert_eq!(rt.diagnostics().len(), 1);
    assert_eq!(rt.diagnostics()[0].subject_id, w.raw());
    Ok(())
}

/// <summary>LC-02。直接傳入複製或倒退的配置器時，舊掛載號既不能和存活者衝突，也不能復活已卸載的來源。</summary>
#[test]
fn rewound_allocator_cannot_resurrect_a_mount() -> Result<(), BricksError> {
    let mut rt = Runtime::new(RuntimeBudget::default())?;
    let w = rt.create_window()?;
    let first = rt.mount(w, None)?;
    let session = rt.window_mut(w).unwrap();
    for live in [true, false] {
        if !live {
            assert!(session.unmount(first));
        }
        let mut replay = IdAllocator::new();
        assert!(session.mount(&mut replay, None).is_err());
        assert_eq!(session.live_mount_count(), usize::from(live));
        assert_eq!(session.is_mount_live(first), live);
    }
    let current = rt.mount(w, None)?;
    assert!(current > first);
    let session = rt.window_mut(w).unwrap();
    assert!(
        session
            .enqueue_intent(ComponentIntent::ValueProposed {
                window: w,
                mount: first,
                value_raw: 5
            })
            .is_err()
    );
    assert_eq!(session.pending_intent_count(), 0);
    assert!(session.is_mount_live(current));
    Ok(())
}

/// <summary>直接掛載之後切回根配置器只跳過已用前綴。滿表或外部識別碰頂不能耗盡其他視窗的額度。</summary>
#[test]
fn switching_mount_allocators_preserves_the_root_quota() -> Result<(), BricksError> {
    let mut rt = Runtime::new(RuntimeBudget::default())?;
    let a = rt.create_window()?;
    let b = rt.create_window()?;
    let mut external = IdAllocator::starting_at(99, u64::MAX);
    let foreign = rt.window_mut(a).unwrap().mount(&mut external, None)?;
    let next = rt.mount(a, None)?;
    assert_eq!(next.raw(), foreign.raw() + 1);
    let mut limit = IdAllocator::starting_at(u64::MAX - 1, u64::MAX);
    rt.window_mut(a).unwrap().mount(&mut limit, None)?;
    assert_eq!(rt.mount(a, None), Err(BricksError::quota("id.exhausted")));
    assert_eq!(rt.mount(b, None)?.raw(), next.raw() + 1);
    Ok(())
}
