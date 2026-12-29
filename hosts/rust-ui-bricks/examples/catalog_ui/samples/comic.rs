use rust_ui_bricks::prelude::*;
/// <summary>切換分鏡，觀察場景、旁白和氣泡語氣。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut page = 0;
    move |ui| {
        ui.segments(&["晨光", "入夜"], &mut page);
        if let (Some(mount), Some(id)) = (MountId::from_raw(1), ImageAssetId::from_raw(1)) {
            let mut layer = ImageLayerSpec::new(id, Color::DEEP_INK);
            layer.scrim_opacity_pct = 5;
            // 海岸的太陽在畫面左上，極光則跨過山脊。按題材保留寬幅取景的主體。
            layer.focal_y_pct = [22, 35][page];
            ui.comic_panel(
                ComicPanelSpec {
                    mount,
                    panel_index: page as u8 + 1,
                    caption: Some(["晨光照亮海岸。", "極光出現在山脊上。"][page]),
                    sfx_text: Some(["沙沙…", "咻！"][page]),
                    artwork: Some(layer),
                    tilted: page == 1,
                },
                Some(([Cover::Sea, Cover::Aurora][page], 16. / 9.)),
            );
            ui.speech_bubble(SpeechBubbleSpec {
                speaker: "青禾",
                body: ["今晚會看見它嗎？", "快看北邊！"][page],
                kind: [BubbleKind::Thought, BubbleKind::Shout][page],
                tail_end: page == 1,
            });
        }
    }
}
