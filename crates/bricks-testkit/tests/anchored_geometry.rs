//! 與彈層定位及首版設計規格共用的固定向量。參考模型只從四邊可用距離推導是否存在完整解。
use bricks_behavior::{
    FloatingMiddlewareInput, FloatingSide, Placement, PositionInput, Rect,
    compute_floating_position, solve_placement,
};
use bricks_tokens::{BricksError, GeometryRevision};

/// <summary>由左、上、寬、高建立半開矩形。</summary>
fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// <summary>400 × 300 容器扣除四邊各 8 像素，固定使用 8 像素間距。</summary>
fn sample() -> Result<FloatingMiddlewareInput, BricksError> {
    Ok(FloatingMiddlewareInput {
        geometry_revision: GeometryRevision::try_from(1)?,
        anchor: rect(100, 100, 120, 20),
        viewport: rect(0, 0, 400, 300),
        content_width: 160,
        content_height: 80,
        main_axis_offset: 8,
        cross_axis_offset: 0,
        viewport_padding: 8,
        arrow_size: 10,
        arrow_padding: 6,
        preferred: Placement::BottomStart,
        enable_flip: true,
        enable_shift: true,
    })
}

/// <summary>OVL-21、OVL-23、OVL-24。加高後上下兩側放不下，右側起始對齊可免平移，箭頭與動畫原點一起換邊，錨點不動。</summary>
#[test]
fn reference_vectors() -> Result<(), BricksError> {
    let mut input = sample()?;
    let small = compute_floating_position(input);
    assert_eq!(small.origin(input.arrow_size), [60, 0]);
    assert_eq!(
        (small.placement, small.rect),
        (Placement::BottomStart, rect(100, 128, 160, 80))
    );
    assert_eq!(
        (small.arrow.attached_side, small.arrow.offset_px),
        (FloatingSide::Top, 55)
    );
    input.content_height = 180;
    let large = compute_floating_position(input);
    assert_eq!(
        (large.placement, large.rect),
        (Placement::RightStart, rect(228, 100, 160, 180))
    );
    assert_eq!(
        (large.arrow.attached_side, large.arrow.offset_px),
        (FloatingSide::Left, 6)
    );
    assert_eq!(large.arrow.center_offset_px, -1);
    assert_eq!(large.origin(input.arrow_size), [0, 11]);
    assert_eq!(input.anchor, rect(100, 100, 120, 20));
    assert_eq!(input.viewport, rect(0, 0, 400, 300));
    assert_eq!(compute_floating_position(input), large);
    assert!(large.flipped && !large.shifted);
    Ok(())
}

/// <summary>評估右側時可以縱移十像素。直接把下方矩形往上推兩像素會遮住原按鈕。</summary>
#[test]
fn prefer_cross_axis_repair_to_overlapping_trigger() -> Result<(), BricksError> {
    let input = FloatingMiddlewareInput {
        anchor: rect(20, 10, 36, 22),
        viewport: rect(0, 0, 300, 200),
        content_width: 60,
        content_height: 170,
        main_axis_offset: 0,
        cross_axis_offset: 30,
        viewport_padding: 0,
        ..sample()?
    };
    let panel = compute_floating_position(input);
    assert_eq!(panel.rect, rect(56, 30, 60, 170));
    assert_eq!(panel.placement, Placement::RightStart);
    assert!(panel.flipped && panel.shifted);
    assert_eq!(panel.available_height, 200);
    Ok(())
}

/// <summary>沒有內容、沒有錨點或缺少版次不能宣稱整個面板位置有效。</summary>
#[test]
fn degenerate_plans_never_fit() -> Result<(), BricksError> {
    let sample = sample()?;
    let good = PositionInput {
        geometry_revision: sample.geometry_revision,
        anchor: sample.anchor,
        viewport: sample.viewport,
        content_width: 160,
        content_height: 80,
        offset: 8,
        preferred: sample.preferred,
    };
    assert!(solve_placement(good).fits_without_overflow);
    for bad in [
        PositionInput {
            content_width: 0,
            ..good
        },
        PositionInput {
            content_height: -1,
            ..good
        },
        PositionInput {
            geometry_revision: GeometryRevision::INVALID,
            ..good
        },
        PositionInput {
            anchor: rect(100, 100, 0, 16),
            ..good
        },
    ] {
        assert!(!solve_placement(bad).fits_without_overflow, "{bad:?}");
    }
    Ok(())
}

use bricks_behavior::{
    DismissPolicy, DismissReason, FocusScope, LayerClass, Modality, OpenOverlayRequest,
    OverlayArbiter, OverlayKind, ScrollPolicy,
    overlay::{compute_oriented, geometry::*},
};
use bricks_tokens::{Direction, MountId, OverlayId, RuntimeId, WindowId};

/// <summary>與候選矩形計算獨立。只比較錨點四邊到裁切邊界的剩餘空間。</summary>
fn fits(a: Rect, v: Rect, w: i32, h: i32, gap: i32) -> bool {
    (w <= v.width && h + gap <= (a.y - v.y).max(v.bottom() - a.bottom()))
        || (h <= v.height && w + gap <= (a.x - v.x).max(v.right() - a.right()))
}

/// <summary>OVL-J。九個錨點、十二種偏好、兩種方向及正負平移。可完整放下時絕不縮小或覆蓋來源。</summary>
#[test]
fn compare_to_four_edge_model() -> Result<(), BricksError> {
    let base = sample()?;
    let vp = rect(8, 8, 384, 284);
    let mut cases = 0;
    for x in [8, 181, 356] {
        for y in [8, 139, 270] {
            let a = rect(x, y, 36, 22);
            for preferred in Placement::ALL_TWELVE {
                for direction in [Direction::Ltr, Direction::Rtl] {
                    for (w, h) in [
                        (40, 24),
                        (80, 260),
                        (160, 80),
                        (160, 180),
                        (320, 92),
                        (380, 278),
                        (384, 284),
                        (385, 288),
                    ] {
                        for offset in [-160, 0, 30, 180] {
                            cases += 1;
                            let g = FloatingMiddlewareInput {
                                anchor: a,
                                preferred,
                                content_width: w,
                                content_height: h,
                                cross_axis_offset: offset,
                                ..base
                            };
                            let p = compute_oriented(g, direction, None);
                            let r = p.rect;
                            assert_eq!(p, compute_oriented(g, direction, None));
                            assert!(
                                r.x >= vp.x
                                    && r.right() <= vp.right()
                                    && r.y >= vp.y
                                    && r.bottom() <= vp.bottom()
                            );
                            let qualified = p.available_width >= w && p.available_height >= h;
                            assert_eq!(qualified, fits(a, vp, w, h, 8), "{p:?} {g:?}");
                            if qualified {
                                assert_eq!((r.width, r.height), (w, h));
                                assert!(match p.placement.side() {
                                    FloatingSide::Top => r.bottom() + 8 == a.y,
                                    FloatingSide::Bottom => r.y == a.bottom() + 8,
                                    FloatingSide::Left => r.right() + 8 == a.x,
                                    FloatingSide::Right => r.x == a.right() + 8,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(cases, 6912);
    Ok(())
}

/// <summary>邏輯起始與結束只翻轉水平對齊。等成本候選才使用上一個已確認的實際方向。</summary>
#[test]
fn direction_and_acknowledged_side_break_ties() -> Result<(), BricksError> {
    let g = sample()?;
    let rtl = compute_oriented(g, Direction::Rtl, None);
    assert_eq!(rtl.placement, Placement::BottomEnd);
    assert_eq!(rtl.rect, rect(60, 128, 160, 80));
    let middle = FloatingMiddlewareInput {
        anchor: rect(180, 140, 40, 20),
        content_width: 80,
        content_height: 160,
        ..g
    };
    let last = Some(Placement::LeftCenter);
    assert_eq!(
        compute_oriented(middle, Direction::Ltr, None).placement,
        Placement::RightCenter
    );
    assert_eq!(
        compute_oriented(middle, Direction::Ltr, last).placement,
        Placement::LeftCenter
    );
    assert_eq!(
        compute_oriented(g, Direction::Ltr, last).placement,
        Placement::BottomStart
    );
    Ok(())
}

type Stack = OverlayArbiter<2>;

/// <summary>各視窗均從相同彈層編號及第一個幾何版次開始。</summary>
fn open(stack: &mut Stack, window: u64) -> Result<CoordinateSpace, BricksError> {
    open_id(stack, window, 4)
}

/// <summary>同一個視窗可同時開啟兩層，從指定編號建立仍然獨立的呈現來源。</summary>
fn open_id(stack: &mut Stack, window: u64, id: u64) -> Result<CoordinateSpace, BricksError> {
    let ticket = stack.open(OpenOverlayRequest {
        overlay_id: OverlayId::try_from(id)?,
        kind: OverlayKind::Popover,
        source_scope: None,
        trigger_mount: Some(MountId::try_from(3)?),
        modality: Modality::NonModal,
        focus_scope: FocusScope::RestoreOnly,
        dismiss: DismissPolicy {
            escape: true,
            outside_pointer: true,
            interceptable: false,
        },
        scroll: ScrollPolicy::Reposition,
        layer: LayerClass::Popover,
        opening_input: None,
        geometry_revision: GeometryRevision::try_from(1)?,
    })?;
    Ok(CoordinateSpace {
        runtime: RuntimeId::try_from(1)?,
        window: WindowId::try_from(window)?,
        container: MountId::try_from(2)?,
        open: ticket,
    })
}

/// <summary>同一個量測來源的可比矩形。</summary>
fn reading(space: CoordinateSpace, id: u64, rect: Rect) -> Result<Measurement, BricksError> {
    Ok(Measurement {
        space,
        revision: GeometryRevision::try_from(id)?,
        rect,
    })
}

/// <summary>將編號綁到量測時的視口及按鈕。</summary>
fn frame(space: CoordinateSpace, id: u64) -> Result<AnchorFrame, BricksError> {
    AnchorFrame::new(
        reading(space, id, rect(100, 100, 120, 20))?,
        reading(space, id, rect(0, 0, 400, 300))?,
        [8; 4],
    )
}

/// <summary>面板不可低於 100 × 60，每側與錨點至少相距八像素。</summary>
fn policy() -> AnchorPolicy {
    AnchorPolicy {
        minimum: [100, 60],
        gap: 8,
        preferred: Placement::BottomStart,
        direction: Direction::Ltr,
        arrow_size: 10,
        arrow_padding: 6,
    }
}

/// <summary>檢查呼叫端確實收到可投影的候選。</summary>
fn project(next: LayoutStep) -> Result<Projection, BricksError> {
    match next {
        LayoutStep::Project(p) => Ok(p),
        _ => Err(BricksError::invalid("test.project")),
    }
}

/// <summary>檢查呼叫端確實需要再次量測。</summary>
fn retry(next: LayoutStep) -> Result<Remeasure, BricksError> {
    match next {
        LayoutStep::Remeasure(t) => Ok(t),
        _ => Err(BricksError::invalid("test.retry")),
    }
}

/// <summary>OVL-19、OVL-20。安全區與兩層裁切共同生效，拒絕錯誤容器、版次、座標溢位與非法邊距。</summary>
#[test]
fn clipping_follows_keyboard_and_ancestors() -> Result<(), BricksError> {
    let mut s = Stack::new();
    let space = open(&mut s, 1)?;
    let mut layout = AnchorLayout::attach(&mut s, space)?;
    let anchor = reading(space, 1, rect(100, 100, 120, 20))?;
    let area = reading(space, 1, rect(0, 0, 400, 300))?;
    let f = AnchorFrame::new(anchor, area, [8, 10, 20, 18])?;
    assert_eq!(f.viewport(), rect(8, 10, 372, 272));
    let bad = CoordinateSpace {
        container: MountId::try_from(9)?,
        ..space
    };
    assert!(f.clip(reading(bad, 1, area.rect)?).is_err());
    assert!(f.clip(reading(space, 2, area.rect)?).is_err());
    assert!(f.clip(reading(space, 1, rect(i32::MAX, 0, 2, 4))?).is_err());
    assert!(AnchorFrame::new(anchor, area, [0, -1, 0, 0]).is_err());
    assert!(
        AnchorLayout::attach(
            &mut s,
            CoordinateSpace {
                window: WindowId::INVALID,
                ..space
            }
        )
        .is_err()
    );
    let keyboard = f
        .clip(reading(space, 1, rect(0, 0, 400, 172))?)?
        .clip(reading(space, 1, rect(36, 10, 300, 205))?)?;
    assert_eq!(keyboard.viewport(), rect(36, 10, 300, 162));
    let p = project(layout.measured(&s, keyboard, policy(), [160, 80])?)?;
    assert_eq!(p.plan().rect, rect(100, 12, 160, 80));
    assert!(s.advance_geometry(space.open, GeometryRevision::try_from(2)?));
    let cropped = frame(space, 2)?.clip(reading(space, 2, rect(0, 0, 400, 100))?)?;
    assert_eq!(
        layout.measured(&s, cropped, policy(), [160, 80])?,
        LayoutStep::Fallback(Fallback::HiddenAnchor)
    );
    Ok(())
}

/// <summary>OVL-25。不可縮小的內容直接回退，允許縮小的內容至多進行第二次量測，修正不得增長另一軸。</summary>
#[test]
fn only_one_bounded_correction() -> Result<(), BricksError> {
    let mut s = Stack::new();
    let space = open(&mut s, 1)?;
    let mut layout = AnchorLayout::attach(&mut s, space)?;
    let t = retry(layout.measured(&s, frame(space, 1)?, policy(), [450, 210])?)?;
    assert_eq!(t.maximum(), [384, 164]);
    assert!(
        layout
            .measured(&s, frame(space, 1)?, policy(), [100, 60])
            .is_err()
    );
    let p = project(layout.corrected(&s, t, [360, 160])?)?;
    assert!(layout.corrected(&s, t, [320, 150]).is_err());
    assert_eq!(p.plan().rect, rect(32, 128, 360, 160));
    let observed = reading(space, 1, rect(32, 128, 360, 160))?;
    assert!(matches!(
        layout.acknowledge(&s, p, observed)?,
        LayoutStep::Confirmed(_)
    ));
    assert!(layout.acknowledge(&s, p, observed).is_err());
    assert!(s.advance_geometry(space.open, GeometryRevision::try_from(2)?));
    let t = retry(layout.measured(&s, frame(space, 2)?, policy(), [430, 66])?)?;
    assert_eq!(t.maximum(), [384, 66]);
    assert_eq!(
        layout.corrected(&s, t, [300, 67])?,
        LayoutStep::Fallback(Fallback::CorrectionFailed)
    );
    assert!(layout.corrected(&s, t, [300, 65]).is_err());
    assert!(s.advance_geometry(space.open, GeometryRevision::try_from(3)?));
    let fixed = AnchorPolicy {
        minimum: [400, 300],
        ..policy()
    };
    assert_eq!(
        layout.measured(&s, frame(space, 3)?, fixed, [400, 300])?,
        LayoutStep::Fallback(Fallback::NoSpace)
    );
    Ok(())
}

/// <summary>OVL-N。同號手續來自不同視窗仍須隔離。幾何推進後的回報即使位置相同也必須拒絕。</summary>
#[test]
fn displaced_view_and_stale_callbacks_cannot_confirm() -> Result<(), BricksError> {
    let mut a = Stack::new();
    let mut b = Stack::new();
    let one = open(&mut a, 1)?;
    let two = open(&mut b, 2)?;
    assert_eq!(one.open, two.open);
    let mut left = AnchorLayout::attach(&mut a, one)?;
    let mut right = AnchorLayout::attach(&mut b, two)?;
    let fix = retry(left.measured(&a, frame(one, 1)?, policy(), [460, 200])?)?;
    let other = retry(right.measured(&b, frame(two, 1)?, policy(), [460, 200])?)?;
    assert!(left.corrected(&a, other, [160, 80]).is_err());
    assert!(left.corrected(&b, fix, [160, 80]).is_err());
    let p = project(left.corrected(&a, fix, [160, 80])?)?;
    let wrong = project(right.corrected(&b, other, [160, 80])?)?;
    let observed = reading(one, 1, rect(100, 128, 160, 80))?;
    assert!(left.acknowledge(&a, wrong, observed).is_err());
    assert!(
        left.acknowledge(
            &a,
            p,
            Measurement {
                space: two,
                ..observed
            }
        )
        .is_err()
    );
    assert!(a.advance_geometry(one.open, GeometryRevision::try_from(2)?));
    assert!(left.acknowledge(&a, p, observed).is_err());
    let q = project(left.measured(&a, frame(one, 2)?, policy(), [160, 80])?)?;
    assert!(left.acknowledge(&a, q, observed).is_err());
    let moved = reading(one, 2, rect(101, 128, 160, 80))?;
    assert_eq!(
        left.acknowledge(&a, q, moved)?,
        LayoutStep::Fallback(Fallback::ProjectionMismatch)
    );
    assert!(
        left.acknowledge(&a, q, reading(one, 2, observed.rect)?)
            .is_err()
    );
    Ok(())
}

/// <summary>API-38、LC-51、OVL-K、OVL-26。交替的兩個尺寸未得到實際確認時回退，已有同形狀的合格計畫時只沿用矩形，重發當輪投影。</summary>
#[test]
fn oscillation_reuses_only_matching_confirmed_geometry() -> Result<(), BricksError> {
    for acknowledge in [true, false] {
        let mut s = Stack::new();
        let space = open(&mut s, 1)?;
        let mut layout = AnchorLayout::attach(&mut s, space)?;
        let p = project(layout.measured(&s, frame(space, 1)?, policy(), [160, 80])?)?;
        if acknowledge {
            let observed = reading(space, 1, rect(100, 128, 160, 80))?;
            assert!(matches!(
                layout.acknowledge(&s, p, observed)?,
                LayoutStep::Confirmed(_)
            ));
        }
        assert!(s.advance_geometry(space.open, GeometryRevision::try_from(2)?));
        let alternate = AnchorFrame::new(
            reading(space, 2, rect(100, 100, 110, 30))?,
            reading(space, 2, rect(0, 0, 400, 300))?,
            [8; 4],
        )?;
        let second = project(layout.measured(&s, alternate, policy(), [160, 180])?)?;
        assert!(
            layout
                .measured(&s, frame(space, 1)?, policy(), [160, 80])
                .is_err()
        );
        assert!(
            layout
                .acknowledge(&s, p, reading(space, 1, p.plan().rect)?)
                .is_err()
        );
        assert!(s.advance_geometry(space.open, GeometryRevision::try_from(3)?));
        let step = layout.measured(&s, frame(space, 3)?, policy(), [160, 80])?;
        assert!(
            layout
                .measured(&s, alternate, policy(), [160, 180])
                .is_err()
        );
        assert!(
            layout
                .acknowledge(&s, second, reading(space, 2, second.plan().rect)?)
                .is_err()
        );
        if acknowledge {
            let next = project(step)?;
            assert_eq!(
                next.plan().geometry_revision,
                GeometryRevision::try_from(3)?
            );
            assert_eq!(next.plan().rect, p.plan().rect);
            let current = reading(space, 3, rect(100, 128, 160, 80))?;
            assert!(layout.acknowledge(&s, p, current).is_err());
            assert!(matches!(
                layout.acknowledge(&s, next, current)?,
                LayoutStep::Confirmed(_)
            ));
        } else {
            assert_eq!(step, LayoutStep::Fallback(Fallback::Oscillation));
        }
    }
    Ok(())
}

/// <summary>OVL-O。每輪關閉後重開同一編號。舊投影在關閉和同號重開後均不能改動新世代。</summary>
#[test]
fn quick_reopen_drops_late_measurements() -> Result<(), BricksError> {
    let mut stack = Stack::new();
    for _ in 0..1000 {
        let space = open(&mut stack, 1)?;
        let mut layout = AnchorLayout::attach(&mut stack, space)?;
        let p = project(layout.measured(&stack, frame(space, 1)?, policy(), [160, 80])?)?;
        let seen = reading(space, 1, rect(100, 128, 160, 80))?;
        assert!(stack.request_dismiss(
            space.open,
            DismissReason::Programmatic,
            None,
            None,
            seen.revision,
            false
        )?);
        assert!(layout.acknowledge(&stack, p, seen).is_err());
        let fresh = open(&mut stack, 1)?;
        let mut new_layout = AnchorLayout::attach(&mut stack, fresh)?;
        let q = project(new_layout.measured(&stack, frame(fresh, 1)?, policy(), [160, 80])?)?;
        assert!(layout.acknowledge(&stack, p, seen).is_err());
        assert!(new_layout.acknowledge(&stack, p, seen).is_err());
        let observed = reading(fresh, 1, seen.rect)?;
        assert!(matches!(
            new_layout.acknowledge(&stack, q, observed)?,
            LayoutStep::Confirmed(_)
        ));
        assert!(stack.request_dismiss(
            fresh.open,
            DismissReason::ForceUnmount,
            None,
            None,
            seen.revision,
            false
        )?);
        assert!(stack.is_empty());
    }
    Ok(())
}

/// <summary>識別與堆疊位置分離。下層先退場後，頂層回報不會被新開啟的來源取代。</summary>
#[test]
fn removing_a_lower_slot_moves_only_its_successors() -> Result<(), BricksError> {
    let mut s = Stack::new();
    let lower = open_id(&mut s, 1, 3)?;
    let mut a = AnchorLayout::attach(&mut s, lower)?;
    let upper = open(&mut s, 1)?;
    let mut b = AnchorLayout::attach(&mut s, upper)?;
    assert!(AnchorLayout::attach(&mut s, upper).is_err());
    let old = retry(a.measured(&s, frame(lower, 1)?, policy(), [460, 200])?)?;
    let current = retry(b.measured(&s, frame(upper, 1)?, policy(), [460, 200])?)?;
    assert!(s.request_dismiss(
        lower.open,
        DismissReason::Programmatic,
        None,
        None,
        GeometryRevision::try_from(1)?,
        false
    )?);
    let later = open_id(&mut s, 1, 3)?;
    let _fresh = AnchorLayout::attach(&mut s, later)?;
    assert!(a.corrected(&s, old, [160, 80]).is_err());
    let p = project(b.corrected(&s, current, [160, 80])?)?;
    let observed = reading(upper, 1, rect(100, 128, 160, 80))?;
    assert!(matches!(
        b.acknowledge(&s, p, observed)?,
        LayoutStep::Confirmed(_)
    ));
    Ok(())
}

/// <summary>兩種尺寸都曾完成投影時，回到第一種尺寸須沿用同尺寸的合格計畫，不能借用另一種尺寸或無故拒絕。</summary>
#[test]
fn alternating_confirmed_sizes_remain_usable() -> Result<(), BricksError> {
    let mut s = Stack::new();
    let space = open(&mut s, 1)?;
    let mut layout = AnchorLayout::attach(&mut s, space)?;
    for id in 1..=4 {
        if id > 1 {
            assert!(s.advance_geometry(space.open, GeometryRevision::try_from(id)?));
        }
        let (size, observed) = if id % 2 == 1 {
            ([160, 80], rect(100, 128, 160, 80))
        } else {
            ([160, 180], rect(228, 100, 160, 180))
        };
        let p = project(layout.measured(&s, frame(space, id)?, policy(), size)?)?;
        assert!(matches!(
            layout.acknowledge(&s, p, reading(space, id, observed)?)?,
            LayoutStep::Confirmed(_)
        ));
    }
    Ok(())
}

/// <summary>API-36、INV-41。以固定種子重排偏好查詢，逐個比對完整計畫。先前查詢順序不可污染同分與鏡像解。</summary>
#[test]
fn shuffled_preferences_are_independent_of_prior_layouts() -> Result<(), BricksError> {
    let mut seed = 20261228u32;
    let mut indices = core::array::from_fn::<_, 12, _>(|n| n);
    for direction in [Direction::Ltr, Direction::Rtl] {
        for last in [
            None,
            Some(Placement::LeftCenter),
            Some(Placement::BottomEnd),
        ] {
            let base = sample()?;
            let query = |preferred| {
                compute_oriented(
                    FloatingMiddlewareInput { preferred, ..base },
                    direction,
                    last,
                )
            };
            let expected = Placement::ALL_TWELVE.map(query);
            for _ in 0..32 {
                // 無外部亂數相依，三種核心執行目標重播同一組排列。
                for n in (1..indices.len()).rev() {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    indices.swap(n, (seed as usize) % (n + 1));
                }
                for i in indices {
                    let plan = query(Placement::ALL_TWELVE[i]);
                    assert_eq!(plan, expected[i]);
                    assert!(plan.rect.width > 0 && plan.rect.height > 0);
                    assert_eq!(plan.geometry_revision, base.geometry_revision);
                }
            }
        }
    }
    Ok(())
}

/// <summary>API-37、LC-50。四角的長句依 100% 與 200% 字級換行。扣掉軟鍵盤後若低於最小可讀區，選單禁止自動轉成抽屜。</summary>
#[test]
fn translated_corner_menu_keeps_its_safe_area_or_declines() -> Result<(), BricksError> {
    let (mut placed, mut declined) = (0, 0);
    for direction in [Direction::Ltr, Direction::Rtl] {
        for scale in [1, 2] {
            for height in [300, 172, 100] {
                for x in [8, 356] {
                    for y in [8, height - 30] {
                        let mut stack = Stack::new();
                        let space = open(&mut stack, 1)?;
                        let mut layout = AnchorLayout::attach(&mut stack, space)?;
                        let view = AnchorFrame::new(
                            reading(space, 1, rect(x, y, 36, 22))?,
                            reading(space, 1, rect(0, 0, 400, 300))?,
                            [8; 4],
                        )?
                        .clip(reading(
                            space,
                            1,
                            rect(0, 0, 400, height - 8),
                        )?)?;
                        assert_eq!(view.viewport(), rect(8, 8, 384, height - 16));
                        let policy = AnchorPolicy {
                            direction,
                            minimum: [100 * scale, 60 * scale],
                            ..policy()
                        };
                        // 模擬量測器先回報單行理想尺寸，再在允許的捲動區內換行。
                        let mut step =
                            layout.measured(&stack, view, policy, [512 * scale, 120 * scale])?;
                        if let LayoutStep::Remeasure(ticket) = step {
                            step = layout.corrected(&stack, ticket, ticket.maximum())?;
                            assert!(layout.corrected(&stack, ticket, ticket.maximum()).is_err());
                        }
                        if scale == 2 && height == 100 {
                            assert_eq!(step, LayoutStep::Fallback(Fallback::NoSpace));
                            assert_eq!(
                                Fallback::NoSpace.alternative(OverlayKind::Menu, false),
                                Alternative::Reject
                            );
                            declined += 1;
                        } else {
                            let p = project(step)?;
                            let r = p.plan().rect;
                            assert!(
                                r.x >= 8
                                    && r.y >= 8
                                    && r.right() <= 392
                                    && r.bottom() <= height - 8
                            );
                            assert!(r.width >= policy.minimum[0] && r.height >= policy.minimum[1]);
                            assert!(matches!(
                                layout.acknowledge(&stack, p, reading(space, 1, r)?)?,
                                LayoutStep::Confirmed(_)
                            ));
                            placed += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!((placed, declined), (40, 8));
    Ok(())
}
