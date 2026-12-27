use rust_ui_bricks::prelude::*;
/// <summary>選擇下一站查看分支，按繼續返回。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut branch = None;
    move |ui| {
        if let Some(mount) = MountId::from_raw(1) {
            let text = match branch {
                Some(0) => "沿著海岸走，就能遇見白色的燈塔。",
                Some(_) => "山上仍有積雪，記得帶上冰爪。",
                None => "晨霧散了，接下來往哪裡走？",
            };
            if let Some(event) = ui.dialogue_box(
                DialogueBoxSpec {
                    mount,
                    speaker: "青禾",
                    title_badge: Some("領航員"),
                    text,
                    choices: if branch.is_none() {
                        &["海岸", "雪山"]
                    } else {
                        &[]
                    },
                    portrait: None,
                    can_advance: true,
                },
                None,
            ) {
                branch = match event {
                    DialogueEvent::Continue => None,
                    DialogueEvent::Choice(i) => Some(i),
                };
            }
        }
    }
}
