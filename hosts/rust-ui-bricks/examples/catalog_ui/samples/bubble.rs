use rust_ui_bricks::prelude::*;

/// <summary>切換氣泡語氣和指向。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut page = 0;
    move |ui| {
        ui.segments(&["思考", "呼喊"], &mut page);
        ui.speech_bubble(SpeechBubbleSpec {
            speaker: "青禾",
            body: ["今晚會看見它嗎？", "快看北邊！"][page],
            kind: [BubbleKind::Thought, BubbleKind::Shout][page],
            tail_end: page == 1,
        });
    }
}
