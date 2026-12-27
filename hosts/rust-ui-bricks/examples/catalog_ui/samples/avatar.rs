use rust_ui_bricks::prelude::*;

/// <summary>切換線上狀態，文字與頭像同步。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut online = true;
    move |ui| {
        ui.toolbar(|bar| {
            bar.avatar(AvatarSpec {
                initials: "小澄",
                online,
                tone: SemanticTone::Accent,
            });
            bar.label(if online {
                "小澄 · 線上"
            } else {
                "小澄 · 離線"
            });
        });
        ui.switch("線上狀態", &mut online);
    }
}
