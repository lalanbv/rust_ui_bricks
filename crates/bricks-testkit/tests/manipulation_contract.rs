//! 直接操作的公開契約。以受控資料與框架無關的輸入重播，保留真實主機的驗證邊界。
use bricks_behavior::{
    AxisLock, CollisionStrategy, DropPosition, ManipulationEngine, ManipulationKind,
    ManipulationPhase, ManipulationTerminal, Rect, SortableEngine,
};
use bricks_tokens::{GeometryRevision, InputId, ManipulationId, PointerSerial};

/// <summary>同一組視窗內數字供兩個獨立引擎使用。</summary>
fn input() -> (InputId, PointerSerial, GeometryRevision) {
    (
        InputId::try_from(4).unwrap(),
        PointerSerial::try_from(8).unwrap(),
        GeometryRevision::try_from(3).unwrap(),
    )
}

/// <summary>固定來源和按下位置，讓回呼只改一個條件。</summary>
fn arm(engine: &mut ManipulationEngine, kind: ManipulationKind) -> ManipulationId {
    let (input, serial, revision) = input();
    engine
        .arm(kind, 12, input, serial, 10, 10, 3, revision)
        .unwrap()
}

/// <summary>MAN-04、MAN-A。位移必須超過門檻才會啟動，門檻前放開保留原點擊。</summary>
#[test]
fn threshold_is_exclusive_in_both_directions() {
    for sign in [-1, 1] {
        for distance in 1..=4 {
            let mut engine = ManipulationEngine::new();
            let id = arm(&mut engine, ManipulationKind::DragReorder);
            let (input, serial, g) = input();
            assert_eq!(
                engine.pointer_move(id, 10 + sign * distance, 10),
                distance > 3
            );
            assert!(!engine.pointer_move(id, 10, 10));
            let accepted = engine
                .pointer_up_drop(id, 11, DropPosition::Before, false, g)
                .unwrap();
            assert_eq!(accepted.is_some(), distance > 3);
            assert_eq!(engine.should_suppress_click(input, serial), distance > 3);
        }
    }
}

/// <summary>MAN-24、MAN-M。重複和倒退的量測不能改變已接受的提議，放開後縮放不可重新進入拖曳。</summary>
#[test]
fn only_fresh_geometry_retires_a_proposal() {
    let mut engine = ManipulationEngine::new();
    let id = arm(&mut engine, ManipulationKind::DragReorder);
    let g = input().2;
    assert!(engine.pointer_move(id, 100, 10));
    let pending = engine
        .pointer_up_drop(id, 40, DropPosition::After, false, g)
        .unwrap();
    assert!(pending.is_some());
    for ignored in [
        g,
        GeometryRevision::INVALID,
        GeometryRevision::try_from(1).unwrap(),
        GeometryRevision::SENTINEL,
    ] {
        engine.advance_geometry(ignored);
        assert_eq!(engine.pending_proposal(), pending);
    }
    engine.advance_geometry(GeometryRevision::try_from(4).unwrap());
    assert_eq!(engine.phase(), ManipulationPhase::Idle);
    assert!(engine.commit(id).is_err());
    assert!(!engine.pointer_move(id, 200, 10));
}

/// <summary>MAN-11、MAN-22。強制離開和連續調整的舊幾何拒收也須阻擋拖後的合成點擊。</summary>
#[test]
fn every_active_exit_absorbs_the_trailing_click() {
    for closing in [false, true] {
        let mut engine = ManipulationEngine::new();
        let id = arm(&mut engine, ManipulationKind::Slider);
        let (input, serial, _) = input();
        assert!(engine.pointer_move(id, 90, 10));
        if closing {
            assert_eq!(engine.abandon(), Some(ManipulationTerminal::Abandoned));
        } else {
            assert_eq!(
                engine.commit_continuous(id, GeometryRevision::try_from(4).unwrap()),
                Ok(ManipulationTerminal::Rejected)
            );
        }
        assert!(!engine.should_suppress_click(input, PointerSerial::try_from(9).unwrap()));
        assert!(engine.should_suppress_click(input, serial));
    }
}

/// <summary>MAN-17。滑桿與分割器不能誤用拖放的提交入口。</summary>
#[test]
fn continuous_operations_cannot_issue_reorder_tickets() {
    for kind in [
        ManipulationKind::ColumnResize,
        ManipulationKind::Slider,
        ManipulationKind::SplitPane,
        ManipulationKind::EdgeGesture,
    ] {
        let mut engine = ManipulationEngine::new();
        let id = arm(&mut engine, kind);
        assert!(engine.pointer_move(id, 100, 10));
        assert!(
            engine
                .pointer_up_drop(id, 20, DropPosition::After, false, input().2)
                .is_err()
        );
        assert!(engine.pending_proposal().is_none());
        assert!(engine.commit(id).is_err());
    }
}

/// <summary>MAN-12、MAN-H。移出目標或目標卸載後清除舊命中，不能提交上一幀的預覽。</summary>
#[test]
fn missing_geometry_cannot_commit_the_last_hover() {
    for removed in [false, true] {
        let mut order =
            SortableEngine::<3>::new(CollisionStrategy::PointerWithin, AxisLock::None, true);
        order.set_items(&[30, 20, 10]).unwrap();
        let rects = rows();
        order.pointer_arm(30, true, 10, 10, 3).unwrap();
        assert_eq!(order.pointer_move(10, 50, &rects), Some(2));
        if removed {
            order.pointer_move(10, 50, &rects[..2]);
        } else {
            order.pointer_move(120, 100, &rects);
        }
        assert_eq!(order.preview_slice(), [30, 20, 10]);
        assert!(!order.drop_commit().unwrap());
        assert_eq!(order.committed_slice(), [30, 20, 10]);
    }
}

/// <summary>以相鄰半開矩形覆蓋交界與空白點。</summary>
fn rows() -> [Rect; 3] {
    std::array::from_fn(|i| Rect {
        x: 0,
        y: i as i32 * 20,
        width: 40,
        height: 20,
    })
}

/// <summary>MAN-06。垂直鎖定亦須用於實際碰撞，不能只修正預覽位移。</summary>
#[test]
fn collision_uses_locked_axis_and_half_open_bounds() {
    let mut order =
        SortableEngine::<3>::new(CollisionStrategy::PointerWithin, AxisLock::Vertical, true);
    order.set_items(&[10, 20, 30]).unwrap();
    order.pointer_arm(10, true, 10, 10, 3).unwrap();
    assert_eq!(order.pointer_move(-400, 20, &rows()), Some(1));
    assert_eq!(order.delta(), (0, 10));
    assert_eq!(order.pointer_move(240, 40, &rows()), Some(2));
    assert_eq!(order.pointer_move(200, 0, &rows()), Some(0));
}

/// <summary>MAN-19。輔助技術一次要求極端位移時以邊界為準，反方向可恢復。</summary>
#[test]
fn keyboard_navigation_saturates_before_indexing() {
    let mut order = SortableEngine::<3>::default();
    order.set_items(&[10, 20, 30]).unwrap();
    order.keyboard_pickup(20).unwrap();
    assert_eq!(order.keyboard_step(isize::MAX), Some(2));
    assert_eq!(order.keyboard_step(isize::MIN), Some(0));
    assert_eq!(order.preview_slice(), [20, 10, 30]);
    assert!(order.cancel());
    assert_eq!(order.preview_slice(), [10, 20, 30]);
}

use bricks_behavior::{
    Capture, DragAxis, DragPolicy, DropTarget, NormalizedPointer, PointerKind, PointerStep,
    ScrollRoom, scroll_velocity,
};
use bricks_tokens::{ErrorKind, PayloadHandle};

/// <summary>同一實體手指的事件鏈只使用一個序號。</summary>
fn finger() -> NormalizedPointer {
    NormalizedPointer {
        serial: input().1,
        kind: PointerKind::Touch,
        x: 0,
        y: 0,
        primary_down: true,
    }
}

/// <summary>供相鄰、階層與資格測試共用的投放目標。</summary>
fn target() -> DropTarget {
    DropTarget {
        key: 41,
        position: DropPosition::Before,
        can_drop: true,
        related: false,
        previous: None,
        next: None,
    }
}

/// <summary>MAN-02、MAN-05、MAN-09、MAN-C、MAN-D、MAN-E。拒絕次鍵和第二指，兩窗同時操作各自擁有酬載。</summary>
#[test]
fn only_one_contact_per_window_can_take_capture() {
    let (input, _, g) = input();
    let down = finger();
    let policy = DragPolicy::default();
    let mut a = ManipulationEngine::new();
    let mut b = ManipulationEngine::new();
    let other = NormalizedPointer {
        serial: PointerSerial::try_from(9).unwrap(),
        x: 70,
        ..down
    };
    assert!(
        a.begin_drag(
            12,
            input,
            NormalizedPointer {
                primary_down: false,
                ..down
            },
            policy,
            g,
            4
        )
        .is_err()
    );
    assert_eq!((a.current_id(), a.capture()), (None, None));
    assert!(
        a.begin_drag(
            12,
            input,
            down,
            DragPolicy {
                can_start: false,
                ..policy
            },
            g,
            4
        )
        .is_err()
    );
    let id = a.begin_drag(12, input, down, policy, g, 4).unwrap();
    assert_eq!(id.raw(), 1);
    let foreign = b.begin_drag(15, input, down, policy, g, 5).unwrap();
    assert_eq!(
        a.begin_drag(12, input, NormalizedPointer { x: 90, ..down }, policy, g, 7),
        Ok(id)
    );
    assert_eq!(
        a.drag_payload(id),
        Some(PayloadHandle {
            manipulation: id,
            slot: 4
        })
    );
    assert_eq!(b.drag_payload(foreign).unwrap().slot, 5);
    assert_eq!(a.capture(), None);
    let room = ScrollRoom::default();
    let moved = NormalizedPointer { x: 5, y: 4, ..down };
    assert_eq!(
        a.drag_sample(id, moved, room),
        PointerStep::Started(DragAxis::Horizontal)
    );
    assert_eq!(
        a.drag_sample(
            id,
            NormalizedPointer {
                x: 1,
                y: 500,
                ..down
            },
            room
        ),
        PointerStep::Moved(DragAxis::Horizontal)
    );
    assert_eq!(
        a.begin_drag(41, input, other, policy, g, 6)
            .unwrap_err()
            .kind,
        ErrorKind::ActionBusy
    );
    for primary_down in [true, false] {
        assert_eq!(
            a.drag_sample(
                id,
                NormalizedPointer {
                    primary_down,
                    ..other
                },
                room
            ),
            PointerStep::Ignored
        );
    }
    assert_eq!(a.capture(), Some(Capture::Window));
    assert_eq!(b.capture(), None);
    a.cancel(Some(id));
    assert!(a.begin_drag(12, input, down, policy, g, 4).is_err());
    assert!(a.drag_payload(id).is_none());
    assert_eq!(b.current_id(), Some(foreign));
}

/// <summary>API-47、MAN-08、MAN-11、MAN-17、MAN-F。遺失放開時以最後有效命中交付，捕捉立即解除，延遲回覆只結案一次。</summary>
#[test]
fn lost_release_finishes_at_last_valid_target() {
    let (input, serial, g) = input();
    for kind in [PointerKind::Mouse, PointerKind::Touch, PointerKind::Pen] {
        for capture in [Capture::Pointer, Capture::Window] {
            let mut a = ManipulationEngine::new();
            let down = NormalizedPointer { kind, ..finger() };
            let id = a
                .begin_drag(
                    12,
                    input,
                    down,
                    DragPolicy {
                        capture,
                        ..Default::default()
                    },
                    g,
                    4,
                )
                .unwrap();
            let room = ScrollRoom::default();
            assert_eq!(
                a.drag_sample(id, NormalizedPointer { y: -6, ..down }, room),
                PointerStep::Started(DragAxis::Vertical)
            );
            assert_eq!(a.capture(), Some(capture));
            assert!(a.retarget(id, g, Some(target())));
            assert!(!a.retarget(id, g, Some(target())));
            let lost = NormalizedPointer {
                primary_down: false,
                x: i32::MAX,
                ..down
            };
            let step = a.drag_sample(id, lost, room);
            assert_eq!(a.pending_proposal().unwrap().target_key, 41);
            assert_eq!(step, PointerStep::Released(a.pending_proposal()));
            assert_eq!((a.capture(), a.last_terminal()), (None, None));
            assert_eq!(a.drag_sample(id, lost, room), PointerStep::Ignored);
            assert!(a.should_suppress_click(input, serial));
            assert_eq!(a.commit(id), Ok(ManipulationTerminal::Committed));
            assert!(!a.should_suppress_click(input, serial));
            assert!(a.commit(id).is_err());
            assert_eq!(
                a.last_terminal(),
                Some((id, ManipulationTerminal::Committed))
            );
        }
    }
}

/// <summary>API-50、MAN-07、MAN-12、MAN-13、MAN-B、MAN-H、MAN-I、MAN-M。樹四分位、相鄰與來源回落不發布無效位置。</summary>
#[test]
fn stable_hit_testing_rejects_cycles_and_revokes_old_geometry() {
    let (input, serial, g) = input();
    let mut a = ManipulationEngine::new();
    let down = finger();
    let id = a
        .begin_drag(12, input, down, DragPolicy::default(), g, 0)
        .unwrap();
    a.drag_sample(
        id,
        NormalizedPointer { x: 10, ..down },
        ScrollRoom::default(),
    );
    use DropPosition::{After, Before, Inside};
    for (offset, expected) in [
        (-1, None),
        (0, Some(Before)),
        (24, Some(Before)),
        (25, Some(Inside)),
        (74, Some(Inside)),
        (75, Some(After)),
        (100, None),
    ] {
        assert_eq!(DropTarget::position_at(offset, 100, true), expected);
    }
    assert_eq!(DropTarget::position_at(0, 0, true), None);
    assert_eq!(
        DropTarget::position_at(i32::MAX - 1, i32::MAX, true),
        Some(After)
    );
    assert_eq!(DropTarget::position_at(50, 100, false), Some(After));
    for invalid in [
        None,
        Some(DropTarget {
            can_drop: false,
            ..target()
        }),
        Some(DropTarget {
            related: true,
            position: Inside,
            ..target()
        }),
        Some(DropTarget {
            next: Some(12),
            position: After,
            ..target()
        }),
        Some(DropTarget {
            previous: Some(12),
            ..target()
        }),
        Some(DropTarget {
            key: 12,
            ..target()
        }),
    ] {
        assert!(a.retarget(id, g, Some(target())));
        assert!(a.retarget(id, g, invalid));
        assert_eq!(a.drag_target(id, g), None);
        assert!(a.pointer_up_drop(id, 41, Before, false, g).is_err());
    }
    assert!(a.retarget(id, g, Some(target())));
    let updated = GeometryRevision::try_from(5).unwrap();
    assert!(a.measured(id, updated));
    assert!(!a.retarget(id, g, Some(target())));
    assert_eq!(a.drag_target(id, updated), None);
    assert!(a.retarget(id, updated, Some(target())));
    assert!(a.retarget(
        id,
        updated,
        Some(DropTarget {
            key: 12,
            ..target()
        })
    ));
    assert_eq!(
        a.drag_sample(
            id,
            NormalizedPointer {
                primary_down: false,
                ..down
            },
            ScrollRoom::default()
        ),
        PointerStep::Cancelled
    );
    assert_eq!(
        a.last_terminal(),
        Some((id, ManipulationTerminal::Cancelled))
    );
    assert!(a.should_suppress_click(input, serial));
}

/// <summary>MAN-10、MAN-J。只在啟動前讓出仍能捲動的主方向，邊界或另一軸不干擾。</summary>
#[test]
fn scrolling_competes_only_before_capture() {
    let (input, _, g) = input();
    for horizontal in [true, false] {
        for available in [true, false] {
            let mut a = ManipulationEngine::new();
            let id = a
                .begin_drag(12, input, finger(), DragPolicy::default(), g, 0)
                .unwrap();
            let sample = NormalizedPointer {
                x: if horizontal { 8 } else { 1 },
                y: if horizontal { 2 } else { -8 },
                ..finger()
            };
            let room = ScrollRoom {
                horizontal: horizontal == available,
                vertical: horizontal != available,
            };
            let step = a.drag_sample(id, sample, room);
            if available {
                assert_eq!(step, PointerStep::YieldedToScroll);
                assert_eq!((a.capture(), a.current_id()), (None, None));
            } else {
                assert!(matches!(step, PointerStep::Started(_)));
                assert!(matches!(
                    a.drag_sample(
                        id,
                        sample,
                        ScrollRoom {
                            horizontal: true,
                            vertical: true
                        }
                    ),
                    PointerStep::Moved(_)
                ));
            }
        }
    }
}

/// <summary>MAN-01、MAN-23、MAN-37、MAN-G、MAN-W。無效識別不占配額，來源卸載可清理最後的操作，過期回呼不可復活。</summary>
#[test]
fn exhaustion_still_allows_detach_and_ignores_stale_callbacks() {
    let (input, _, g) = input();
    let mut a = ManipulationEngine::with_limit(2);
    for serial in [PointerSerial::INVALID, PointerSerial::SENTINEL] {
        assert!(
            a.begin_drag(
                12,
                input,
                NormalizedPointer { serial, ..finger() },
                DragPolicy::default(),
                g,
                1
            )
            .is_err()
        );
    }
    let first = arm(&mut a, ManipulationKind::DragReorder);
    a.abandon();
    let down = NormalizedPointer {
        serial: PointerSerial::try_from(PointerSerial::MAX_VALID).unwrap(),
        ..finger()
    };
    let id = a
        .begin_drag(12, input, down, DragPolicy::default(), g, 2)
        .unwrap();
    assert_ne!(id, first);
    a.drag_sample(
        id,
        NormalizedPointer { y: 60, ..down },
        ScrollRoom::default(),
    );
    assert!(a.retarget(id, g, Some(target())));
    assert!(!a.measured(first, GeometryRevision::try_from(5).unwrap()));
    assert_eq!(a.cancel(Some(first)), None);
    assert!(a.drag_target(id, g).is_some());
    assert_eq!(a.cancel(Some(id)), Some(ManipulationTerminal::Cancelled));
    assert_eq!(
        (a.capture(), a.current_id(), a.drag_target(id, g)),
        (None, None, None)
    );
    assert_eq!(
        a.arm(ManipulationKind::Slider, 12, input, down.serial, 0, 0, 3, g)
            .unwrap_err()
            .kind,
        ErrorKind::QuotaExhausted
    );
    assert_eq!(
        a.last_terminal(),
        Some((id, ManipulationTerminal::Cancelled))
    );
}

/// <summary>API-49、INV-50、MAN-03、MAN-18、MAN-K。延遲期間跨 30 幀維持已提交清單，同鍵重發、複製和異窗無權回覆。</summary>
#[test]
fn publication_is_bound_to_the_original_order() {
    let setup = || {
        let mut order = SortableEngine::<3>::default();
        order.set_items(&[10, 20, 30]).unwrap();
        order.keyboard_pickup(10).unwrap();
        order.keyboard_step(2);
        let ticket = order.propose_drop().unwrap().unwrap();
        assert_eq!(ticket.placement(), (10, 30, true));
        (order, ticket)
    };
    let (mut a, t) = setup();
    let (mut b, other) = setup();
    assert!(a.resolve_drop(&other, true).is_err());
    assert!(a.clone().resolve_drop(&t, true).is_err());
    for _ in (0..300).step_by(10) {
        assert!(a.awaiting_publication());
        assert_eq!(a.preview_slice(), [10, 20, 30]);
        assert_eq!(a.committed_slice(), a.preview_slice());
        assert!(a.keyboard_pickup(10).is_err());
        assert!(a.pointer_arm(30, true, 0, 0, 3).is_err());
        assert!(a.drop_commit().is_err());
    }
    assert!(a.resolve_drop(&t, true).unwrap());
    assert_eq!(a.preview_slice(), [20, 30, 10]);
    assert!(a.resolve_drop(&t, true).is_err());
    assert!(!b.resolve_drop(&other, false).unwrap());
    assert_eq!(b.preview_slice(), [10, 20, 30]);
    for replaced in [true, false] {
        let (mut a, t) = setup();
        if replaced {
            a.set_items(&[10, 20, 30]).unwrap();
        } else {
            assert!(a.cancel());
        }
        a.keyboard_pickup(30).unwrap();
        a.keyboard_step(-1);
        let fresh = a.propose_drop().unwrap().unwrap();
        assert_eq!(fresh.placement(), (30, 20, false));
        assert!(a.resolve_drop(&t, true).is_err());
        assert!(a.resolve_drop(&fresh, true).unwrap());
        assert_eq!(a.committed_slice(), [10, 30, 20]);
    }
}

/// <summary>MAN-15。以首尾各 32 像素線性加速，極窄容器、離開和無效量測停止。</summary>
#[test]
fn scroll_speed_is_bounded_and_symmetric() {
    for i in 0..=32 {
        let pos = i as f32;
        let expected = (32. - pos) * 37.5;
        assert_eq!(scroll_velocity(pos, 100.), -expected);
        assert_eq!(scroll_velocity(100. - pos, 100.), expected);
    }
    for (offset, extent) in [
        (-1., 100.),
        (101., 100.),
        (8., 16.),
        (0., 0.),
        (f32::NAN, 100.),
        (0., f32::INFINITY),
    ] {
        assert_eq!(scroll_velocity(offset, extent), 0.);
    }
}

/// <summary>MAN-40。每輪從不同狀態隨機退出，重複送達的舊操作不得覆蓋唯一終態。</summary>
#[test]
fn terminal_history_never_reopens() {
    let g = input().2;
    let mut a = ManipulationEngine::new();
    let mut seed = 42u32;
    for _ in 0..4096 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let id = arm(&mut a, ManipulationKind::DragReorder);
        let action = seed % 5;
        if action != 0 {
            assert!(a.pointer_move(id, 100, 10));
        }
        let expected = match action {
            0 => a.cancel(Some(id)).unwrap(),
            1 => a.abandon().unwrap(),
            2 => a
                .pointer_up_drop(id, 12, DropPosition::Inside, false, g)
                .unwrap_err(),
            _ => {
                a.pointer_up_drop(id, 20, DropPosition::Before, false, g)
                    .unwrap();
                if action == 3 {
                    a.commit(id).unwrap()
                } else {
                    a.cancel(Some(id)).unwrap()
                }
            }
        };
        assert_eq!(a.abandon(), None);
        assert_eq!(a.cancel(Some(id)), None);
        assert!(a.commit(id).is_err());
        assert!(!a.pointer_move(id, 30, 30));
        assert_eq!(a.last_terminal(), Some((id, expected)));
        assert_eq!(a.phase(), ManipulationPhase::Idle);
    }
}

/// <summary>MAN-35。跨幀改動下一次的軸與碰撞設定不改變當前手勢。位移用完整座標範圍。</summary>
#[test]
fn policy_is_captured_once_per_pointer() {
    let mut order =
        SortableEngine::<3>::new(CollisionStrategy::PointerWithin, AxisLock::Vertical, true);
    order.set_items(&[10, 20, 30]).unwrap();
    order.pointer_arm(10, true, 10, i32::MIN, i32::MAX).unwrap();
    order.axis_lock = AxisLock::Horizontal;
    order.strategy = CollisionStrategy::ClosestCorners;
    assert_eq!(order.pointer_move(50, -1, &rows()), None);
    assert_eq!(order.pointer_move(50, 40, &rows()), Some(2));
    assert_eq!(order.pointer_move(50, 70, &rows()), None);
    assert_eq!(order.pointer_move(50, 30, &rows()), Some(1));
    assert!(order.drop_commit().unwrap());
    order.pointer_arm(20, true, 10, 10, 3).unwrap();
    assert_eq!(order.pointer_move(10, 40, &rows()), None);
    assert_eq!(order.delta(), (0, 0));
    assert!(!order.drop_commit().unwrap());
}

/// <summary>對照獨立移除再插入模型，逐一驗證八種長度的所有起終點與同位置放回。</summary>
#[test]
fn controlled_and_direct_orders_agree_with_remove_then_insert() {
    for len in 1..=8 {
        let keys: Vec<u64> = (1..=len as u64).map(|n| 100 - n * 3).collect();
        for from in 0..len {
            for to in 0..len {
                let mut order = SortableEngine::<8>::default();
                order.set_items(&keys).unwrap();
                order.keyboard_pickup(keys[from]).unwrap();
                order.keyboard_step(to as isize - from as isize);
                let mut expected = keys.clone();
                let moved = expected.remove(from);
                expected.insert(to, moved);
                assert_eq!(order.preview_slice(), expected);
                let mut immediate = order.clone();
                assert_eq!(immediate.drop_commit().unwrap(), from != to);
                let ticket = order.propose_drop().unwrap();
                assert_eq!(order.preview_slice(), keys);
                assert_eq!(ticket.is_some(), from != to);
                if let Some(p) = ticket {
                    assert_eq!(p.placement(), (keys[from], keys[to], from < to));
                    assert!(order.resolve_drop(&p, true).unwrap());
                }
                assert_eq!(order.committed_slice(), expected);
                assert_eq!(order.committed_slice(), immediate.committed_slice());
            }
        }
    }
}

/// <summary>API-45、INV-50。相同來源先小移點擊，再跨過門檻拖回原處。只有後者顯示預覽、抑制跟隨的點擊。</summary>
#[test]
fn returning_to_source_cancels_only_an_active_drag() {
    let mut engine = ManipulationEngine::new();
    let g = input().2;
    let room = ScrollRoom::default();
    for distance in [2, 10] {
        let input = InputId::try_from(distance as u64).unwrap();
        let serial = PointerSerial::try_from(input.raw()).unwrap();
        let down = NormalizedPointer { serial, ..finger() };
        let id = engine
            .begin_drag(12, input, down, DragPolicy::default(), g, 0)
            .unwrap();
        let active = distance == 10;
        let step = engine.drag_sample(
            id,
            NormalizedPointer {
                x: distance,
                ..down
            },
            room,
        );
        assert_eq!(
            step,
            if active {
                PointerStep::Started(DragAxis::Horizontal)
            } else {
                PointerStep::Pending
            }
        );
        assert_eq!(engine.can_preview(id, g), active);
        if active {
            assert!(engine.retarget(id, g, Some(target())));
            assert_eq!(
                engine.drag_sample(id, down, room),
                PointerStep::Moved(DragAxis::Horizontal)
            );
            assert!(engine.retarget(
                id,
                g,
                Some(DropTarget {
                    key: 12,
                    ..target()
                })
            ));
            assert_eq!(engine.drag_target(id, g), None);
        }
        let released = engine.drag_sample(
            id,
            NormalizedPointer {
                primary_down: false,
                ..down
            },
            room,
        );
        assert_eq!(
            released,
            if active {
                PointerStep::Cancelled
            } else {
                PointerStep::Released(None)
            }
        );
        if active {
            assert_eq!(
                engine.last_terminal(),
                Some((id, ManipulationTerminal::Cancelled))
            );
        }
        assert_eq!(engine.phase(), ManipulationPhase::Idle);
        assert!(
            !engine.can_preview(id, g)
                && engine.capture().is_none()
                && engine.pending_proposal().is_none()
        );
        assert_eq!(engine.should_suppress_click(input, serial), active);
        assert!(!engine.should_suppress_click(input, serial));
    }
}

/// <summary>API-46、API-48。綁定監聽的所有權只來自開始事件。同鍵重掛後，延遲移動、放開與卸載都不能碰新操作。</summary>
#[test]
fn remount_of_the_same_source_rejects_old_window_events() {
    let mut engine = ManipulationEngine::new();
    let (input, _, g) = input();
    let room = ScrollRoom::default();
    let mut last = None;
    let mut registrations = 0;
    for n in 1..=32 {
        let down = NormalizedPointer {
            serial: PointerSerial::try_from(n).unwrap(),
            ..finger()
        };
        let id = engine
            .begin_drag(12, input, down, DragPolicy::default(), g, 0)
            .unwrap();
        for _ in 0..2 {
            assert_eq!(
                engine.begin_drag(12, input, down, DragPolicy::default(), g, 0),
                Ok(id)
            );
            if matches!(
                engine.drag_sample(id, NormalizedPointer { y: 10, ..down }, room),
                PointerStep::Started(_)
            ) {
                registrations += 1;
            }
        }
        assert_eq!(registrations, n);
        assert!(engine.retarget(id, g, Some(target())));
        if let Some((previous, old)) = last {
            assert_eq!(engine.cancel(Some(previous)), None);
            for primary_down in [true, false] {
                let event = NormalizedPointer {
                    primary_down,
                    ..old
                };
                assert_eq!(
                    engine.drag_sample(previous, event, room),
                    PointerStep::Ignored
                );
                assert_eq!(engine.drag_sample(id, event, room), PointerStep::Ignored);
            }
        }
        assert!(
            engine.capture().is_some()
                && engine.can_preview(id, g)
                && engine.drag_target(id, g).is_some()
        );
        assert_eq!(
            engine.cancel(Some(id)),
            Some(ManipulationTerminal::Cancelled)
        );
        assert_eq!(engine.drag_sample(id, down, room), PointerStep::Ignored);
        assert_eq!(
            (
                engine.current_id(),
                engine.capture(),
                engine.drag_payload(id)
            ),
            (None, None, None)
        );
        assert!(!engine.can_preview(id, g) && engine.pending_proposal().is_none());
        last = Some((id, down));
    }
}
