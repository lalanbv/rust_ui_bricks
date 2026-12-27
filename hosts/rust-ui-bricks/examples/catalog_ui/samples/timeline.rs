use rust_ui_bricks::prelude::*;

/// <summary>反向排列時間軸，保留每筆事件的語義色。</summary>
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

    move |ui| {
        ui.switch("最新在前", &mut reverse);
        ui.timeline(TimelineSpec {
            items: &items,
            reverse,
        });
    }
}
