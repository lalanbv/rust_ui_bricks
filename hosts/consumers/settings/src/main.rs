//! 外部應用只依賴設定公開介面與型別，不接入任何圖形框架。
#![forbid(unsafe_code)]
use bricks_components::presentation::{SettingsEffect::*, SettingsFlow, SettingsMessage::*};
use bricks_tokens::IdAllocator;

/// <summary>獨立消費者驗證凍結業務值及慢回覆不覆寫新草稿。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    read_theme_versions()?;
    let mut ids = IdAllocator::new();
    let mut flow = SettingsFlow::mount(&mut ids, "甲")?;
    let Proposal(stamp, value) = flow.update(Edit("乙"))? else {
        return Err("缺少提議".into());
    };
    assert_eq!(value, "乙");
    flow.update(Resolve(stamp, true))?;
    let Validate(ticket) = flow.update(Save(ids.next_id()?))? else {
        return Err("缺少驗證".into());
    };
    let Persist(ticket, snapshot) = flow.update(Validated(ticket, true))? else {
        return Err("缺少快照".into());
    };
    assert_eq!(snapshot.name, "乙");
    flow.update(Fill("丙"))?;
    flow.update(Finished(ticket, true))?;
    let screen = flow.projection().ok_or("投影已關閉")?;
    assert_eq!(
        (screen.baseline.as_str(), screen.name.as_str()),
        ("乙", "丙")
    );
    assert!(screen.dirty && screen.can_save);
    println!("設定消費者通過，保存乙並保留丙");
    Ok(())
}

/// <summary>同一份主題以基準和增補目錄編碼，讀取已知欄位並拒絕未涵蓋的必要項。</summary>
fn read_theme_versions() -> Result<(), Box<dyn std::error::Error>> {
    use bricks_resolve::{
        CatalogCoveragePolicy::{AllowAdditiveCatalog, RequireFullCatalog},
        CatalogVersion, SnapshotBuildOptions, ThemeSpec, decode_binary_snapshot,
        encode_binary_snapshot,
    };
    let spec = ThemeSpec::default();
    let mut options = SnapshotBuildOptions::default_for("consumer.theme");
    let (base, _) = encode_binary_snapshot(&spec, options)?;
    let original = decode_binary_snapshot(&base, RequireFullCatalog)?;
    options.catalog_components = CatalogVersion { major: 1, minor: 2 };
    options.additive_unknown_component_address = Some("components.timeline_v2.dot");
    let (later, _) = encode_binary_snapshot(&spec, options)?;
    let subset = decode_binary_snapshot(&later, AllowAdditiveCatalog)?;
    assert_eq!(
        (original.light_accent, original.dark_accent),
        (subset.light_accent, subset.dark_accent)
    );
    assert_eq!(subset.uncovered_addresses, ["components.timeline_v2.dot"]);
    assert!(matches!(decode_binary_snapshot(&later, RequireFullCatalog),
        Err(error) if error.kind == bricks_tokens::ErrorKind::CapabilityUnavailable));
    println!("主題增補相容通過，已知色值一致，完整目錄拒絕未知項");
    Ok(())
}
