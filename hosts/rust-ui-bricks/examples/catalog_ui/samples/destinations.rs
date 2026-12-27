use rust_ui_bricks::prelude::*;
/// <summary>先選地區再選城市，切換地區會清除原先的城市。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut tree = TreeEngine::<6>::new(false);
    for (id, parent) in [
        (1, None),
        (2, Some(0)),
        (3, Some(0)),
        (4, None),
        (5, Some(3)),
        (6, Some(3)),
    ] {
        let _ = tree.push_node(id, parent, id == 6, false);
    }
    let label = |id: u64| ["關東", "東京", "橫濱", "關西", "京都", "大阪（暫停）"][id as usize - 1];
    let mut path = Vec::new();
    move |ui| {
        ui.cascader("cities", &tree, &mut path, label);
        let names = path.iter().copied().map(label).collect::<Vec<_>>();
        if let Some(i) = ui.breadcrumb(BreadcrumbSpec { items: &names }) {
            path.truncate(i + 1);
        }
    }
}
