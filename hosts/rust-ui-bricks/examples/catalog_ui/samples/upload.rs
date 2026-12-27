use rust_ui_bricks::prelude::*;

/// <summary>以本機路徑示範選取檔案。可將回呼換成應用自己的檔案對話框。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut files = Documents::<3>::default();
    let mut path = String::new();
    let mut feedback = String::new();
    move |ui| {
        ui.input("path", "貼上本機 PDF 或 PNG 路徑", &mut path);
        let event = ui.upload("加入附件", &mut files, || Some(path.trim().into()));
        if event.accepted > 0 {
            path.clear();
            feedback.clear();
        }
        if let Some(e) = event.last_error {
            feedback = e.to_string();
        }
        if !feedback.is_empty() {
            ui.note(&feedback);
        }
        ui.note("最多 3 份附件，僅在本機核對檔頭。");
    }
}
