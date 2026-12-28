//! 按鈕捕捉、單一交付和關閉時的回歸軌跡。
use bricks_behavior::{ButtonBinding, ComponentIntent, Runtime, RuntimeBudget};
use bricks_testkit::RecordingSink;
use bricks_tokens::{ActionId, BricksError, InputId};

/// <summary>API-12、ARCH-08 同名跨窗、不同執行期與卸載的來源均拒絕，且不能消耗別的有效票。</summary>
#[test]
fn tickets_belong_to_runtime_window_and_mount() -> Result<(), BricksError> {
    let (mut runtime, _inbox) = Runtime::with_host(RuntimeBudget::default(), 2)?;
    let (mut peer, _peer_inbox) = Runtime::with_host(RuntimeBudget::default(), 2)?;
    let a = runtime.create_window()?;
    let b = runtime.create_window()?;
    let c = peer.create_window()?;
    let action = ActionId::try_from(1)?;
    let mut first = ButtonBinding::mount(&mut runtime, a, action)?;
    let mut second = ButtonBinding::mount(&mut runtime, b, action)?;
    let mut third = ButtonBinding::mount(&mut peer, c, action)?;
    use bricks_resolve::{ThemePublisher, ThemeSpec};
    use bricks_tokens::BrandPreset;
    let mut left = ThemePublisher::new(&ThemeSpec::default())?;
    let mut right = ThemePublisher::new(&ThemeSpec::default())?;
    let proposal = left.prepare_spec(&ThemeSpec {
        default_brand: BrandPreset::Clay,
        ..Default::default()
    })?;
    let other_theme = right.prepare_spec(&ThemeSpec::default())?;
    assert!(!right.cancel_prepared(&proposal));
    assert!(left.commit_prepared(other_theme.clone()).is_err());
    left.commit_prepared(proposal)?;
    right.commit_prepared(other_theme)?;
    assert_ne!(
        left.current().snapshot.root.brand,
        right.current().snapshot.root.brand
    );
    let a_button = bricks_components::ButtonSpec::new(first.mount_id(), action, "儲存");
    let b_button = bricks_components::ButtonSpec::new(second.mount_id(), action, "儲存");
    assert_eq!(a_button.label, b_button.label);
    let resource = runtime
        .window_mut(a)
        .unwrap()
        .track_cleanup(bricks_behavior::CleanupKind::Resource)?;
    assert!(!peer.acknowledge_cleanup(resource));
    assert!(runtime.acknowledge_cleanup(resource));
    let id = InputId::try_from(1)?;
    let old = first.capture(id, false)?;
    let valid = second.capture(id, false)?;
    let other = third.capture(id, false)?;
    assert!(first.activate(&mut runtime, valid, false).is_err());
    assert!(second.activate(&mut runtime, old, false).is_err());
    assert!(first.activate(&mut peer, old, false).is_err());
    assert!(first.activate(&mut runtime, other, false).is_err());
    assert!(runtime.window_mut(a).unwrap().unmount(first.mount_id()));
    let mut remount = ButtonBinding::mount(&mut runtime, a, action)?;
    let current = remount.capture(id, false)?;
    assert!(first.activate(&mut runtime, old, false).is_err());
    assert!(remount.activate(&mut runtime, old, false).is_err());
    remount.activate(&mut runtime, current, false)?;
    second.activate(&mut runtime, valid, false)?;
    third.activate(&mut peer, other, false)?;
    for win in [a, b] {
        assert_eq!(runtime.window(win).unwrap().pending_intent_count(), 1);
    }
    assert_eq!(peer.window(c).unwrap().pending_intent_count(), 1);
    Ok(())
}

/// <summary>ARCH-09、11、12 重送、停用及過期結案不能重啟。刻意忽略回傳仍然交付。</summary>
#[test]
fn one_input_one_intent_and_one_terminal() -> Result<(), BricksError> {
    let mut runtime = Runtime::new(RuntimeBudget::default())?;
    let window = runtime.create_window()?;
    let mut button = ButtonBinding::mount(&mut runtime, window, ActionId::try_from(3)?)?;
    let pointer = button.capture(InputId::try_from(1)?, false)?;
    let _ = button.activate(&mut runtime, pointer, false);
    assert!(button.capture(InputId::try_from(2)?, true).is_err());
    assert!(button.capture(InputId::try_from(3)?, false).is_err());
    let mut sink = RecordingSink::with_capacity(3);
    assert_eq!(
        runtime.window_mut(window).unwrap().drain_intents(&mut sink),
        1
    );
    let ComponentIntent::ButtonActivated { request: first, .. } = sink.intents[0] else {
        return Err(BricksError::invalid("test.wrong_intent"));
    };
    assert!(button.settle(first));
    assert!(button.activate(&mut runtime, pointer, false).is_err());
    assert!(button.capture(InputId::try_from(3)?, false).is_err());
    let next = button.capture(InputId::try_from(4)?, false)?;
    let second = button.activate(&mut runtime, next, false)?;
    assert!(!button.settle(first) && button.is_busy());
    assert_eq!(
        runtime.window_mut(window).unwrap().drain_intents(&mut sink),
        1
    );
    assert!(button.settle(second));
    assert!(!button.settle(second));
    let third = button.capture(InputId::try_from(5)?, false)?;
    button.activate(&mut runtime, third, false)?;
    runtime.finish_shutdown(Some(&mut sink));
    assert_eq!(sink.intents.len(), 3);
    assert_eq!(runtime.abandoned_intents_total(), 0);
    Ok(())
}

/// <summary>ARCH-10 失焦、模態遮斷和離開命中區會撤銷捕捉。停用在放開時再次判斷。</summary>
#[test]
fn cancelled_press_or_full_queue_never_leaves_a_busy_slot() -> Result<(), BricksError> {
    let mut runtime = Runtime::new(RuntimeBudget {
        max_intents_per_window: 1,
        ..RuntimeBudget::default()
    })?;
    let w = runtime.create_window()?;
    let mut a = ButtonBinding::mount(&mut runtime, w, ActionId::try_from(1)?)?;
    let mut b = ButtonBinding::mount(&mut runtime, w, ActionId::try_from(2)?)?;
    let mut sink = RecordingSink::with_capacity(8);
    for (index, reason) in ["失焦", "模態", "離開", "停用"].into_iter().enumerate() {
        let serial = index as u64 * 2 + 1;
        let press = a.capture(InputId::try_from(serial)?, false)?;
        if reason != "停用" {
            a.cancel_input();
        }
        assert!(a.activate(&mut runtime, press, reason == "停用").is_err());
        let next = a.capture(InputId::try_from(serial + 1)?, false)?;
        let accepted = a.activate(&mut runtime, next, false)?;
        let extra = b.capture(InputId::try_from(serial)?, false)?;
        assert_eq!(
            b.activate(&mut runtime, extra, false),
            Err(BricksError::quota("intent.queue_full"))
        );
        assert!(!b.is_busy());
        let session = runtime.window_mut(w).unwrap();
        assert_eq!(session.drain_batch(&mut sink, 0), 0);
        assert_eq!(session.drain_batch(&mut sink, 1), 1);
        assert!(a.settle(accepted));
        assert!(b.activate(&mut runtime, extra, false).is_err());
    }
    assert_eq!(sink.intents.len(), 4);
    Ok(())
}

/// <summary>LC-02、INV-04。只剩一個請求號時，舊掛載、滿列和關閉中的輸入都必須把最後一次機會留給有效的按鈕。</summary>
#[test]
fn rejected_input_preserves_the_last_request() -> Result<(), BricksError> {
    use bricks_tokens::{IdAllocator, RequestId};
    for rejection in ["卸載", "滿載", "關閉"] {
        let mut rt = Runtime::with_allocators(
            RuntimeBudget {
                max_windows: 2,
                max_mounts_per_window: 1,
                max_intents_per_window: 1,
                max_diagnostics: 0,
            },
            IdAllocator::new(),
            IdAllocator::new(),
            IdAllocator::new(),
            IdAllocator::starting_at(u64::MAX - 1, u64::MAX),
        )?;
        let window = rt.create_window()?;
        let action = ActionId::try_from(1)?;
        let mut old = ButtonBinding::mount(&mut rt, window, action)?;
        let ticket = old.capture(InputId::try_from(1)?, false)?;
        let event = ComponentIntent::ShortcutTriggered { window, action };
        let session = rt.window_mut(window).unwrap();
        match rejection {
            "卸載" => {
                assert!(session.unmount(old.mount_id()));
            }
            "滿載" => {
                session.enqueue_intent(event)?;
            }
            _ => {
                session.begin_close();
            }
        }
        assert!(old.activate(&mut rt, ticket, false).is_err());
        assert!(!old.is_busy());
        let session = rt.window_mut(window).unwrap();
        if rejection == "滿載" {
            assert_eq!(session.take_intent(), Some(event));
            assert!(session.unmount(old.mount_id()));
        }
        assert_eq!(session.take_intent(), None);
        let next = if rejection == "關閉" {
            rt.create_window()?
        } else {
            window
        };
        let mut live = ButtonBinding::mount(&mut rt, next, action)?;
        assert_ne!(old.mount_id(), live.mount_id());
        let current = live.capture(InputId::try_from(1)?, false)?;
        let last = RequestId::try_from(u64::MAX - 1)?;
        assert_eq!(
            live.activate(&mut rt, current, false),
            Ok(last),
            "{rejection}"
        );
        assert_eq!(
            rt.next_request_id(),
            Err(BricksError::quota("id.exhausted"))
        );
        assert!(live.settle(last));
        let mut sink = RecordingSink::with_capacity(1);
        rt.finish_shutdown(Some(&mut sink));
        assert_eq!(
            sink.intents,
            [ComponentIntent::ButtonActivated {
                window: next,
                mount: live.mount_id(),
                action,
                request: last
            }]
        );
    }
    Ok(())
}

/// <summary>LC-03、API-01。逐一交換最先啟動的來源，檢查忙碌及立即停用兩條分支的實際交付與動作槽。</summary>
#[test]
fn pointer_keyboard_and_assistive_share_one_delivery() -> Result<(), BricksError> {
    use bricks_adapters::iced::{ActivationSource::*, IcedAdapter};
    use bricks_behavior::ActionSlot;
    let sources = [PointerReleaseInside, KeyboardEnterOrSpace, AssistivePress];
    for first in 0..3 {
        for disabled in [false, true] {
            let mut rt = Runtime::new(RuntimeBudget::default())?;
            let window = rt.create_window()?;
            let mount = rt.mount(window, None)?;
            let action = ActionId::try_from(7)?;
            let mut adapter = IcedAdapter::try_new(window)?;
            let mut slot = ActionSlot::new(mount, action);
            let request = rt.next_request_id()?;
            let initial = ComponentIntent::ButtonActivated {
                window,
                mount,
                action,
                request,
            };
            for i in 0..6 {
                let id = if i == 0 {
                    request
                } else {
                    rt.next_request_id()?
                };
                let event = adapter.arbitrate_button_activation(
                    &mut slot,
                    window,
                    id,
                    sources[(first + i) % 3],
                    disabled && i != 0,
                    false,
                )?;
                assert_eq!(event.is_some(), i == 0);
                if let Some(event) = event {
                    rt.window_mut(window).unwrap().enqueue_intent(
                        ComponentIntent::ButtonActivated {
                            window: event.window,
                            mount: event.mount,
                            action: event.action,
                            request: event.request,
                        },
                    )?;
                } else {
                    assert!(!slot.complete(id));
                }
                assert!(slot.is_busy());
            }
            let mut sink = RecordingSink::with_capacity(1);
            assert_eq!(rt.dispatch_guarded(window, &mut sink, 8)?, 1);
            assert_eq!(sink.intents, [initial]);
            assert!(slot.complete(request));
            assert!(!slot.complete(request));
            rt.finish_shutdown(Some(&mut sink));
            assert_eq!(rt.close_progress().delivered, 1);
        }
    }
    Ok(())
}
