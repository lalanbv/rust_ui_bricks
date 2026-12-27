use rust_ui_bricks::prelude::*;

/// <summary>一次只顯示一則通知，重按會替換前一則。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut notices = Notices::default();
    let mut count = 0;
    move |ui| {
        if ui.button("新增通知") {
            count += 1;
            notices = Notices::default();
            notices.push(format!("已加入第 {count} 筆行程"));
        }
        ui.notices(&mut notices);
    }
}
