use bricks_visual_contract_lab::color::Color;
use bricks_visual_contract_lab::motion::{Curve, MotionSpec, ScalarMotion};
use std::time::Duration;

/// <summary>驗證半透明文字須先合成，且同一顏色在不同背景上的對比並不相同。</summary>
#[test]
fn translucent_color_uses_actual_composite_pair() {
    let text = Color::srgb(0x19, 0x21, 0x31);
    let white = Color::srgb(0xFF, 0xFF, 0xFF);
    let page = Color::srgb(0xF5, 0xF7, 0xFB);
    let half_text = Color::with_alpha(0x19, 0x21, 0x31, 127);

    assert!((text.contrast_ratio(white).unwrap() - 16.113_841).abs() < 0.000_01);
    let composite = half_text.composite_over(white).unwrap();
    assert_eq!(composite, Color::srgb(0x8C, 0x90, 0x98));
    assert!((composite.contrast_ratio(white).unwrap() - 3.202_296_8).abs() < 0.000_01);

    let page_composite = half_text.composite_over(page).unwrap();
    assert!((page_composite.contrast_ratio(page).unwrap() - 3.146_961).abs() < 0.000_01);
    assert!(half_text.relative_luminance().is_none());
    assert!(half_text.contrast_ratio(white).is_none());
    let translucent_background = Color::with_alpha(0xF5, 0xF7, 0xFB, 127);
    assert!(half_text.composite_over(translucent_background).is_none());
}

/// <summary>驗證狀態覆蓋層會改變實際背景，不能只檢查基礎角色的對比。</summary>
#[test]
fn overlay_changes_the_contrast_input() {
    let text = Color::srgb(0x19, 0x21, 0x31);
    let white = Color::srgb(0xFF, 0xFF, 0xFF);
    let overlay = Color::with_alpha(0x31, 0x54, 0xB8, 31);
    let hovered = overlay.composite_over(white).unwrap();

    assert_eq!(hovered, Color::srgb(0xE6, 0xEA, 0xF6));
    assert!((text.contrast_ratio(hovered).unwrap() - 13.400_953_8).abs() < 0.000_01);
}

/// <summary>驗證固定時間樣本的曲線值、單次完成通知與後續重複呼叫。</summary>
#[test]
fn motion_curve_and_completion_are_deterministic() {
    let spec = MotionSpec {
        duration: Duration::from_millis(1_000),
        curve: Curve::EaseInOutCubic,
    };
    let mut motion = ScalarMotion::start(0.0, 1.0, spec);

    assert!(motion.advance(Duration::from_millis(250), false).is_none());
    assert!((motion.value() - 0.0625).abs() < 0.000_01);
    motion.advance(Duration::from_millis(250), false);
    assert!((motion.value() - 0.5).abs() < 0.000_01);
    motion.advance(Duration::from_millis(250), false);
    assert!((motion.value() - 0.9375).abs() < 0.000_01);

    let completion = motion.advance(Duration::from_millis(250), false).unwrap();
    assert_eq!(completion.sequence, 1);
    assert!((motion.value() - 1.0).abs() < 0.000_01);
    assert!(motion.advance(Duration::from_secs(5), false).is_none());
}

/// <summary>驗證反轉從目前值開始，新序列只完成一次，取消後不再通知。</summary>
#[test]
fn interruption_retarget_and_cancel_keep_one_completion() {
    let spec = MotionSpec {
        duration: Duration::from_secs(1),
        curve: Curve::EaseInOutCubic,
    };
    let mut motion = ScalarMotion::start(0.0, 1.0, spec);
    motion.advance(Duration::from_millis(250), false);
    let visible_value = motion.value();

    assert_eq!(motion.retarget(0.0, spec), 2);
    assert!((motion.value() - visible_value).abs() < 0.000_01);
    let completion = motion.advance(Duration::from_secs(1), false).unwrap();
    assert_eq!(completion.sequence, 2);
    assert_eq!(motion.value(), 0.0);
    assert!(motion.advance(Duration::from_secs(1), false).is_none());

    motion.retarget(1.0, spec);
    motion.cancel();
    assert!(motion.advance(Duration::from_secs(1), false).is_none());
}

/// <summary>驗證減少動效直接到達目標並只完成一次，零時長亦同。</summary>
#[test]
fn reduced_motion_finishes_without_intermediate_frames() {
    let spec = MotionSpec {
        duration: Duration::from_secs(1),
        curve: Curve::EaseInOutCubic,
    };
    let mut motion = ScalarMotion::start(0.0, 1.0, spec);
    let completion = motion.advance(Duration::ZERO, true).unwrap();
    assert_eq!(completion.sequence, 1);
    assert_eq!(motion.value(), 1.0);
    assert!(motion.advance(Duration::ZERO, true).is_none());

    let immediate = MotionSpec {
        duration: Duration::ZERO,
        curve: Curve::Linear,
    };
    let mut instant = ScalarMotion::start(2.0, 5.0, immediate);
    assert_eq!(instant.value(), 5.0);
    assert_eq!(instant.advance(Duration::ZERO, false).unwrap().sequence, 1);
}

/// <summary>驗證有限但反號的極端端點，不會因差值溢位而產生非數值。</summary>
#[test]
fn finite_extreme_endpoints_keep_interpolation_finite() {
    let spec = MotionSpec {
        duration: Duration::from_secs(1),
        curve: Curve::Linear,
    };
    let mut motion = ScalarMotion::start(-f32::MAX, f32::MAX, spec);

    assert!(motion.advance(Duration::from_millis(500), false).is_none());
    assert_eq!(motion.value(), 0.0);
    assert_eq!(
        motion
            .advance(Duration::from_millis(500), false)
            .unwrap()
            .sequence,
        1
    );
    assert_eq!(motion.value(), f32::MAX);
}

/// <summary>驗證建立時間軸時拒絕非有限起點或目標。</summary>
#[test]
#[should_panic(expected = "motion endpoints must be finite")]
fn start_rejects_non_finite_endpoints() {
    let _ = ScalarMotion::start(
        f32::NAN,
        1.0,
        MotionSpec {
            duration: Duration::from_secs(1),
            curve: Curve::Linear,
        },
    );
}

/// <summary>驗證中途轉向新目標時同樣拒絕非有限端點。</summary>
#[test]
#[should_panic(expected = "motion endpoints must be finite")]
fn retarget_rejects_non_finite_target() {
    let spec = MotionSpec {
        duration: Duration::from_secs(1),
        curve: Curve::Linear,
    };
    let mut motion = ScalarMotion::start(0.0, 1.0, spec);

    let _ = motion.retarget(f32::INFINITY, spec);
}
