use rust_ui_bricks::prelude::*;

/// <summary>拖入本機文件，或用按鈕加入示範附件。沒有網路上傳。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut files = Documents::<3>::default();
    move |ui| {
        let event = ui.documents("拖入 PDF、PNG 或加入範例", &mut files);
        if event.clicked {
            let name = format!("行程單-{}.pdf", files.len() + 1);
            if files.sample_pdf(&name, 8192).is_err() {
                ui.note("請先移除一個附件");
            }
        }
        if let Some(reason) = event.last_error {
            ui.note(&reason.to_string());
        }
    }
}
