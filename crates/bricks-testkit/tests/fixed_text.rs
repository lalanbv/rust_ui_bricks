//! 控制式及局部文字的掛載、回填、容量和重播測試。
use bricks_behavior::{
    FieldOwnership, FieldValidationState, FormEngine, TEXT_BYTES, TextField, TextQueue,
};
use bricks_tokens::{BricksError, IdAllocator, MountId};

/// <summary>ARCH-13 最新提議接受或拒絕後，舊票與重複票都無法再更改正式值。</summary>
#[test]
fn only_latest_proposal_can_settle() -> Result<(), BricksError> {
    for accept in [false, true] {
        let mut f = TextField::new(MountId::try_from(1)?, FieldOwnership::Controlled, "甲")?;
        let mut q = TextQueue::<2>::default();
        for value in ["乙", "丙"] {
            assert!(f.edit(f.stamp(), value, &mut q)?);
            assert!(!f.edit(f.stamp(), value, &mut q)?);
            assert_eq!(f.value(), "甲");
            assert!(!f.can_submit());
        }
        let older = q.pop().ok_or(BricksError::invalid("missing.first"))?;
        let latest = q.pop().ok_or(BricksError::invalid("missing.latest"))?;
        assert_eq!((older.text(), latest.text()), ("乙", "丙"));
        assert_eq!(latest.stamp.revision(), 1);
        assert_eq!(f.resolve(latest.stamp, accept)?, accept);
        let end = f.stamp();
        assert!(f.resolve(older.stamp, true).is_err());
        assert!(f.resolve(latest.stamp, true).is_err());
        assert_eq!(f.stamp(), end);
        assert_eq!(end.revision(), if accept { 2 } else { 1 });
        assert_eq!(f.value(), if accept { "丙" } else { "甲" });
        assert!(q.pop().is_none() && f.can_submit());
    }
    Ok(())
}

/// <summary>ARCH-14 同值重設或使用者回到甲都撤銷舊票，正式版次保持不變。</summary>
#[test]
fn unchanged_reset_revokes_without_user_intent() -> Result<(), BricksError> {
    for reset in [false, true] {
        let mut f = TextField::new(MountId::try_from(1)?, FieldOwnership::Controlled, "甲")?;
        let mut q = TextQueue::<1>::default();
        f.edit(f.stamp(), "乙", &mut q)?;
        if reset {
            assert!(!f.reset(f.stamp(), "甲")?);
        } else {
            assert!(!f.edit(f.stamp(), "甲", &mut q)?);
        }
        let old = q.pop().ok_or(BricksError::invalid("missing.old"))?;
        assert!(q.pop().is_none() && f.can_submit());
        assert!(f.resolve(old.stamp, true).is_err());
        assert_eq!((f.value(), f.stamp().revision()), ("甲", 1));
    }
    Ok(())
}

/// <summary>ARCH-15、API-03。局部值只通知一次，舊掛載的通知不能回填新掛載。</summary>
#[test]
fn local_duplicates_and_stale_mounts_are_inert() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut q = TextQueue::<1>::default();
    let old = {
        let mut f = TextField::new(ids.next_id()?, FieldOwnership::Local, "甲")?;
        for v in ["甲", "乙", "乙"] {
            f.edit(f.stamp(), v, &mut q)?;
        }
        assert_eq!(f.value(), "乙");
        q.pop().ok_or(BricksError::invalid("missing.local"))?
    };
    assert_eq!(old.text(), "乙");
    assert_eq!(old.ownership, FieldOwnership::Local);
    let mut new = TextField::new(ids.next_id()?, FieldOwnership::Local, "丙")?;
    assert!(new.reset(old.stamp, old.text()).is_err());
    assert!(new.edit(old.stamp, old.text(), &mut q).is_err());
    assert_eq!(new.value(), "丙");
    assert!(q.pop().is_none());
    Ok(())
}

/// <summary>ARCH-16 改規則、清除及重掛後，逆序回覆均不得變更提交資格。</summary>
#[test]
fn reversed_validation_replies_are_stale() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut form = FormEngine::<1>::new(ids.next_id()?);
    let key = ids.next_id()?;
    form.register_field(key, ids.next_id()?, FieldOwnership::Local, true)?;
    let a = form.begin_field_validation(key, ids.next_id()?)?;
    form.bump_rules();
    let b = form.begin_field_validation(key, ids.next_id()?)?;
    form.clear_feedback(key)?;
    let c = form.begin_field_validation(key, ids.next_id()?)?;
    form.remount_field(key, ids.next_id()?)?;
    let stable = form.field(key).copied();
    for ticket in [c, b, a] {
        assert!(!form.apply_validation(
            ticket,
            FieldValidationState::Error {
                code: "stale",
                external: false
            }
        ));
        assert_eq!(form.field(key).copied(), stable);
        assert!(!form.has_validating_fields());
    }
    form.begin_submission(ids.next_id()?, ids.next_id()?)?;
    Ok(())
}

/// <summary>ARCH-34 保留超額輸入與佇列中已接受的值，不可切斷多位元組字元或授權舊回覆。</summary>
#[test]
fn oversized_utf8_and_full_queue_can_recover() -> Result<(), BricksError> {
    let mut f = TextField::new(MountId::try_from(2)?, FieldOwnership::Controlled, "甲")?;
    let mut q = TextQueue::<1>::default();
    let fit = "海".repeat(85);
    let full = "🦀".repeat(64);
    let paste = "a".repeat(254) + "海";
    assert_eq!((fit.len(), full.len(), paste.len()), (255, TEXT_BYTES, 257));
    f.edit(f.stamp(), &fit, &mut q)?;
    assert_eq!(
        f.edit(f.stamp(), &full, &mut q),
        Err(BricksError::quota("text.queue_full"))
    );
    assert!(!f.can_submit());
    let old = q.pop().ok_or(BricksError::invalid("missing.fit"))?;
    assert_eq!(old.text(), fit);
    assert!(f.resolve(old.stamp, true).is_err());
    f.edit(f.stamp(), &full, &mut q)?;
    let current = q.pop().ok_or(BricksError::invalid("missing.full"))?;
    assert_eq!(current.text(), full);
    let before = f.stamp();
    assert!(f.edit(before, &paste, &mut q).is_err());
    assert!(!f.can_submit() && q.pop().is_none());
    assert!(f.resolve(current.stamp, true).is_err());
    assert!(f.cancel(before).is_err());
    assert!(f.reset(f.stamp(), &paste).is_err());
    assert_eq!((f.value(), f.stamp().revision()), ("甲", 1));
    assert_eq!(paste, "a".repeat(254) + "海");
    assert!(f.edit(f.stamp(), &full, &mut q)?);
    assert!(f.resolve(
        q.pop().ok_or(BricksError::invalid("missing.retry"))?.stamp,
        true
    )?);
    assert_eq!(f.value(), full);
    assert!(f.can_submit());
    assert!(!format!("{f:?}").contains('🦀'));
    let mut empty = TextQueue::<0>::default();
    assert!(f.edit(f.stamp(), "乙", &mut empty).is_err());
    assert!(empty.pop().is_none());
    f.cancel(f.stamp())?;
    assert!(f.can_submit());
    Ok(())
}

/// <summary>持續滿載期間有限批次交付，所有接受項目逐項比對，停止生產後排空並恢復。</summary>
#[test]
fn sustained_overload_drains_in_order() -> Result<(), BricksError> {
    let mut q = TextQueue::<64>::default();
    let mut f = TextField::new(MountId::try_from(1)?, FieldOwnership::Local, "")?;
    let mut expected = std::collections::VecDeque::new();
    let mut rejected = 0;
    for round in 0..100 {
        for item in 0..64 {
            let input = format!("第{round}輪第{item}項");
            if expected.len() == 64 {
                let old = f.value().to_owned();
                assert_eq!(
                    f.edit(f.stamp(), &input, &mut q),
                    Err(BricksError::quota("text.queue_full"))
                );
                assert_eq!(f.value(), old);
                rejected += 1;
            } else {
                assert!(f.edit(f.stamp(), &input, &mut q)?);
                expected.push_back(input);
            }
        }
        for _ in 0..32 {
            assert_eq!(
                q.pop().map(|n| { n.text().to_owned() }),
                expected.pop_front()
            );
        }
    }
    assert_eq!(rejected, 3168);
    assert_eq!(q.pending(), 32);
    while let Some(n) = q.pop() {
        assert_eq!(Some(n.text().to_owned()), expected.pop_front());
    }
    assert!(expected.is_empty());
    assert!(f.edit(f.stamp(), "恢復", &mut q)?);
    assert!(f.can_submit());
    assert_eq!(f.value(), "恢復");
    Ok(())
}

/// <summary>相同掛載號及相同輪次的兩個控制式欄位，不得互相確認、重設或取消提議。</summary>
#[test]
fn independent_text_owners_cannot_settle_matching_stamps() -> Result<(), BricksError> {
    let mount = MountId::try_from(1)?;
    let mut a = TextField::new(mount, FieldOwnership::Controlled, "甲")?;
    let mut b = TextField::new(mount, FieldOwnership::Controlled, "乙")?;
    let mut q = TextQueue::<2>::default();
    a.edit(a.stamp(), "丙", &mut q)?;
    b.edit(b.stamp(), "丁", &mut q)?;
    let old = q.pop().ok_or(BricksError::invalid("missing.a"))?.stamp;
    let live = q.pop().ok_or(BricksError::invalid("missing.b"))?.stamp;
    assert!(b.resolve(old, true).is_err());
    assert!(b.reset(old, "戊").is_err());
    assert!(b.cancel(old).is_err());
    assert_eq!(b.value(), "乙");
    assert!(b.resolve(live, true)?);
    assert_eq!(b.value(), "丁");
    Ok(())
}

/// <summary>API-04、INV-16。中文組字中可換色，字型只在穩定後重建。舊字、舊版及同鍵其他視窗不得改寫量測。</summary>
#[test]
fn editor_defers_rebuild_and_consumes_only_current_measurements() -> Result<(), BricksError> {
    use bricks_behavior::text::{EditorLayout, EditorUpdate};
    use bricks_tokens::{GeometryRevision, LayoutRevision};
    let mount = MountId::try_from(1)?;
    let mut field = TextField::new(mount, FieldOwnership::Local, "鏽磚")?;
    let twin = TextField::new(mount, FieldOwnership::Local, "鏽磚")?;
    let font = LayoutRevision::try_from(1)?;
    let newer = LayoutRevision::try_from(3)?;
    let g = GeometryRevision::try_from(9)?;
    let mut layout = EditorLayout::new(&field, font)?;
    let initial = field.stamp();
    let before = layout.measure(&field, g)?;
    assert_eq!(layout.update(true, None)?, EditorUpdate::Repaint);
    assert_eq!(
        layout.update(true, Some(LayoutRevision::try_from(2)?))?,
        EditorUpdate::Deferred
    );
    assert_eq!(layout.update(true, Some(newer))?, EditorUpdate::Deferred);
    assert!(layout.update(false, Some(font)).is_err());
    assert!(layout.measure(&field, g).is_err());
    assert_eq!((field.stamp(), field.value()), (initial, "鏽磚"));
    assert_eq!(layout.update(false, None)?, EditorUpdate::Rebuild(newer));
    assert_eq!(layout.update(false, None)?, EditorUpdate::Repaint);
    assert!(!layout.accept(before, &field, g));
    let old = layout.measure(&field, g)?;
    let mut changes = TextQueue::<1>::default();
    field.edit(initial, "鏽磚元件", &mut changes)?;
    assert!(!layout.accept(old, &field, g));
    let ticket = layout.measure(&field, g)?;
    let fresh = layout.measure(&field, g)?;
    assert!(!layout.accept(ticket, &field, g));
    assert!(!layout.accept(fresh, &twin, g));
    assert!(!layout.accept(fresh, &field, GeometryRevision::try_from(10)?));
    assert!(layout.accept(fresh, &field, g));
    assert!(!layout.accept(fresh, &field, g));
    assert_eq!(changes.pending(), 1);
    Ok(())
}
