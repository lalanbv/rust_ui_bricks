use rust_ui_bricks::prelude::*;

/// <summary>視窗太窄時自動把頁籤縮成選單。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut current = 0;
    move |ui| {
        let tabs = [
            NavItem::new(Icon::Calendar, "行程"),
            NavItem::new(Icon::Records, "訂單"),
        ];
        match ui.navigation(NavBar::new("鏽磚", &tabs, current)) {
            Some(NavAction::Home) => {
                current = 0;
            }
            Some(NavAction::Section(i)) => {
                current = i;
            }
            _ => {}
        }
        ui.label(if current == 0 {
            "第 2 天 · 美術館"
        } else {
            "訂單 2414"
        });
    }
}
