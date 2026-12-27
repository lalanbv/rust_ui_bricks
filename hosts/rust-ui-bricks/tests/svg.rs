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
    runtime_lifecycle()?;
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

/// <summary>在相同的合成器繪製匯入圖片，檢查播放、資源替換、錯誤回復及最後一份持有者的釋放。</summary>
fn runtime_lifecycle() -> Result<(), String> {
    use rust_ui_bricks::svg::{Asset, Document};
    const BYTES: &[u8] = include_bytes!("../examples/orbit.svg");
    static BAKED: Asset = rust_ui_bricks::include_svg!("examples/orbit.svg");
    let ctx = egui::Context::default();
    let other = egui::Context::default();
    let mut canvas = Canvas::default();
    let mut image = Document::from_bytes(BYTES, 256)?.upload(&ctx)?;
    assert!(image.belongs_to(&ctx));
    assert!(!image.belongs_to(&other));
    assert!(image.is_animated());
    assert_eq!(image.longest_cycle(), Some(Duration::from_secs(2)));
    assert_eq!(image.sha256(), BAKED.sha256);
    assert_eq!(image.view_box(), BAKED.view_box);
    assert_eq!(image.layer_count(), BAKED.layers.len());
    for tick in [0, 1, 500, 777, 1000, 2000, 34001] {
        let time = Duration::from_millis(tick);
        for i in 0..=image.layer_count() {
            assert_eq!(image.sample(i, time), BAKED.sample(i, time));
        }
    }
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(192., 192.));
    let _ = other.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            assert!(!image.paint(ui, rect, Duration::ZERO));
        });
    });
    let mut frame = |millis, embedded| {
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let time = Duration::from_millis(millis);
                if embedded {
                    BAKED.paint(ui, rect, time);
                } else {
                    assert!(image.paint(ui, rect, time));
                }
            });
        });
        let uploads = output.textures_delta.set.len();
        canvas.update(&output.textures_delta);
        canvas
            .paint(&ctx, output, [192, 192])
            .map(|pixels| (pixels, uploads))
    };
    let first = frame(0, false)?.0;
    let turned = frame(500, false)?;
    assert_ne!(first, turned.0);
    assert_eq!(turned.1, 0);
    assert_eq!(frame(500, false)?, turned);
    assert_eq!(frame(500, true)?.0, turned.0);
    let start = Instant::now();
    let meter = Region::new(GLOBAL);
    for tick in 0..100_000 {
        let time = Duration::from_millis(tick * 16);
        for i in 0..image.layer_count() {
            black_box(image.sample(i, time));
        }
    }
    let measured = meter.change();
    println!("匯入圖形十萬幀取樣 {:?} {:?}", start.elapsed(), measured);
    assert_eq!(
        (
            measured.allocations,
            measured.deallocations,
            measured.reallocations
        ),
        (0, 0, 0)
    );
    // 裝置拒絕候選圖時，既有畫面及其全部圖層仍然有效。
    let _ = ctx.run(
        egui::RawInput {
            max_texture_side: Some(1024),
            ..Default::default()
        },
        |_| {},
    );
    let square = br#"<svg viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#;
    assert!(
        image
            .replace(&ctx, Document::from_bytes(square, 1025)?)
            .is_err()
    );
    assert_eq!(image.sha256(), BAKED.sha256);
    let old = image.layer_count();
    image.replace(&ctx, Document::from_bytes(square, 32)?)?;
    assert!(!image.is_animated());
    assert_eq!(image.longest_cycle(), None);
    let delta = ctx.run(Default::default(), |_| {}).textures_delta;
    assert_eq!(delta.free.len(), old);
    assert_eq!(delta.set.len(), 1);
    let mut previous = delta.set[0].0;
    // 避免只觀察單次換圖。每次交替都必須恰好撤銷上一個紋理，最後一個在卸載時撤銷。
    for n in 0..1000 {
        image.replace(&ctx, Document::from_bytes(square, 32 + n % 2)?)?;
        let delta = ctx.run(Default::default(), |_| {}).textures_delta;
        assert_eq!(delta.free, [previous]);
        assert_eq!(delta.set.len(), 1);
        previous = delta.set[0].0;
    }
    drop(image);
    assert_eq!(
        ctx.run(Default::default(), |_| {}).textures_delta.free,
        [previous]
    );
    assert!(
        ctx.run(Default::default(), |_| {})
            .textures_delta
            .free
            .is_empty()
    );
    println!("匯入圖形連續替換 1000 次，逐次核對紋理識別與最後一次卸載");
    Ok(())
}
