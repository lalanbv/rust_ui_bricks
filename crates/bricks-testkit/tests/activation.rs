//! 按鈕捕捉、單一交付和關閉時的回歸軌跡。
use bricks_behavior::{ButtonBinding, ComponentIntent, Runtime, RuntimeBudget};
use bricks_testkit::RecordingSink;
use bricks_tokens::{ActionId, BricksError, InputId};

/// <summary>ARCH-08 同名跨窗、不同執行期與卸載的來源均拒絕，且不能消耗別的有效票。</summary>
#[test]
fn tickets_belong_to_runtime_window_and_mount() -> Result<(), BricksError> {
    let mut runtime = Runtime::new(RuntimeBudget::default())?;
    let mut peer = Runtime::new(RuntimeBudget::default())?;
    let a = runtime.create_window()?;
    let b = runtime.create_window()?;
    let c = peer.create_window()?;
    let action = ActionId::try_from(1)?;
    let mut first = ButtonBinding::mount(&mut runtime, a, action)?;
    let mut second = ButtonBinding::mount(&mut runtime, b, action)?;
    let mut third = ButtonBinding::mount(&mut peer, c, action)?;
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
