use rust_ui_bricks::prelude::*;

/// <summary>快速連按三次，觀察堆疊與逾時。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut count = 0;
    let mut notices = Notices::default();

    move |ui| {
        if ui.button("新增通知") {
            count += 1;
            notices.push(format!("已加入第 {count} 筆行程"));
        }
        ui.notices(&mut notices);
    }
}
