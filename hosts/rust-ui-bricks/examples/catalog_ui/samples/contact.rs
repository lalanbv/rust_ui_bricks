use rust_ui_bricks::prelude::*;
/// <summary>懸停或用鍵盤聚焦，稍候即可查看聯絡人資料。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    move |ui| {
        if let (Some(mount), Some(anchor)) = (MountId::from_raw(1), MountId::from_raw(2)) {
            ui.hover_card(
                "旅程顧問",
                HoverCardSpec {
                    mount,
                    anchor,
                    title: "林小澄",
                    open: false,
                    open_delay_ms: 220,
                    close_delay_ms: 160,
                },
                |card| {
                    card.avatar(AvatarSpec {
                        initials: "小澄",
                        online: true,
                        tone: SemanticTone::Success,
                    });
                    card.label("海岸設計室 · 旅程規劃");
                    card.note("服務時間 09:00 – 18:00");
                },
            );
        }
    }
}
