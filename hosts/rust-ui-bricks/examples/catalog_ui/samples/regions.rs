use rust_ui_bricks::prelude::*;
/// <summary>點箭頭展開，勾選子項後觀察父層的半選狀態。</summary>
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
    let _ = tree.set_expanded(0, true, None);
    move |ui| {
        ui.tree("cities", &mut tree, true, label);
        let count = (0..tree.len())
            .filter_map(|i| tree.node(i))
            .filter(|n| !n.has_children && n.checked == TreeCheckState::Checked)
            .count();
        ui.note(&format!("已選 {count} 個城市"));
    }
}
