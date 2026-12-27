//! 不可逆宿主寫入後，只能用新發布重新安裝最後正常內容，不能提交中斷的候選。
use bricks_resolve::{ThemePublisher, ThemeSpec};
use bricks_tokens::{BrandPreset, BricksError, IdAllocator, ThemeMode};
use std::sync::Arc;

/// <summary>LC-17。不可逆寫入後要求回復，同號異窗、舊候選與重複請求均不能撤銷正在回復的發布。</summary>
#[test]
fn recovery_reissues_the_exact_last_good_snapshot() -> Result<(), BricksError> {
    let initial = ThemeSpec::default();
    let mut host = ThemePublisher::new(&initial)?;
    let mut peer = ThemePublisher::new(&initial)?;
    let old = host.current().clone();
    let mut dark = old.appearance;
    dark.mode = ThemeMode::Dark;
    let next = ThemeSpec {
        default_brand: BrandPreset::Clay,
        ..initial.clone()
    };
    let failed = host.prepare_with_appearance(&next, dark)?;
    let foreign = peer.prepare_with_appearance(&next, dark)?;
    assert_eq!(failed.publication_id(), foreign.publication_id());
    assert!(host.prepare_recovery(&foreign).is_err());
    let restore = host.prepare_recovery(&failed)?;
    assert!(host.prepare_recovery(&failed).is_err());
    assert!(host.commit_prepared(failed.clone()).is_err());
    assert_eq!(host.current().publication_id, old.publication_id);
    let restored = restore.preview();
    assert!(Arc::ptr_eq(&old.snapshot, &restored.snapshot));
    assert_eq!(restored.appearance.mode, old.appearance.mode);
    assert!(restored.publication_id.raw() > failed.publication_id().raw());
    assert!(restored.environment_revision.raw() > failed.preview().environment_revision.raw());
    assert_eq!(host.commit_prepared(restore)?, restored.publication_id);
    host.rollback()?;
    assert!(Arc::ptr_eq(&host.current().snapshot, &old.snapshot));
    assert_eq!(host.current().appearance.mode, old.appearance.mode);
    peer.commit_prepared(foreign)?;
    assert_eq!(peer.current().appearance.mode, ThemeMode::Dark);
    Ok(())
}

/// <summary>任一配額耗盡都會撤銷不可提交的舊候選，穩定版只可供故障診斷。</summary>
#[test]
fn recovery_exhaustion_discards_the_rejected_candidate() -> Result<(), BricksError> {
    for (publications, environments) in [(2, 3), (3, 2)] {
        let spec = ThemeSpec::default();
        let mut p = ThemePublisher::with_allocators(
            &spec,
            IdAllocator::with_limit(publications),
            IdAllocator::with_limit(environments),
        )?;
        let mut appearance = p.current().appearance;
        appearance.mode = ThemeMode::Dark;
        let proposal = p.prepare_with_appearance(&spec, appearance)?;
        assert!(p.prepare_recovery(&proposal).is_err());
        assert!(!p.has_pending_preparation());
        assert!(p.commit_prepared(proposal).is_err());
        assert_eq!(p.current().publication_id.raw(), 1);
        assert_eq!(p.current().appearance.mode, ThemeMode::Light);
    }
    Ok(())
}

/// <summary>兩扇視窗可共用同一個快取快照與同號發布，但回復票仍須歸屬不同視窗。</summary>
#[test]
fn shared_snapshot_does_not_merge_window_ownership() -> Result<(), BricksError> {
    let initial = ThemeSpec::default();
    let mut a = ThemePublisher::new(&initial)?;
    let mut b = ThemePublisher::new(&initial)?;
    let shared = a.current().snapshot.clone();
    a.publish_snapshot(shared.clone())?;
    b.publish_snapshot(shared)?;
    let rejected_a = a.prepare_spec(&initial)?;
    let rejected_b = b.prepare_spec(&initial)?;
    let ra = a.prepare_recovery(&rejected_a)?;
    let rb = b.prepare_recovery(&rejected_b)?;
    assert_eq!(ra.publication_id(), rb.publication_id());
    assert!(!a.cancel_prepared(&rb));
    assert!(b.commit_prepared(ra.clone()).is_err());
    a.commit_prepared(ra)?;
    b.commit_prepared(rb)?;
    Ok(())
}
