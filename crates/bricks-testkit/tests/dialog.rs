//! ARCH-26、API-05、API-15。舊回呼、第三方來源、離場和焦點交接各自有獨立的失效邊界。
use bricks_behavior::{FocusManager, FocusModality};
use bricks_tokens::{BricksError, MountId, OverlayId};

/// <summary>下層先關閉時，原本已在上層第二個動作的焦點不能跳回第一個動作。</summary>
#[test]
fn lower_trap_does_not_steal_focus() -> Result<(), BricksError> {
    let mut focus = FocusManager::<5, 3>::new();
    let a = OverlayId::try_from(1)?;
    let b = OverlayId::try_from(2)?;
    let root = MountId::try_from(1)?;
    let first = MountId::try_from(2)?;
    let confirm = MountId::try_from(3)?;
    let cancel = MountId::try_from(4)?;
    focus.register(root, None, None, 0, false)?;
    focus.register(first, None, Some(a), 0, false)?;
    focus.register(cancel, None, Some(b), 0, false)?;
    focus.register(confirm, None, Some(b), 0, false)?;
    focus.focus(root, FocusModality::Keyboard);
    assert_eq!(focus.push_trap(a, None)?, Some(first));
    assert_eq!(focus.push_trap(b, None)?, Some(cancel));
    assert!(focus.focus(confirm, FocusModality::Keyboard));
    assert_eq!(focus.pop_trap(a), Some(confirm));
    assert_eq!(focus.focused(), Some(confirm));
    assert!(focus.is_focus_visible(confirm));
    assert_eq!(focus.pop_trap(b), Some(root));
    assert!(focus.is_inert(first));
    assert!(focus.is_inert(confirm));
    assert_eq!(focus.step_tab(true), Some(root));
    Ok(())
}

use bricks_behavior::{
    DismissPolicy, DismissReason, FocusScope, LayerClass, Modality, OpenOverlayRequest,
    OverlayKind, ScrollPolicy, overlay::dialog::*,
};
use bricks_tokens::{GeometryRevision, InputId, PointerSerial, ScopeId};

/// <summary>兩個來源可以在同一視窗開啟內容，測試使用獨立的觸發掛載。</summary>
fn request(id: u64, intercept: bool) -> Result<OpenOverlayRequest, BricksError> {
    Ok(OpenOverlayRequest {
        overlay_id: OverlayId::try_from(id)?,
        source_scope: Some(ScopeId::try_from(id)?),
        trigger_mount: Some(MountId::try_from(id + 100)?),
        kind: OverlayKind::Dialog,
        modality: Modality::Modal,
        focus_scope: FocusScope::Trap,
        dismiss: DismissPolicy {
            escape: true,
            outside_pointer: true,
            interceptable: intercept,
        },
        scroll: ScrollPolicy::BlockBackground,
        layer: LayerClass::Dialog,
        opening_input: Some(InputId::try_from(1)?),
        geometry_revision: GeometryRevision::try_from(1)?,
    })
}

/// <summary>只有定位與互動都就緒才能對外取得關閉資格。</summary>
fn open<const N: usize>(
    s: &mut DialogStack<u32, N>,
    req: OpenOverlayRequest,
) -> Result<DialogTicket, BricksError> {
    let t = s.prepare(req)?;
    assert!(s.positioned(t, req.geometry_revision));
    assert!(s.activate(t));
    Ok(t)
}

/// <summary>第二筆獨立輸入。開啟那一筆仍在冒泡時不得接受。</summary>
fn escape() -> Result<DialogDismiss, BricksError> {
    Ok(DialogDismiss {
        reason: DismissReason::Escape,
        input: Some(InputId::try_from(2)?),
        geometry: GeometryRevision::try_from(1)?,
        pointer: None,
        composing: false,
    })
}

/// <summary>不公開未完成的定位。建立失敗、來源消失和視窗關閉不冒充成功關閉。</summary>
#[test]
fn staging_and_quota_do_not_touch_the_owner() -> Result<(), BricksError> {
    let mut s = DialogStack::<u32, 2>::new()?;
    let a = open(&mut s, request(1, false)?)?;
    let b = s.prepare(request(2, false)?)?;
    assert_eq!(s.phase(b), Some(DialogPhase::Preparing));
    assert!(!s.activate(b));
    assert!(!s.positioned(b, GeometryRevision::try_from(2)?));
    assert_eq!(
        s.prepare(request(3, true)?),
        Err(BricksError::quota("dialog.full"))
    );
    assert!(s.accepts(a) && !s.accepts(b));
    assert_eq!((s.depth(), s.locks(), s.occupied()), (1, 1, 2));
    assert!(s.positioned(b, GeometryRevision::try_from(1)?));
    assert!(s.force(b));
    assert!(!s.activate(b));
    assert!(!s.released(b, ReleaseRoute::Exit));
    assert!(s.released(b, ReleaseRoute::Forced));
    assert_eq!(
        s.phase(b),
        Some(DialogPhase::Closed(CloseStatus::NeverOpened))
    );
    assert!(s.accepts(a));
    s.shutdown();
    s.shutdown();
    assert!(!s.accepts(a) && s.take_focus(a, true).is_none());
    assert_eq!((s.depth(), s.locks(), s.occupied()), (0, 0, 1));
    assert!(s.prepare(request(2, false)?).is_err());
    assert!(s.released(a, ReleaseRoute::Forced));
    assert_eq!(s.occupied(), 0);
    Ok(())
}

/// <summary>乙先離開，焦點與捲動鎖只交接一次。卸載甲不會取消乙的退場或交付。</summary>
#[test]
fn source_unmount_only_retires_its_own_generation() -> Result<(), BricksError> {
    let mut s = DialogStack::<u32, 3>::new()?;
    let a = open(&mut s, request(1, false)?)?;
    let b = open(&mut s, request(2, false)?)?;
    assert_eq!(s.request(a, escape()?, 0)?, DismissOutcome::Ignored);
    assert_eq!(s.request(b, escape()?, 42)?, DismissOutcome::Accepted);
    assert!(!s.accepts(b) && !s.accepts(a));
    assert_eq!((s.depth(), s.locks()), (2, 2));
    assert!(!s.handoff(b));
    assert_eq!(s.take_intent(b).map(|i| i.value), Some(42));
    assert!(s.take_intent(b).is_none() && s.handoff(b));
    assert!(s.accepts(a));
    let plan = s
        .take_focus(b, true)
        .ok_or_else(|| BricksError::invalid("test.focus"))?;
    assert_eq!(plan.destination, Some(a));
    assert_eq!(plan.trigger, request(2, false)?.trigger_mount);
    assert!(s.take_focus(b, true).is_none() && !s.handoff(b));
    assert_eq!((s.depth(), s.locks()), (1, 1));
    assert_eq!(s.force_scope(ScopeId::try_from(1)?), 1);
    assert_eq!(s.force_scope(ScopeId::try_from(1)?), 0);
    assert!(s.take_intent(a).is_none());
    assert!(
        s.take_focus(a, true)
            .is_some_and(|f| f.destination.is_none())
    );
    assert!(s.released(a, ReleaseRoute::Forced));
    assert_eq!(s.phase(b), Some(DialogPhase::Exiting));
    let fresh = open(&mut s, request(2, false)?)?;
    assert_ne!(fresh, b);
    assert!(s.released(b, ReleaseRoute::Exit));
    assert!(!s.released(b, ReleaseRoute::Exit) && !s.force(b));
    assert!(s.accepts(fresh) && s.take_focus(b, true).is_none());
    assert_eq!((s.depth(), s.locks(), s.occupied()), (1, 1, 1));
    Ok(())
}

/// <summary>LC-26。接受一般關閉後強制卸載，涵蓋取走意圖、交接、清理與舊動畫交錯。</summary>
#[test]
fn force_keeps_exactly_one_accepted_intent_until_consumed() -> Result<(), BricksError> {
    for before in 0..=2 {
        let mut s = DialogStack::<u32, 1>::new()?;
        let req = request(1, false)?;
        let t = open(&mut s, req)?;
        assert_eq!(s.request(t, escape()?, 900)?, DismissOutcome::Accepted);
        assert_eq!(s.request(t, escape()?, 901)?, DismissOutcome::Ignored);
        if before > 0 {
            assert_eq!(s.take_intent(t).map(|i| i.value), Some(900));
        }
        if before > 1 {
            assert!(s.handoff(t));
        }
        assert!(s.force(t));
        assert!(!s.force(t));
        assert!(!s.released(t, ReleaseRoute::Exit));
        assert!(s.released(t, ReleaseRoute::Forced));
        if before == 0 {
            assert_eq!(s.occupied(), 1);
            assert_eq!(s.prepare(req), Err(BricksError::quota("dialog.full")));
            assert_eq!(s.take_intent(t).map(|i| i.value), Some(900));
        }
        assert!(s.take_intent(t).is_none());
        assert_eq!(
            s.phase(t),
            Some(DialogPhase::Closed(CloseStatus::CloseCompleted))
        );
        let fresh = open(&mut s, req)?;
        assert!(s.phase(t).is_none());
        assert!(!s.force(t) && !s.released(t, ReleaseRoute::Exit));
        assert!(s.take_focus(t, true).is_none() && s.accepts(fresh));
    }
    Ok(())
}

/// <summary>攔截被拒再請求、跨窗同號及強制卸載後的回覆，均不能改變其他決定。</summary>
#[test]
fn intercept_checks_window_incarnation_and_request() -> Result<(), BricksError> {
    let mut s = DialogStack::<u32, 3>::new()?;
    let mut other = DialogStack::<u32, 3>::new()?;
    let req = request(1, true)?;
    let a = open(&mut s, req)?;
    let b = open(&mut other, req)?;
    assert_eq!(a.open(), b.open());
    assert_ne!(a, b);
    let DismissOutcome::Pending(first) = s.request(a, escape()?, 10)? else {
        return Err(BricksError::invalid("test.decision"));
    };
    let DismissOutcome::Pending(peer) = other.request(b, escape()?, 100)? else {
        return Err(BricksError::invalid("test.peer"));
    };
    assert!(s.accepts(a) && s.take_intent(a).is_none());
    assert_eq!(s.request(a, escape()?, 11)?, DismissOutcome::Ignored);
    assert!(!s.resolve(peer, true) && !other.resolve(first, true));
    assert!(s.resolve(first, false));
    assert_eq!(s.request(a, escape()?, 11)?, DismissOutcome::Ignored);
    let next = DialogDismiss {
        input: Some(InputId::try_from(3)?),
        ..escape()?
    };
    let DismissOutcome::Pending(second) = s.request(a, next, 20)? else {
        return Err(BricksError::invalid("test.second"));
    };
    assert_ne!(first.generation(), second.generation());
    assert!(!s.resolve(first, true) && s.resolve(second, true));
    assert!(!s.resolve(second, true));
    assert_eq!(s.take_intent(a).map(|i| i.value), Some(20));
    assert!(s.handoff(a));
    let new = open(&mut s, req)?;
    assert!(s.take_focus(a, true).is_none());
    assert!(s.released(a, ReleaseRoute::Exit) && s.accepts(new));
    assert!(!s.resolve(second, false));
    assert!(other.force(b) && !other.resolve(peer, true));
    assert!(other.take_intent(b).is_none());
    Ok(())
}

/// <summary>按下後經過內容、過期幾何及開啟輸入冒泡都不得留下可重播的指標資格。</summary>
#[test]
fn backdrop_capture_is_consumed_by_rejected_release() -> Result<(), BricksError> {
    let mut s = DialogStack::<u32, 2>::new()?;
    let a = open(&mut s, request(1, false)?)?;
    let serial = PointerSerial::try_from(7)?;
    let click = DialogDismiss {
        reason: DismissReason::BackdropClick,
        pointer: Some(serial),
        ..escape()?
    };
    assert!(s.backdrop(a, Some(serial)) && s.backdrop(a, None));
    assert_eq!(s.request(a, click, 0)?, DismissOutcome::Ignored);
    for bad in [
        DialogDismiss {
            geometry: GeometryRevision::try_from(3)?,
            ..click
        },
        DialogDismiss {
            input: Some(InputId::try_from(1)?),
            ..click
        },
    ] {
        assert!(s.backdrop(a, Some(serial)));
        assert_eq!(s.request(a, bad, 0)?, DismissOutcome::Ignored);
        assert_eq!(s.request(a, click, 0)?, DismissOutcome::Ignored);
    }
    assert_eq!(
        s.request(
            a,
            DialogDismiss {
                composing: true,
                ..escape()?
            },
            0
        )?,
        DismissOutcome::Ignored
    );
    assert!(s.backdrop(a, Some(serial)));
    assert_eq!(s.request(a, click, 33)?, DismissOutcome::Accepted);
    assert_eq!(s.take_intent(a).map(|i| i.value), Some(33));
    assert!(s.handoff(a) && s.take_focus(a, false).is_none());
    assert!(s.take_focus(a, true).is_none());
    Ok(())
}

/// <summary>跨越版次和上層模態整個壽命的舊指標放開不能關閉底層，退出鍵與幾何無關。</summary>
#[test]
fn old_pointer_cannot_cross_relayout_or_higher_modal() -> Result<(), BricksError> {
    let mut s = DialogStack::<u32, 2>::new()?;
    let a = open(&mut s, request(1, false)?)?;
    let serial = PointerSerial::try_from(5)?;
    let revision = GeometryRevision::try_from(2)?;
    let click = DialogDismiss {
        reason: DismissReason::BackdropClick,
        pointer: Some(serial),
        geometry: revision,
        ..escape()?
    };
    assert!(s.backdrop(a, Some(serial)));
    assert!(s.advance_geometry(a, revision));
    assert!(!s.advance_geometry(a, GeometryRevision::try_from(1)?));
    assert_eq!(s.request(a, click, 1)?, DismissOutcome::Ignored);
    assert!(s.backdrop(a, Some(serial)));
    let b = open(&mut s, request(2, false)?)?;
    assert!(!s.backdrop(a, Some(serial)));
    assert!(s.force(b) && s.released(b, ReleaseRoute::Forced));
    assert_eq!(s.request(a, click, 1)?, DismissOutcome::Ignored);
    assert_eq!(s.request(a, escape()?, 3)?, DismissOutcome::Accepted);
    assert_eq!(s.take_intent(a).map(|i| i.value), Some(3));
    Ok(())
}

/// <summary>非頂層先收到程式關閉。無論哪個退場先完成，都不能多交接或清除另一層的鎖。</summary>
#[test]
fn independent_exit_order_does_not_disturb_a_new_peer() -> Result<(), BricksError> {
    for reverse in [true, false] {
        let mut s = DialogStack::<u32, 3>::new()?;
        let a = open(&mut s, request(1, false)?)?;
        let b = open(&mut s, request(2, false)?)?;
        let program = DialogDismiss {
            reason: DismissReason::Programmatic,
            ..escape()?
        };
        assert_eq!(s.request(a, program, 1)?, DismissOutcome::Accepted);
        assert!(s.take_intent(a).is_some() && s.handoff(a));
        assert!(s.accepts(b) && s.take_focus(a, true).is_none());
        assert_eq!((s.depth(), s.locks()), (1, 1));
        assert_eq!(s.request(b, program, 2)?, DismissOutcome::Accepted);
        assert!(s.take_intent(b).is_some() && s.handoff(b));
        let c = open(&mut s, request(1, false)?)?;
        assert!(s.take_focus(b, true).is_none());
        for key in if reverse { [b, a] } else { [a, b] } {
            assert!(s.awaits_exit(key) && s.released(key, ReleaseRoute::Exit));
            assert!(!s.awaits_exit(key) && !s.released(key, ReleaseRoute::Exit));
            assert_eq!((s.depth(), s.locks()), (1, 1));
            assert!(s.accepts(c));
        }
    }
    Ok(())
}

/// <summary>同步彈層也不能在上層模態或攔截生效期間偷記下層手勢，之後再使用該序號。</summary>
#[test]
fn synchronous_backdrop_does_not_retain_blocked_down() -> Result<(), BricksError> {
    let mut arbiter = bricks_behavior::overlay::OverlayArbiter::<2>::new();
    let a = arbiter.open(request(1, true)?)?;
    let b = arbiter.open(request(2, false)?)?;
    let serial = PointerSerial::try_from(9)?;
    let geometry = GeometryRevision::try_from(1)?;
    assert!(!arbiter.record_backdrop_down(a, serial));
    assert!(arbiter.request_dismiss(
        b,
        DismissReason::ForceUnmount,
        None,
        None,
        geometry,
        false
    )?);
    assert!(!arbiter.request_dismiss(a, DismissReason::Escape, None, None, geometry, false)?);
    assert!(!arbiter.record_backdrop_down(a, serial));
    let pending = arbiter
        .top()
        .ok_or_else(|| BricksError::invalid("test.none"))?
        .dismiss_generation;
    assert!(arbiter.resolve_pending_dismiss_checked(a, pending, false));
    assert!(!arbiter.request_dismiss(
        a,
        DismissReason::BackdropClick,
        None,
        Some(serial),
        geometry,
        false
    )?);
    assert!(!arbiter.top().is_some_and(|r| r.close_pending));
    assert!(arbiter.record_backdrop_down(a, serial));
    Ok(())
}

/// <summary>LC-11、API-06。同一攔截的相反決定不得生效。兩種首次決定都可繼續強制銷毀，清理及交付各自一次。</summary>
#[test]
fn conflicting_decisions_never_block_forced_destruction() -> Result<(), BricksError> {
    for allowed in [true, false] {
        let mut dialogs = DialogStack::<u32, 1>::new()?;
        let dialog = open(&mut dialogs, request(1, true)?)?;
        let DismissOutcome::Pending(key) = dialogs.request(dialog, escape()?, 93)? else {
            return Err(BricksError::invalid("test.intercept"));
        };
        assert!(dialogs.resolve(key, allowed));
        assert!(!dialogs.resolve(key, !allowed));
        assert!(dialogs.force(dialog));
        assert!(!dialogs.resolve(key, true));
        assert_eq!(
            dialogs.take_intent(dialog).map(|it| it.value),
            allowed.then_some(93)
        );
        assert!(dialogs.take_intent(dialog).is_none());
        assert!(dialogs.released(dialog, ReleaseRoute::Forced));
        assert!(!dialogs.released(dialog, ReleaseRoute::Forced));
        assert_eq!(
            (dialogs.locks(), dialogs.depth(), dialogs.occupied()),
            (0, 0, 0)
        );
    }
    Ok(())
}
