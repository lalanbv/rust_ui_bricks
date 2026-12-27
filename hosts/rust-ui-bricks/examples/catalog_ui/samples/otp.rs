use rust_ui_bricks::prelude::*;

/// <summary>五位數驗證碼支援貼上，只在本機檢查長度。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut otp = OtpEngine::<5>::new(5, OtpPattern::Numeric).ok();
    let mut notices = Notices::default();
    move |ui| {
        if let Some(engine) = otp.as_mut() {
            if ui.code(engine) {
                notices.push("已輸入五位數");
            }
        } else {
            ui.note("無法建立驗證欄");
        }
        ui.notices(&mut notices);
    }
}
