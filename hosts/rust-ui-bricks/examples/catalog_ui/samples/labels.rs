use rust_ui_bricks::prelude::*;

/// <summary>移除預設條件不影響自訂標籤，兩者可以分別保存。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut direct = true;
    let mut daytime = false;
    let mut near = true;
    let mut tags = TagEditor::<4>::default();
    let _ = tags.add("山景");
    move |ui| {
        ui.toolbar(|bar| {
            bar.filter_chip("只看直飛", &mut direct);
            bar.filter_chip("白天出發", &mut daytime);
            if near {
                if bar.tag("近車站") {
                    near = false;
                }
            } else if bar.toolbar_button("加入近車站", 96., false, true).clicked() {
                near = true;
            }
        });
        ui.note(&format!(
            "符合條件 · {} 班",
            match (direct, daytime) {
                (true, true) => 2,
                (true, false) => 5,
                (false, true) => 4,
                (false, false) => 8,
            }
        ));
        ui.tag_input("tags", "新增偏好", &mut tags);
        ui.note(&format!("自訂偏好  {} / 4", tags.values().len()));
    }
}
