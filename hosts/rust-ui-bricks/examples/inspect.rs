//! 開發期間查閱實際命中區，供新增操作劇本定位控制項。
use rust_ui_bricks::{
    acceptance::{Observation, Scene},
    components::COMPONENT_REGISTRY,
    egui::Pos2,
};

/// <summary>列出範例的輔助節點和畫面文字，使用穩定的邏輯點座標。</summary>
fn main() -> Result<(), String> {
    let mut scene = Scene::new();
    for item in COMPONENT_REGISTRY {
        scene.mount(item.id)?;
        for _ in 0..3 {
            scene.frame(vec![], 0.05);
        }
        let obs = Observation::read(&scene.frame(vec![], 0.05));
        let list = |items: Vec<(String, Pos2)>| {
            items
                .iter()
                .map(|(s, p)| format!("{}@{:.0},{:.0}", s, p.x, p.y))
                .collect::<Vec<_>>()
                .join(" ")
        };
        println!("{}\t{}\t{}", item.id, list(obs.labels), list(obs.text));
    }
    Ok(())
}
