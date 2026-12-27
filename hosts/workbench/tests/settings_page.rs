//! 設定頁、快捷命令及已儲存資料使用相同的業務鍵和選取狀態。
use bricks_tokens::{BrandPreset, Density, RadiusScale, SurfaceStyle, ThemeMode};
use bricks_workbench::{Action, Screen, SettingsPage, Workbench};
use std::{collections::BTreeSet, error::Error, fs};

/// <summary>核對畫面與命令選單的掛載，逐一切換所有品牌及材質，任何選項不可重複或失去預覽。</summary>
#[test]
fn settings_page_covers_all_choices_and_commands() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut app = Workbench::at(Screen::Settings, dir.path().into())?;
    let page = app.settings_page();
    assert_eq!(page.brands.controls.len(), BrandPreset::ALL.len());
    assert_eq!(page.materials.controls.len(), SurfaceStyle::ALL.len());
    assert_eq!(page.radius.controls.len(), 3);
    assert_eq!(page.spacing.controls.len(), 3);
    assert_eq!(page.stations.controls.len(), 4);
    assert_eq!(page.actions.controls.len(), 2);
    let mut ids = BTreeSet::from([page.mode.key.raw()]);
    for group in [
        &page.stations,
        &page.brands,
        &page.materials,
        &page.radius,
        &page.spacing,
        &page.actions,
    ] {
        for control in &group.controls {
            assert!(ids.insert(control.key.raw()));
        }
    }
    let commands: Vec<_> = app
        .groups()
        .into_iter()
        .flat_map(|group| group.controls)
        .collect();
    assert_eq!(ids.len(), commands.len());
    for control in commands {
        assert!(ids.remove(&control.key.raw()));
    }
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        if app.settings.draft.mode != mode {
            app.dispatch(Action::Mode);
        }
        for brand in BrandPreset::ALL {
            let tile = page
                .brands
                .controls
                .iter()
                .find(|c| c.action == Action::Brand(brand))
                .ok_or("缺少品牌")?;
            app.dispatch(tile.activation(&app).ok_or("品牌無法選取")?);
            assert!(tile.selected_in(&app.settings.draft));
            assert_eq!(
                tile.swatch(mode),
                Some(bricks_tokens::SemanticPalette::preset(brand, mode).accent)
            );
            for material in SurfaceStyle::ALL {
                let item = page
                    .materials
                    .controls
                    .iter()
                    .find(|c| c.action == Action::Surface(material))
                    .ok_or("缺少材質")?;
                app.dispatch(item.activation(&app).ok_or("材質無法選取")?);
                assert!(item.selected_in(&app.settings.draft));
                assert_eq!(
                    app.settings_page().preview,
                    format!("{} · {}", tile.label, item.label)
                );
            }
        }
    }
    assert!(!dir.path().join("settings.json").exists());
    Ok(())
}

/// <summary>以既有檔案開啟。查詢、停用站、超長原文、還原與再儲存均不得遺失其他設定。</summary>
#[test]
fn existing_preferences_round_trip_through_the_new_page() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("settings.json");
    let prior = r#"{"version":1,"name":"海岸設計室","station":8,"brand":"blue","mode":"dark","surface":"clean","radius":"sharp","density":"compact"}"#;
    fs::write(&file, prior)?;
    let open = || Workbench::at(Screen::Settings, dir.path().into());
    let mut app = open()?;
    let page = app.settings_page();
    assert!(!page.dirty && page.mode.selected_in(&app.settings.draft));
    assert_eq!(page.preview, "靛藍 · 簡潔");
    assert!(
        page.stations
            .controls
            .iter()
            .any(|c| c.action == Action::Station(8) && c.selected_in(&app.settings.draft))
    );
    app.edit(&"測".repeat(1024));
    assert!(
        app.settings_page().dirty && app.enabled(Action::Discard) && !app.enabled(Action::Save)
    );
    app.dispatch(Action::Discard);
    let id = app.prompt.as_ref().ok_or("缺少還原確認")?.id;
    app.dispatch(Action::Reply(id, true));
    assert_eq!(app.text(), "海岸設計室");
    assert!(!app.settings_page().dirty);
    app.edit("河岸工作室");
    app.search_station("北站");
    let results = app.settings_page();
    assert!(
        results
            .stations
            .controls
            .iter()
            .any(|c| c.action == Action::Station(4) && !c.enabled)
    );
    assert!(!app.enabled(Action::Save));
    app.search_station("找不到的取件站");
    let empty = app.settings_page();
    assert_eq!(empty.stations.controls.len(), 1);
    app.dispatch(
        empty.stations.controls[0]
            .activation(&app)
            .ok_or("缺少取消搜尋")?,
    );
    assert!(app.station_query().is_empty() && app.enabled(Action::Save));
    assert_eq!(fs::read_to_string(&file)?, prior);
    app.dispatch(Action::Save);
    let reopened = open()?;
    let saved = &reopened.settings.draft;
    assert_eq!(saved.name, "河岸工作室");
    assert_eq!(saved.station_id, 8);
    assert_eq!(saved.mode, ThemeMode::Dark);
    assert_eq!(saved.brand, BrandPreset::Blue);
    assert_eq!(saved.surface, SurfaceStyle::Clean);
    assert_eq!(saved.radius, RadiusScale::Sharp);
    assert_eq!(saved.density, Density::Compact);
    assert!(!reopened.settings_page().dirty);
    Ok(())
}

/// <summary>窄窗只顯示一欄。兩欄加上留白不得超過視窗寬度。</summary>
#[test]
fn responsive_settings_columns() {
    assert_eq!(SettingsPage::columns(340.), None);
    assert_eq!(SettingsPage::columns(709.), None);
    assert_eq!(SettingsPage::columns(760.), Some((288., 416.)));
    for width in [710., 760., 961., 1120.] {
        assert!(SettingsPage::columns(width).is_some_and(|(left, right)| {
            left + right + 56. == width && left >= 260. && right >= 380.
        }));
    }
}
