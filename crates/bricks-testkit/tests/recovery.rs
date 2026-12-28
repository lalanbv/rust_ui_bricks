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

/// <summary>LC-09。任一配額耗盡都會撤銷不可提交的舊候選，穩定版只可供故障診斷。</summary>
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

/// <summary>API-18、TH-27、LC-20。換環境先撤銷舊候選。大量覆蓋目標後只接受最後那次的實測對比。</summary>
#[test]
fn latest_appearance_owns_measurements_and_forced_color_evidence() -> Result<(), BricksError> {
    use bricks_resolve::PublishHealth;
    use bricks_tokens::Color;
    let spec = ThemeSpec::default();
    let mut publisher = ThemePublisher::new(&spec)?;
    let old = publisher.current().clone();
    let mut appearance = old.appearance;
    appearance.scale_percent = 200;
    appearance.high_contrast = true;
    let (pub2, env2) = publisher.publish_appearance(appearance)?;
    assert!(pub2 > old.publication_id && env2 > old.environment_revision);
    assert!(Arc::ptr_eq(&publisher.current().snapshot, &old.snapshot));
    let stale = publisher.prepare_spec(&spec)?;
    let mut override_colors = publisher.current().appearance;
    override_colors.forced_colors = true;
    let pending = publisher.update_appearance(override_colors)?;
    assert_eq!(publisher.health(), PublishHealth::EnvironmentStale);
    assert!(publisher.commit_prepared(stale).is_err());
    let (pub3, env3) = publisher.publish_appearance(override_colors)?;
    assert!(pub3 > pub2 && env3 > pending);
    assert_eq!(publisher.health(), PublishHealth::Healthy);
    let mut latest = publisher.prepare_spec(&spec)?;
    let readable = [(Color::DEEP_INK, Color::WHITE)];
    for n in 0..64 {
        let measured = latest.preview();
        override_colors.scale_percent = 100 + n;
        let next = publisher.prepare_latest(&spec, override_colors)?;
        assert!(publisher.commit_prepared(latest).is_err());
        assert!(
            publisher
                .commit_projected(&next, &measured, &readable)
                .is_err()
        );
        assert!(publisher.has_pending_preparation());
        assert_eq!(publisher.current().publication_id, pub3);
        latest = next;
    }
    publisher.commit_projected(&latest, &latest.preview(), &readable)?;
    assert!(!publisher.has_pending_preparation());
    assert_eq!(publisher.current().appearance.scale_percent, 163);
    Ok(())
}

/// <summary>TH-08、TH-26。角色原色通過後，宿主實際透明文字仍可能失敗。當前候選失效，前一版保持有效。</summary>
#[test]
fn composite_text_requires_actual_contrast() -> Result<(), BricksError> {
    use bricks_tokens::{Color, ContrastThreshold};
    let spec = ThemeSpec::default();
    let mut host = ThemePublisher::new(&spec)?;
    let before = host.current().publication_id;
    let candidate = host.prepare_spec(&spec)?;
    let projection = candidate.preview();
    let ink = Color::hex(0x192131);
    assert_eq!(
        ink.meets_contrast_on(Color::WHITE, ContrastThreshold::Text),
        Some(true)
    );
    let actual = [(ink, Color::WHITE), (ink.with_alpha(128), Color::WHITE)];
    assert_eq!(
        host.commit_projected(&candidate, &projection, &actual)
            .unwrap_err()
            .code,
        "pub.projected_text"
    );
    assert!(host.commit_prepared(candidate).is_err());
    assert_eq!(host.current().publication_id, before);
    assert!(!host.has_pending_preparation());
    Ok(())
}
