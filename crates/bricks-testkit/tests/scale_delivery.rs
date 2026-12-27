//! 雙滑塊的格點、方向、取消及半星評分的受控交付。
use bricks_behavior::{RangeSliderEngine, RangeThumb};

/// <summary>上限是額外格點，最後一段的長度可以短於步距。跨越整數邊界也不漏格。</summary>
#[test]
fn partial_last_step_is_reversible() {
    let mut e = RangeSliderEngine::new(0, 10, 3, 0, 0, 10).unwrap();
    e.active_thumb = RangeThumb::End;
    assert_eq!(e.step_active(-1), (0, 9));
    assert_eq!(e.step_active(1), (0, 10));
    assert_eq!(e.step_active(-2), (0, 6));
    e.rtl = true;
    assert_eq!(e.step_active(-2), (0, 10));
    let mut e =
        RangeSliderEngine::new(i32::MIN, i32::MAX, i32::MAX, 1, i32::MIN, i32::MAX).unwrap();
    assert_eq!(e.step_active(2), (i32::MAX - 1, i32::MAX));
    e.rtl = true;
    assert_eq!(e.step_active(i32::MAX), (i32::MIN, i32::MAX));
}

/// <summary>最小間距與步距不整除時，兩端都必須落在合法格點，不可落在裁切線上。</summary>
#[test]
fn gap_preserves_the_grid() {
    let mut e = RangeSliderEngine::new(0, 10, 3, 2, 0, 10).unwrap();
    assert_eq!(e.set_thumb(RangeThumb::Start, 99), (6, 10));
    assert_eq!(e.set_thumb(RangeThumb::End, -1), (6, 9));
    assert_eq!(e.step_active(-1), (6, 9));
}

use bricks_components::{
    EditError, RangeSliderSpec, RangeState, RateSpec, RatingState, ScaleHandle as H,
    ScaleKey as Key, ScaleValue, range_points,
};
use bricks_tokens::IdAllocator;

/// <summary>對照明確列出的所有合法格點，涵蓋不整除的末格、負值、退化間距和超過跨度的步距。</summary>
#[test]
fn exhaustive_small_grids() {
    for span in 1..=14 {
        let min = -7;
        let max = min + span;
        for step in 1..=span + 2 {
            let grid: Vec<_> = (min..=max)
                .filter(|v| *v == max || (*v - min) % step == 0)
                .collect();
            for gap in 0..=span {
                for raw in min - 1..=max + 1 {
                    let mut e = RangeSliderEngine::new(min, max, step, gap, raw, 0).unwrap();
                    for thumb in [RangeThumb::Start, RangeThumb::End] {
                        let (a, b) = e.set_thumb(thumb, raw);
                        assert!(grid.contains(&a) && grid.contains(&b) && b - a >= gap);
                        let possible = |v: i32| {
                            if thumb == RangeThumb::Start {
                                v <= b - gap
                            } else {
                                v >= a + gap
                            }
                        };
                        let cur = if thumb == RangeThumb::Start { a } else { b };
                        let previous = grid
                            .iter()
                            .copied()
                            .filter(|v| possible(*v) && *v < cur)
                            .max()
                            .unwrap_or(cur);
                        let next = grid
                            .iter()
                            .copied()
                            .find(|v| possible(*v) && *v > cur)
                            .unwrap_or(cur);
                        for (key, expected) in [(-1, previous), (1, next)] {
                            let mut test = e;
                            let (lo, hi) = test.step_active(key);
                            assert_eq!(if thumb == RangeThumb::Start { lo } else { hi }, expected);
                        }
                    }
                }
            }
        }
    }
}
/// <summary>供滑鼠與鍵盤測例重用含最小間距的區間。</summary>
fn range(ids: &mut IdAllocator) -> RangeState<'static> {
    RangeState::new(
        RangeSliderSpec {
            mount: ids.next_id().unwrap(),
            label: "費用",
            min: 0,
            max: 100,
            step: 5,
            start: 20,
            end: 80,
            disabled: false,
        },
        15,
    )
    .unwrap()
}
/// <summary>跨越另一端只改變預覽，取消不會送出任何資料，放開只交付一次。</summary>
#[test]
fn drag_is_transactional() {
    let mut field = range(&mut IdAllocator::new());
    let mut e = field.editor();
    let mut drag = e.press(20., 200.).unwrap();
    drag.move_to(e, 300., 200.).unwrap();
    let Some(ScaleValue::Range(shown)) = drag.preview(e) else {
        panic!()
    };
    assert_eq!(shown.range(), (65, 80));
    assert_eq!(field.range(), (20, 80));
    assert_eq!(e, field.editor());
    let c = drag.release(&mut e, 300., 200.).unwrap();
    assert!(drag.release(&mut e, 300., 200.).is_none());
    field.update(c).unwrap();
    assert_eq!(field.range(), (65, 80));
    assert_eq!(field.update(c), Err(EditError::Stale));
}
/// <summary>回填相同的資料與先停用再啟用都需撤銷手勢，不能將另一掛載的變更套在本欄。</summary>
#[test]
fn drag_invalidated_by_rebind() {
    let mut ids = IdAllocator::new();
    let mut field = range(&mut ids);
    let mut other = range(&mut ids);
    let mut e = field.editor();
    let d = e.press(140., 200.).unwrap();
    let c = d.release(&mut e, 180., 200.).unwrap();
    assert_eq!(other.update(c), Err(EditError::ForeignMount));
    field.reset(field.value()).unwrap();
    assert!(d.preview(field.editor()).is_none());
    assert_eq!(field.update(c), Err(EditError::Stale));
    let next = field.editor().key(H::Last, Key::End).unwrap();
    field.set_enabled(false).unwrap();
    assert!(field.editor().press(80., 200.).is_none());
    field.set_enabled(true).unwrap();
    assert_eq!(field.update(next), Err(EditError::Stale));
}
/// <summary>同一輪的多次輸入必須依序套用。水平鍵依方向，垂直增減方向永遠一致。</summary>
#[test]
fn mirrored_keys_and_points() {
    let mut field = range(&mut IdAllocator::new());
    let mut s = field.value();
    s.rtl = true;
    field.reset(s).unwrap();
    let (a, b) = range_points(s, 200.);
    assert!(a > b);
    let mut e = field.editor();
    assert_eq!(e.hit(a, 200.), Some(H::First));
    assert_eq!(e.hit(b, 200.), Some(H::Last));
    let first = e.key(H::First, Key::Left).unwrap();
    let second = e.key(H::Last, Key::Increase).unwrap();
    assert_eq!(field.update(second), Err(EditError::Stale));
    field.update(first).unwrap();
    field.update(second).unwrap();
    assert_eq!(field.range(), (25, 85));
    let home = field.editor().key(H::Last, Key::Home).unwrap();
    field.update(home).unwrap();
    assert_eq!(field.range(), (25, 40));
}
/// <summary>全跨度、重疊及極窄欄均可選到兩端；非法座標不開始手勢。</summary>
#[test]
fn coincident_handles_and_large_bounds() {
    let mut field = range(&mut IdAllocator::new());
    let s = RangeSliderEngine::new(i32::MIN, i32::MAX, 1, 0, 0, 0).unwrap();
    field.reset(s).unwrap();
    let mut e = field.editor();
    for (x, w) in [(f32::NAN, 1.), (0., 0.), (5., f32::INFINITY), (-1., 200.)] {
        assert!(e.press(x, w).is_none());
    }
    assert_eq!(e.hit(0.2, 1.), Some(H::First));
    assert_eq!(e.hit(0.8, 1.), Some(H::Last));
    let c = e
        .press(0.2, 1.)
        .unwrap()
        .release(&mut e, -200., 1.)
        .unwrap();
    field.update(c).unwrap();
    let c = e.press(0.8, 1.).unwrap().release(&mut e, 200., 1.).unwrap();
    field.update(c).unwrap();
    assert_eq!(field.range(), (i32::MIN, i32::MAX));
}
/// <summary>構造可清空或限整星的評分。</summary>
fn stars(half: bool, clear: bool) -> RatingState<'static> {
    RatingState::new(
        RateSpec {
            mount: IdAllocator::new().next_id().unwrap(),
            label: "評價",
            value_tenths: 0,
            max_stars: 5,
            allow_half: half,
            readonly: false,
        },
        clear,
    )
    .unwrap()
}
/// <summary>在同一顆星上多次移動只交付一次，重選才清空。外部改唯讀會使舊事件失效。</summary>
#[test]
fn half_star_clear_and_readonly() {
    let mut f = stars(true, true);
    let mut e = f.editor();
    for expected in [25, 0] {
        let mut d = e.press(82., 190.).unwrap();
        for _ in 0..5 {
            d.move_to(e, 84., 190.).unwrap();
        }
        f.update(d.release(&mut e, 84., 190.).unwrap()).unwrap();
        assert_eq!(f.value_tenths(), expected);
    }
    let old = e.key(H::First, Key::Increase).unwrap();
    let mut v = f.value();
    v.readonly = true;
    f.reset(v).unwrap();
    assert_eq!(f.update(old), Err(EditError::Stale));
    assert!(f.editor().key(H::First, Key::End).is_none());
    assert!(f.editor().press(10., 190.).is_none());
}
/// <summary>反向整星以最右側為第一顆，禁止清空時首鍵回到最小的合法分數。</summary>
#[test]
fn mirrored_whole_star_floor() {
    let mut f = stars(false, false);
    let mut s = f.value();
    s.rtl = true;
    f.reset(s).unwrap();
    let mut e = f.editor();
    f.update(
        e.press(189., 190.)
            .unwrap()
            .release(&mut e, 189., 190.)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(f.value_tenths(), 10);
    assert!(e.key(H::First, Key::Right).is_none());
    f.update(e.key(H::First, Key::Left).unwrap()).unwrap();
    assert_eq!(f.value_tenths(), 20);
    f.update(e.key(H::First, Key::Home).unwrap()).unwrap();
    assert_eq!(f.value_tenths(), 10);
}
