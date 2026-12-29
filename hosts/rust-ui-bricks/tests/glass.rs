//! 由公開入口重播玻璃調整、合成像素和材質快取。
mod support;
use rust_ui_bricks::{
    Canvas,
    egui::{self, Color32, ColorImage, Event, Key, Pos2, Rect, pos2, vec2},
    prelude::*,
};
use std::sync::Arc;
use support::{Result, Window};

/// <summary>模擬同一張長卡捲動。鏡片中間應保持背景原座標，即使上下邊緣都捲出了視窗。</summary>
#[test]
fn glass_background_tracks_the_viewport() -> Result<()> {
    let ctx = egui::Context::default();
    let mut canvas = Canvas::default();
    let base = Theme::Midnight.palette();
    let mut sample = |y: i32, height: i32, blur: u8| -> Result<Vec<u8>> {
        let t = base.with_glass(GlassStyle {
            opacity: 0,
            blur,
            ..GlassStyle::REGULAR
        });
        let frame = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400., 240.))),
                ..Default::default()
            },
            |ctx| {
                t.central_panel(ctx, 0, |ui| {
                    rust_ui_bricks::skin::Sheet {
                        ui,
                        t,
                        key: "scroll",
                        origin: Pos2::ZERO,
                        zoom: 1.,
                    }
                    .card((10, y, 380, height));
                });
            },
        );
        canvas.update(&frame.textures_delta);
        let pixels = canvas.paint(&ctx, frame, [400, 240])?;
        Ok(pixels
            .as_chunks::<{ 4 * 400 }>()
            .0
            .iter()
            .skip(50)
            .take(140)
            .flat_map(|row| row[4 * 50..4 * 350].iter().copied())
            .collect())
    };
    let full = sample(5, 230, 0)?;
    let clipped = sample(-480, 900, 0)?;
    assert!(full.iter().zip(&clipped).all(|(a, b)| a.abs_diff(*b) <= 1));
    if !base.uses_opaque_glass() {
        assert!(clipped != sample(-480, 900, 80)?);
    }
    Ok(())
}

/// <summary>透過原生輔助節點拖曳和按鍵。開關和預設不可重建內容或丟失編輯值。</summary>
#[test]
fn glass_editor_interactions() -> Result<()> {
    let mut w = Window::new((GlassStyle::default(), false), |state, ui| {
        ui.glass_panel("trip", state.0, None, |panel| {
            panel.switch("出發前提醒", &mut state.1);
        });
        ui.glass_editor(&mut state.0);
    });
    w.width = 340.;
    w.click("出發前提醒")?;
    w.click("清透玻璃")?;
    assert_eq!(w.state, (GlassStyle::CLEAR, true));
    let slider = w.rect("背景模糊")?;
    w.drag(slider.center(), slider.right_center());
    assert_eq!(w.state.0.blur, 100);
    w.press(Key::ArrowLeft);
    assert_eq!(w.state.0.blur, 99);
    let adjusted = w.state.0;
    w.click("減少透明度")?;
    assert!(w.state.0.reduce_transparency);
    assert!(w.rect("背景模糊").is_err());
    w.width = 900.;
    w.click("減少透明度")?;
    assert_eq!(w.state, (adjusted, true));
    w.click("霧面玻璃")?;
    assert_eq!(w.state, (GlassStyle::FROSTED, true));
    Ok(())
}

/// <summary>以高頻圖案檢驗真正的背景柔焦和邊緣偏折，連續兩幀重用同一份圖片。</summary>
#[test]
fn glass_pixels_and_texture_lifetime() -> Result<()> {
    let ctx = egui::Context::default();
    let mut canvas = Canvas::default();
    let mut image = ColorImage::filled([320, 180], Color32::from_rgb(240, 32, 16));
    for y in 0..180 {
        for x in 0..320 {
            if (x + y) % 21 < 9 {
                image[(x, y)] = Color32::from_rgb(32, 128, 248);
            }
        }
    }
    let image = Arc::new(image);
    let base = GlassStyle::REGULAR;
    let draw = |style: GlassStyle, events: Vec<Event>, motion: bool| {
        let mut calls = 0;
        let frame = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400., 240.))),
                events,
                ..Default::default()
            },
            |ctx| {
                show(ctx, &mut Theme::Frost, |page| {
                    if !motion {
                        page.native().style_mut().animation_time = 0.;
                    }
                    page.glass_panel("glass", style, Some(image.clone()), |panel| {
                        calls += 1;
                        panel
                            .native()
                            .allocate_exact_size(vec2(64., 60.), egui::Sense::hover());
                    });
                });
            },
        );
        assert_eq!(calls, 1);
        frame
    };
    let mut pixels = |frame: egui::FullOutput| {
        canvas.update(&frame.textures_delta);
        canvas.paint(&ctx, frame, [400, 240])
    };
    let first = pixels(draw(base, vec![], true))?;
    let repeated = draw(base, vec![], true);
    assert!(repeated.textures_delta.set.is_empty());
    assert!(first == pixels(repeated)?);
    let palette = Theme::Frost.palette().with_glass(base);
    if !palette.uses_opaque_glass() {
        for style in [
            GlassStyle { opacity: 0, ..base },
            GlassStyle { blur: 0, ..base },
            GlassStyle {
                refraction: 0,
                ..base
            },
            GlassStyle { tint: 100, ..base },
            GlassStyle {
                highlight: 0,
                ..base
            },
        ] {
            assert!(first != pixels(draw(style, vec![], true))?, "{style:?}");
        }
        let hover = vec![Event::PointerMoved(pos2(70., 90.))];
        let glint = pixels(draw(base, hover, true))?;
        assert_eq!(first == glint, palette.reduced_motion());
        assert!(first == pixels(draw(base, vec![], false))?);
    }
    let opaque = GlassStyle {
        reduce_transparency: true,
        ..base
    };
    let alternate = GlassStyle {
        reduce_transparency: true,
        ..GlassStyle::CLEAR
    };
    assert!(pixels(draw(opaque, vec![], true))? == pixels(draw(alternate, vec![], true))?);
    for _ in 0..3 {
        let frame = ctx.run(egui::RawInput::default(), |_| {});
        canvas.update(&frame.textures_delta);
    }
    assert_eq!(Arc::strong_count(&image), 1);
    Ok(())
}
