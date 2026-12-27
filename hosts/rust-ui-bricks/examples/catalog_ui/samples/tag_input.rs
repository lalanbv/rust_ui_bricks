use rust_ui_bricks::prelude::*;

/// <summary>輸入偏好後按確認鍵，上限四個。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut tags = TagEditor::<4>::default();
    let _ = tags.add("山景");

    move |ui| {
        ui.tag_input("tags", "新增偏好", &mut tags);
        ui.note(&format!("自訂偏好  {} / 4", tags.values().len()));
    }
}
