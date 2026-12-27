use rust_ui_bricks::prelude::*;

/// <summary>選擇上層路徑，返回後可重設到最深層。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut depth = 3;
    move |ui| {
        let labels = ["專案", "圖片", "封面"];
        if let Some(i) = ui.breadcrumb(BreadcrumbSpec {
            items: &labels[..depth],
        }) {
            depth = i + 1;
        }
        if depth < 3 && ui.button("回到封面") {
            depth = 3;
        }
    }
}
