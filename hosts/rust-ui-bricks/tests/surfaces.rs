//! 從套件公開介面驗證分欄間距、命中區與兩種卡片的繪製結果，不依賴設定頁。
use rust_ui_bricks::{
    egui::{self, Rect, Shape, vec2},
    prelude::*,
    skin::{self, Sheet},
};

/// <summary>在相同尺寸下，外框與裝飾應完全一致。閉包只會執行一次，離開後還原上層的明暗及間距。</summary>
#[test]
fn automatic_and_positioned_cards_match() {
    let ctx = egui::Context::default();
    let mut signatures = Vec::new();
    for material in SurfaceStyle::ALL {
        for density in Density::ALL {
            for radius in RadiusScale::ALL {
                let mut calls = 0;
                let t = Theme::Midnight
                    .palette()
                    .with_surface(material, radius, density);
                let mut area = Rect::NOTHING;
                let frame = ctx.run(egui::RawInput::default(), |ctx| {
                    show(ctx, &mut Theme::Frost, |page| {
                        let outer = page.native().spacing().item_spacing;
                        page.styled(t, |inner| {
                            assert!(inner.native().visuals().dark_mode);
                            let start = inner.native().next_widget_position();
                            let content = inner.card("demo", |card| {
                                calls += 1;
                                card.native()
                                    .allocate_exact_size(vec2(64., 72.), egui::Sense::hover())
                                    .0
                            });
                            area = Rect::from_min_size(
                                start,
                                vec2(
                                    inner.native().available_width(),
                                    content.height() + 2. * f32::from(t.cards.inset()),
                                ),
                            );
                            assert_eq!(content.top() - start.y, f32::from(t.cards.inset()));
                            assert_eq!(
                                inner.native().next_widget_position().y - area.bottom(),
                                t.cards.spacing().y
                            );
                            Sheet {
                                ui: inner.native(),
                                origin: start,
                                key: "copy",
                                t,
                                zoom: 1.,
                            }
                            .card((
                                0,
                                0,
                                area.width() as i32,
                                area.height() as i32,
                            ));
                        });
                        assert_eq!(outer, page.native().spacing().item_spacing);
                        assert!(!page.native().visuals().dark_mode);
                    });
                });
                assert_eq!(calls, 1);
                let shapes: Vec<_> = frame
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        Shape::Vec(parts) if !parts.is_empty() => Some(parts),
                        _ => None,
                    })
                    .collect();
                assert_eq!(shapes.len(), 2, "{material:?} {density:?} {radius:?}");
                assert_eq!(shapes[0], shapes[1]);
                assert!(
                    shapes[0]
                        .iter()
                        .all(|s| s.visual_bounding_rect().is_finite())
                );
                if density == Density::Normal && radius == RadiusScale::Rounded {
                    assert!(!signatures.contains(shapes[0]), "材質外觀重複 {material:?}");
                    signatures.push(shapes[0].clone());
                }
            }
        }
    }
    assert_eq!(signatures.len(), 12);
}

/// <summary>切換密度後實際欄距與列距同步改變，內層仍保留原本的輸入識別。</summary>
#[test]
fn density_changes_geometry_without_losing_focus() {
    let ctx = egui::Context::default();
    skin::fonts(&ctx);
    let mut text = "同一筆內容".to_string();
    let mut focused = None;
    for (density, expected) in [
        (Density::Normal, 16.),
        (Density::Comfortable, 20.),
        (Density::Compact, 12.),
    ] {
        let mut columns = vec![];
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            show(ctx, &mut Theme::Frost, |page| {
                let t =
                    page.palette()
                        .with_surface(SurfaceStyle::Glass, RadiusScale::Sharp, density);
                page.styled(t, |ui| {
                    ui.weighted_grid("columns", &[1, 1], 180, |i, col| {
                        columns.push(col.native().max_rect());
                        if i == 0 {
                            col.card("form", |card| {
                                let id = card.native().id().with("input");
                                let input = card.input_response(id, "名稱", &mut text, false);
                                if let Some(prev) = focused {
                                    assert_eq!(input.id, prev);
                                    assert!(input.has_focus());
                                } else {
                                    input.request_focus();
                                    focused = Some(input.id);
                                }
                            });
                        }
                    });
                });
            });
        });
        assert_eq!(columns[1].left() - columns[0].right(), expected);
    }
}
