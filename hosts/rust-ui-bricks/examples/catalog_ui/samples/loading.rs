use rust_ui_bricks::prelude::*;
/// <summary>切換載入狀態與減少動效，比較骨架和實際內容。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut loading = true;
    let mut reduced = false;
    move |ui| {
        ui.switch("正在載入", &mut loading);
        ui.switch("減少動效", &mut reduced);
        ui.skeleton(SkeletonSpec {
            loading,
            reduced_motion: reduced,
        });
        if !loading {
            ui.title("大阪關西");
            ui.label("距離上次查詢已過 3 分鐘");
            ui.badge("有座位");
        }
    }
}
