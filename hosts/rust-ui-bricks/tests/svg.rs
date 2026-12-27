//! 在獨立測試程序中量測，避免其他測試執行緒的配置混入計數。
use rust_ui_bricks::{Canvas, brand_mark, egui, svg::Player};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{
    alloc::System,
    hint::black_box,
    time::{Duration, Instant},
};

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

/// <summary>實際走原生圖層上傳和合成，檢查像素差異、隱藏、暫停、失效時間、恢復與長時間循環。</summary>
#[test]
fn native_vector_lifecycle() -> Result<(), String> {
    declarative_rotation()?;
    let ctx = egui::Context::default();
    let mut canvas = Canvas::default();
    let mut draw = |ms, dark| {
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                brand_mark(dark).paint(
                    ui,
                    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(192., 192.)),
                    Duration::from_millis(ms),
                );
            });
        });
        let uploads = output.textures_delta.set.len();
        canvas.update(&output.textures_delta);
        canvas
            .paint(&ctx, output, [192, 192])
            .map(|rgba| (rgba, uploads))
    };
    let (rest, _) = draw(0, false)?;
    let (open, count) = draw(2440, false)?;
    assert_eq!(count, 0);
    assert!(rest.iter().zip(&open).filter(|(a, b)| a != b).count() > 3000);
    let (light, _) = draw(4680, false)?;
    assert_ne!(light, open);
    assert_eq!(draw(4680, false)?, (light, 0));
    assert_ne!(draw(0, true)?.0, rest);
    assert_eq!(draw(0, false)?, (rest, 0));

    let mut p = Player::default();
    p.advance(0., true, false);
    let t = p.advance(0.125, true, false);
    assert_eq!(t, Duration::from_millis(125));
    p.set_paused(true);
    assert_eq!(p.advance(0.25, true, false), t);
    p.set_paused(false);
    for now in [500., f64::NAN, 501., 503., 12.] {
        assert_eq!(p.advance(now, true, false), t);
    }
    assert_eq!(p.advance(12.125, false, false), t);
    assert_eq!(p.advance(12.25, true, false), t);
    assert_eq!(p.advance(12.375, true, false), t * 2);
    assert!(p.advance(12.5, true, true).is_zero());
    let art = brand_mark(false);
    let start = Instant::now();
    let meter = Region::new(GLOBAL);
    for tick in 0..100_000 {
        let time = p.advance(f64::from(tick) / 60., true, false);
        for i in 0..art.layers.len() {
            black_box(art.sample(i, time));
        }
    }
    let measured = meter.change();
    println!(
        "十萬幀時間軸及全圖層取樣 {:?} {:?}",
        start.elapsed(),
        measured
    );
    assert_eq!(
        (
            measured.allocations,
            measured.reallocations,
            measured.deallocations
        ),
        (0, 0, 0)
    );
    Ok(())
}

/// <summary>檢查宣告式旋轉中心、內層透明度和非品牌圖的四邊形位置。</summary>
fn declarative_rotation() -> Result<(), String> {
    static ART: rust_ui_bricks::svg::Asset = rust_ui_bricks::include_svg!("examples/orbit.svg");
    let p = ART
        .sample(2, Duration::from_millis(500))
        .ok_or("缺少透明度軌道")?;
    assert!((p.radians - std::f32::consts::FRAC_PI_2).abs() < 0.00001);
    assert!((p.offset[0] - 40.).abs() < 0.0001 && p.offset[1].abs() < 0.0001);
    assert!((p.opacity - 0.45).abs() < 0.0001);
    assert_eq!(
        ART.sample(2, Duration::ZERO),
        ART.sample(2, Duration::from_secs(2))
    );
    Ok(())
}
