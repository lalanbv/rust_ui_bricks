//! ARCH-22 和 FORM-22。從真實型別大小、滿載行為與交付結果核對容量，包含關閉及錯誤分支。
use bricks_behavior::{
    CompletionPool, ComponentIntent, FieldOwnership, FieldValidationState, FormEngine,
    FrozenValues, Runtime, RuntimeBudget, RuntimeState, SnapshotLease, SnapshotPool, TextField,
    TextQueue,
};
use bricks_tokens::{ActionId, BricksError, Diagnostic, ErrorKind, FieldKey, MountId, RequestId};

/// <summary>批次建立獨立表單，刻意重用局部識別以驗證完整票。</summary>
fn make_form<const N: usize>() -> Result<FormEngine<N>, BricksError> {
    let mut form = FormEngine::new(MountId::try_from(1)?);
    for i in 1..=N as u64 {
        form.register_field(
            FieldKey::try_from(i)?,
            MountId::try_from(i + 1)?,
            FieldOwnership::Local,
            true,
        )?;
    }
    Ok(form)
}

/// <summary>四份全部填滿，拒絕第五份後釋放和重用，再測帶未交付快照關窗。</summary>
#[test]
fn full_snapshot_pool_preserves_values_and_reclaims_each_lease() -> Result<(), BricksError> {
    let pool = SnapshotPool::<4, 32>::default();
    let action = ActionId::try_from(7)?;
    let request = RequestId::try_from(9)?;
    let mut forms = [
        make_form()?,
        make_form()?,
        make_form()?,
        make_form()?,
        make_form()?,
    ];
    let [a, b, c, d, e] = &mut forms;
    let data: [String; 32] = std::array::from_fn(|i| format!("{i:02}{}磚", "x".repeat(251)));
    let mut values = [(FieldKey::INVALID, ""); 32];
    for (i, entry) in values.iter_mut().enumerate() {
        *entry = (FieldKey::try_from((i + 1) as u64)?, data[i].as_str());
        assert_eq!(entry.1.len(), 256);
    }
    let first = pool.freeze(a, action, request, &values)?;
    let second = pool.freeze(b, action, request, &values)?;
    let third = pool.freeze(c, action, request, &values)?;
    assert_eq!(pool.occupied(), 3);
    let fourth = pool.freeze(d, action, request, &values)?;
    let peak = pool.occupied();
    assert_eq!(peak, 4);
    assert_eq!(
        pool.freeze(e, action, request, &values).unwrap_err(),
        BricksError::quota("snapshot.full")
    );
    assert!(!e.abort_submission());
    let owned = first.deliver(false)?;
    assert_eq!(pool.occupied(), 3);
    let replacement = pool.freeze(e, action, request, &values)?;
    assert_eq!(pool.begin_close(), 4);
    assert_eq!(pool.begin_close(), 4);
    for lease in [second, third, fourth, replacement] {
        assert_eq!(
            lease.deliver(true).unwrap_err(),
            BricksError::stale("snapshot.closing")
        );
    }
    assert_eq!(pool.occupied(), 0);
    for (key, text) in values {
        assert_eq!(owned.get(key), Some(text));
    }
    assert!(a.complete_review(owned.key())?);
    assert!(pool.freeze(a, action, request, &values).is_err());
    for form in forms.iter_mut() {
        assert!(!form.abort_submission());
    }
    println!(
        "快照 峰值={peak} 欄數={} 每欄={} 資料={} 池大小={} 租約={} 交付值={} 歸還後={}",
        values.len(),
        data[0].len(),
        peak * values.len() * data[0].len(),
        size_of::<SnapshotPool>(),
        size_of::<SnapshotLease<'_, 32>>(),
        size_of::<FrozenValues>(),
        pool.occupied()
    );
    Ok(())
}

/// <summary>缺值、重複、陌生鍵、超長、提早返回與規則失效均可立即重試。警告政策只影響原候選。</summary>
#[test]
fn failed_freeze_never_consumes_a_slot_or_discloses_text() -> Result<(), BricksError> {
    let pool = SnapshotPool::<1, 2>::default();
    let mut form = make_form()?;
    let a = FieldKey::try_from(1)?;
    let b = FieldKey::try_from(2)?;
    let action = ActionId::try_from(1)?;
    let request = RequestId::try_from(1)?;
    let over = format!("{}磚", "a".repeat(254));
    let values = [(a, "敏感樣本"), (b, "")];
    for invalid in [
        &values[..1],
        &[values[0], values[0]],
        &[values[0], (FieldKey::try_from(3)?, "")],
        &[values[0], (b, over.as_str())],
    ] {
        assert!(pool.freeze(&mut form, action, request, invalid).is_err());
        assert_eq!(pool.occupied(), 0);
        assert!(!form.abort_submission());
    }
    assert!(
        SnapshotPool::<0, 2>::default()
            .freeze(&mut form, action, request, &values)
            .is_err()
    );
    let lease = pool.freeze(&mut form, action, request, &values)?;
    assert!(!format!("{lease:?}").contains("敏感樣本"));
    drop(lease);
    assert_eq!(pool.occupied(), 0);
    let mut lease = pool.freeze(&mut form, action, request, &values)?;
    lease.form_mut().bump_rules();
    assert_eq!(
        lease.deliver(true).unwrap_err(),
        BricksError::stale("form.rules_changed")
    );
    let ticket = form.begin_field_validation(a, request)?;
    assert!(form.apply_validation(ticket, FieldValidationState::Warning { code: "check" }));
    let lease = pool.freeze(&mut form, action, request, &values)?;
    assert_eq!(
        lease.deliver(false).unwrap_err(),
        BricksError::invalid("snapshot.confirm_warnings")
    );
    let mut lease = pool.freeze(&mut form, action, request, &values)?;
    lease.form_mut().reorder(&[b, a])?;
    let frozen = lease.deliver(true)?;
    assert!(!format!("{frozen:?}").contains("敏感樣本"));
    assert_eq!(frozen.get(a), Some("敏感樣本"));
    assert_eq!(frozen.get(b), Some(""));
    assert_eq!(frozen.get(FieldKey::try_from(3)?), None);
    assert!(form.complete_review(frozen.key())?);
    assert_eq!(pool.occupied(), 0);
    Ok(())
}

/// <summary>按文件列出的真實容量逐筆驗證前一格、滿額、拒絕與關閉。已接受的內容逐筆核對原順序。</summary>
#[test]
fn production_capacity_edges_and_shutdown() -> Result<(), BricksError> {
    let mut runtime = Runtime::new(RuntimeBudget {
        max_windows: 1,
        max_mounts_per_window: 128,
        max_intents_per_window: 1024,
        max_diagnostics: 512,
    })?;
    let window = runtime.create_window()?;
    let mount = runtime.mount(window, None)?;
    for _ in 1..128 {
        runtime.mount(window, None)?;
    }
    assert!(runtime.mount(window, None).is_err());
    let mut text = TextField::new(mount, FieldOwnership::Local, "")?;
    let mut queue = TextQueue::<64>::default();
    let mut pool = CompletionPool::<1024>::new()?;
    let mut tickets = Vec::with_capacity(1024);
    let intent = |i| ComponentIntent::ValueProposed {
        window,
        mount,
        value_raw: i as i64,
    };
    for i in 0..=1024 {
        let session = runtime
            .window_mut(window)
            .ok_or(BricksError::stale("window"))?;
        let accepted = session.enqueue_intent(intent(i));
        let completion = pool.reserve(RequestId::try_from((i + 1) as u64)?);
        if i < 1024 {
            accepted?;
            tickets.push(completion?);
        } else {
            assert_eq!(accepted, Err(BricksError::quota("intent.queue_full")));
            assert_eq!(completion, Err(BricksError::quota("completion.full")));
        }
        assert_eq!(session.pending_intent_count(), (i + 1).min(1024));
        assert_eq!(pool.occupied(), (i + 1).min(1024));
        if i <= 512 {
            let entry = Diagnostic::new(ErrorKind::InvalidState, "limit", window.raw(), i as u64);
            let logged = runtime.try_record_diagnostic(entry);
            if i < 512 {
                logged?;
            } else {
                assert_eq!(logged, Err(BricksError::quota("diagnostic.full")));
            }
            assert_eq!(runtime.diagnostics().len(), (i + 1).min(512));
        }
        if i <= 64 {
            let edited = text.edit(text.stamp(), &i.to_string(), &mut queue);
            if i < 64 {
                assert!(edited?);
            } else {
                assert_eq!(edited, Err(BricksError::quota("text.queue_full")));
            }
            assert_eq!(queue.pending(), (i + 1).min(64));
        }
    }
    assert_eq!(text.value(), "63");
    assert_eq!(runtime.diagnostic_overflow_count(), 1);
    let session = runtime
        .window_mut(window)
        .ok_or(BricksError::stale("window"))?;
    println!(
        "容量 掛載={} 意圖={} 完成={} 文字={} 診斷={} 完成池大小={} 文字佇列大小={}",
        session.live_mount_count(),
        session.pending_intent_count(),
        pool.occupied(),
        queue.pending(),
        runtime.diagnostics().len(),
        size_of::<CompletionPool<1024>>(),
        size_of::<TextQueue>()
    );
    assert_eq!(pool.begin_close(), 1024);
    for ticket in tickets.into_iter().rev() {
        assert!(pool.worker_exited(ticket));
    }
    assert!(pool.is_closed());
    for i in 0..64 {
        assert_eq!(
            queue
                .pop()
                .ok_or(BricksError::invalid("text.missing"))?
                .text(),
            i.to_string()
        );
    }
    let session = runtime
        .window_mut(window)
        .ok_or(BricksError::stale("window"))?;
    for i in 0..992 {
        assert_eq!(session.take_intent(), Some(intent(i)));
    }
    runtime.finish_shutdown(None);
    assert_eq!(runtime.abandoned_intents_total(), 32);
    assert_eq!(runtime.state(), RuntimeState::Closed);
    assert_eq!(queue.pending(), 0);
    Ok(())
}
