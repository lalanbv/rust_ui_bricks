use rust_ui_bricks::prelude::*;
/// <summary>切換時間順序，事件內容與線上狀態保持一致。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut reverse = false;
    let items = [
        TimelineItemSpec {
            timestamp: "08:30",
            title: "小澄建立行程",
            detail: Some("東京 · 三日行"),
            tone: SemanticTone::Info,
        },
        TimelineItemSpec {
            timestamp: "10:15",
            title: "收到旅店確認信",
            detail: Some("已加入行程附件"),
            tone: SemanticTone::Success,
        },
        TimelineItemSpec {
            timestamp: "14:00",
            title: "等待選擇座位",
            detail: None,
            tone: SemanticTone::Warning,
        },
    ];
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
        ui.switch("最新在前", &mut reverse);
        ui.timeline(TimelineSpec {
            items: &items,
            reverse,
        });
    }
}
