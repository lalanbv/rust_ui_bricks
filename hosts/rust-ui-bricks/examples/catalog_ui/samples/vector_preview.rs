use rust_ui_bricks::prelude::*;

/// <summary>拖入向量圖，試用播放、暫停與時間軸。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut preview = VectorPreview::default();
    move |ui| {
        preview.show(ui);
    }
}
