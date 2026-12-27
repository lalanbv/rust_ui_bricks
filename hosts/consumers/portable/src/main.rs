//! 三種建置共用同一份畫面資料。每次只開一個功能即可從對應套件取得所有公開型別。
#![forbid(unsafe_code)]
#[cfg(feature = "core")]
use bricks_components as bricks;
#[cfg(all(not(feature = "core"), feature = "egui"))]
use bricks_egui::components as bricks;
#[cfg(all(not(feature = "core"), not(feature = "egui"), feature = "iced"))]
use bricks_iced::components as bricks;
#[cfg(not(any(feature = "core", feature = "egui", feature = "iced")))]
compile_error!("請啟用 core、egui 或 iced");

#[cfg(feature = "forms")]
mod adjust;
#[cfg(feature = "forms")]
mod calendar;
#[cfg(feature = "forms")]
mod forms;
#[cfg(feature = "egui")]
mod immediate;
#[cfg(feature = "iced")]
mod messages;
#[cfg(feature = "forms")]
mod otp;
#[cfg(feature = "forms")]
mod scale;
#[cfg(feature = "forms")]
mod search;
#[cfg(all(feature = "forms", any(feature = "egui", feature = "iced")))]
mod search_scroll;

use bricks::{
    BadgeSpec, ButtonSpec, ChoiceSpec, Component, Interaction, SemanticTone, SwitchSpec,
    style::{ResolvedScope, Styles},
    tokens::{AppearanceInput, BrandPreset, IdAllocator},
};

#[derive(Clone, Copy)]
struct Panel<'a> {
    save: ButtonSpec<'a>,
    notify: SwitchSpec<'a>,
    status: BadgeSpec<'a>,
}

/// <summary>自訂宿主可直接取得顏色、互動狀態與下一個目標值，不需建立視窗或讀取主題檔。</summary>
fn check_panel(styles: Styles<'_>, panel: Panel<'_>) {
    let idle = Interaction::default();
    let action = panel.save.style(styles, idle);
    let badge = panel.status.style(styles, idle);
    let toggle = panel.notify.plan(styles, idle);
    assert_eq!(action.background, toggle.track);
    assert_eq!(badge.tone, SemanticTone::Success);
    assert!(toggle.change.is_some_and(|change| {
        !change.desired && ChoiceSpec::from(panel.notify).accepts(change)
    }));
}

/// <summary>保留兩個掛載識別，重畫沿用同一份資料。每種框架可單獨編譯執行。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ids = IdAllocator::new();
    let scope = ResolvedScope::preset(BrandPreset::Plum);
    let styles = scope.styles(AppearanceInput::default_light(ids.next_id()?));
    let panel = Panel {
        save: ButtonSpec::new(ids.next_id()?, ids.next_id()?, "Save"),
        notify: SwitchSpec::new(ids.next_id()?, "Reminders", true),
        status: BadgeSpec {
            count: Some(0),
            ..BadgeSpec::new("Saved", SemanticTone::Success)
        },
    };
    check_panel(styles, panel);
    #[cfg(feature = "egui")]
    immediate::check(styles, panel)?;
    #[cfg(feature = "iced")]
    messages::check(styles, panel);
    #[cfg(feature = "forms")]
    forms::check(styles, &mut ids)?;
    println!("共用按鈕、開關及徽章驗證通過");
    Ok(())
}
