//! 紀錄外觀由使用者明確選用，保留獨立宿主原有的預設與發布協議。
use bricks_components::apps::WorkspaceSettings;
use bricks_tokens::{BrandPreset, Density, RadiusScale, SurfaceStyle, ThemeMode};
use bricks_workbench::{Action, Screen, Workbench};
use std::error::Error;
/// <summary>即時提交和兩階段發布共用偏好。已建立的發布及確認框不能被外觀切換插隊。</summary>
#[test]
fn record_style_preserves_transaction_boundaries() -> Result<(), Box<dyn Error>> {
    let tmp = tempfile::tempdir()?;
    let mut work = Workbench::at(Screen::Records, tmp.path().into())?;
    assert_eq!(work.current_spec().default_brand, BrandPreset::Clay);
    work.load_record_style()?;
    assert_eq!(work.current_spec().default_brand, BrandPreset::Frost);
    let style = WorkspaceSettings {
        brand: BrandPreset::Plum,
        surface: SurfaceStyle::Glass,
        mode: ThemeMode::Dark,
        density: Density::Compact,
        radius: RadiusScale::Sharp,
        ..Default::default()
    };
    work.dispatch(Action::SelectPage);
    work.sync_record_style(Some(&style))?;
    let pending = work.prepare_visual(Action::Mode)?.ok_or("未建立候選")?;
    assert_eq!(pending.spec().default_brand, style.brand);
    assert_eq!(pending.spec().default_surface, style.surface);
    assert_eq!(pending.spec().default_density, style.density);
    assert_eq!(pending.spec().default_radius, style.radius);
    assert!(work.sync_record_style(None).is_err());
    work.commit_visual(pending)?;
    assert_eq!(work.theme().appearance.mode, ThemeMode::Light);
    work.sync_record_style(Some(&style))?;
    assert_eq!(work.theme().appearance.mode, ThemeMode::Light);
    work.dispatch(Action::Export);
    let id = work.prompt.as_ref().ok_or("無確認")?.id;
    assert!(work.sync_record_style(None).is_err());
    assert_eq!(work.record_style(), Some(&style));
    work.dispatch(Action::Reply(id, false));
    assert_eq!(work.records.store.selected_count(), 5);
    assert_eq!(std::fs::read_dir(tmp.path())?.count(), 0);
    let mut settings = Workbench::at(Screen::Settings, tmp.path().into())?;
    assert!(settings.load_record_style().is_err());
    Ok(())
}
