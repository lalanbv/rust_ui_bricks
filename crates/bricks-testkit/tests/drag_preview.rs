//! 以原生橋接器、公用幾何與同一個拖曳引擎重播，不依賴圖形執行期。
use bricks_adapters::tauri::{
    DragStylePatch, HandshakeRequest, HandshakeResponse, TauriBridge, TauriBridgePhase,
};
use bricks_behavior::{
    CoordinateSpace::*, DragFrame, DragPoint, DropBounds, DropPosition, DropTarget, FocusManager,
    FocusModality, IndicatorGeometry, ManipulationTerminal, NormalizedPointer, PointerKind,
    PointerStep, ScrollRoom,
};
use bricks_resolve::{CatalogCoveragePolicy, CatalogVersion, ThemePublisher, ThemeSpec};
use bricks_tokens::{
    Color, Direction, GeometryRevision, InputId, ManipulationId, MountId, PointerSerial, ThemeMode,
    WindowId,
};
type Bridge = TauriBridge<4>;

/// <summary>來源是容器中第二層、左側有展開圖示的項目。</summary>
fn bounds() -> DropBounds {
    DropBounds {
        origin: DragPoint {
            revision: GeometryRevision::try_from(7).unwrap(),
            space: Container,
            x: 20,
            y: 50,
        },
        width: 100,
        height: 37,
        indent: 12,
        direction: Direction::Ltr,
    }
}

/// <summary>MAN-39。所有空間各自來回，拒絕舊版、無效版本與無法表示的座標。</summary>
#[test]
fn conversion_preserves_space_scroll_and_revision() {
    let p = bounds().origin;
    let mut frame = DragFrame {
        revision: p.revision,
        container_in_window: (100, 200),
        scroll: (33, 88),
        preview_in_window: (94, 163),
    };
    for (space, x, y) in [(Window, 87, 162), (Container, 20, 50), (Preview, -7, -1)] {
        let dest = DragPoint { space, x, y, ..p };
        for via in [Container, Window, Preview] {
            let tmp = frame.convert(p, via).unwrap();
            assert_eq!(frame.convert(tmp, space), Some(dest));
            assert_eq!(frame.convert(dest, Container), Some(p));
        }
    }
    frame.container_in_window = (i32::MAX, i32::MIN);
    frame.scroll = (i32::MIN, i32::MAX);
    assert_eq!(frame.convert(p, Window), None);
    assert_eq!(frame.convert(p, Container), Some(p));
    frame.revision = GeometryRevision::try_from(8).unwrap();
    assert_eq!(frame.convert(p, Container), None);
    frame.revision = GeometryRevision::INVALID;
    assert_eq!(
        frame.convert(
            DragPoint {
                revision: frame.revision,
                ..p
            },
            Preview
        ),
        None
    );
}

/// <summary>MAN-14。捲動後的容器排版決定線和框的位置，預覽移動不得推動放置線。</summary>
#[test]
fn insertion_mark_mirrors_only_the_leading_indent() {
    let b = bounds();
    let point = |x, y| DragPoint { x, y, ..b.origin };
    for (direction, left, right) in [(Direction::Ltr, 32, 120), (Direction::Rtl, 20, 108)] {
        let row = DropBounds { direction, ..b };
        for (pos, y) in [(DropPosition::Before, 50), (DropPosition::After, 87)] {
            let expected = IndicatorGeometry::Line {
                left: point(left, y),
                right: point(right, y),
            };
            assert_eq!(row.indicator(pos), Some(expected));
            for offset in -20..=20 {
                let frame = DragFrame {
                    revision: b.origin.revision,
                    container_in_window: (2, 3),
                    scroll: (0, 10),
                    preview_in_window: (offset, offset * 2),
                };
                let window = frame.convert(point(left, y), Window).unwrap();
                assert_eq!((window.x, window.y), (left + 2, y - 7));
                assert_ne!(window.space, Preview);
            }
        }
        assert_eq!(
            row.indicator(DropPosition::Inside),
            Some(IndicatorGeometry::Outline {
                min: point(left, 50),
                max: point(right, 87)
            })
        );
    }
    for row in [
        DropBounds { width: 12, ..b },
        DropBounds { height: 0, ..b },
        DropBounds {
            height: i32::MAX,
            ..b
        },
        DropBounds {
            width: i32::MAX,
            ..b
        },
        DropBounds {
            indent: u32::MAX,
            ..b
        },
        DropBounds {
            origin: DragPoint {
                space: Preview,
                ..b.origin
            },
            ..b
        },
    ] {
        assert_eq!(row.indicator(DropPosition::Inside), None);
    }
}

/// <summary>MAN-21。鍵盤、指標與程式化聚焦交替，卸載和停用只可移至可用把手。</summary>
#[test]
fn grip_focus_tracks_input_and_falls_back_after_unmount() {
    let first = MountId::try_from(1).unwrap();
    let second = MountId::try_from(2).unwrap();
    for mode in [
        FocusModality::Keyboard,
        FocusModality::Pointer,
        FocusModality::Programmatic,
    ] {
        let mut focus = FocusManager::<2, 1>::new();
        focus.register(first, None, None, 0, false).unwrap();
        focus.register(second, None, None, 1, false).unwrap();
        assert!(focus.focus(first, FocusModality::Keyboard));
        assert!(focus.focus(first, mode));
        assert_eq!(
            focus.is_focus_visible(first),
            mode == FocusModality::Keyboard
        );
        assert!(focus.unregister(first));
        assert_eq!(focus.focused(), Some(second));
        assert_eq!(
            focus.is_focus_visible(second),
            mode == FocusModality::Keyboard
        );
        assert!(focus.set_disabled(second, true));
        assert_eq!(focus.focused(), None);
        assert!(!focus.is_focus_visible(second));
    }
}

/// <summary>只在測試中傳入固定資料。用同一個原生橋接器經過每次頁面握手與發布。</summary>
fn connect(bridge: &mut Bridge, n: u8) -> HandshakeResponse {
    bridge
        .begin_handshake(
            HandshakeRequest {
                protocol_major: 1,
                protocol_minor: 0,
                frontend_catalog: CatalogVersion { major: 1, minor: 0 },
                client_challenge: [n; 32],
                frontend_has_uncovered_entries: false,
            },
            [n + 1; 32],
        )
        .unwrap()
}

/// <summary>完整走過準備、提交與接收，保留上次的實際頁面識別。</summary>
fn publish(bridge: &mut Bridge, page: HandshakeResponse, publisher: &ThemePublisher) {
    let theme = publisher.current();
    bridge
        .prepare_publish(theme.publication_id, theme.environment_revision)
        .unwrap();
    bridge.mark_committing().unwrap();
    bridge
        .accept_applied_ack(
            page.page_id,
            page.page_token,
            theme.publication_id,
            theme.environment_revision,
        )
        .unwrap();
}

/// <summary>從三點到四點，門檻內和門檻外都查詢實際預覽資格。</summary>
fn start(
    bridge: &mut Bridge,
    page: HandshakeResponse,
    n: u64,
) -> (ManipulationId, NormalizedPointer) {
    let g = bounds().origin.revision;
    let engine = bridge.drag_input(page.page_id).unwrap();
    let down = NormalizedPointer {
        kind: PointerKind::Mouse,
        serial: PointerSerial::try_from(n).unwrap(),
        x: 0,
        y: 0,
        primary_down: true,
    };
    let id = engine
        .begin_drag(
            10,
            InputId::try_from(n).unwrap(),
            down,
            Default::default(),
            g,
            0,
        )
        .unwrap();
    let room = ScrollRoom::default();
    assert_eq!(
        engine.drag_sample(id, NormalizedPointer { y: 3, ..down }, room),
        PointerStep::Pending
    );
    assert!(!engine.can_preview(id, g));
    assert!(matches!(
        engine.drag_sample(id, NormalizedPointer { y: 4, ..down }, room),
        PointerStep::Started(_)
    ));
    assert!(engine.can_preview(id, g));
    let mut target = DropTarget {
        key: 20,
        position: DropPosition::After,
        can_drop: false,
        related: false,
        previous: None,
        next: None,
    };
    assert!(!engine.retarget(id, g, Some(target)));
    assert_eq!(engine.indicator(id, 20, bounds()), None);
    target.can_drop = true;
    assert!(engine.retarget(id, g, Some(target)));
    assert_eq!(engine.indicator(id, 21, bounds()), None);
    (id, down)
}

/// <summary>MAN-34、MAN-L、MAN-16。切換主題與外觀只改裝飾資料，預覽繼承來源文字和方向。</summary>
#[test]
fn theme_publication_changes_paint_without_changing_the_drop() {
    let g = bounds().origin.revision;
    for change in [false, true] {
        let mut bridge = Bridge::new(
            WindowId::try_from(1).unwrap(),
            CatalogCoveragePolicy::RequireFullCatalog,
        );
        let mut publisher = ThemePublisher::new(&ThemeSpec::default()).unwrap();
        let page = connect(&mut bridge, 1);
        publish(&mut bridge, page, &publisher);
        let (id, down) = start(&mut bridge, page, 1);
        let target = Some((20, bounds()));
        let first = bridge
            .prepare_drag_paint(id, g, target, publisher.current(), None, Default::default())
            .unwrap();
        let mut previous = None;
        assert!(bridge.deliver_drag_paint(first, |v| previous = Some(v)));
        let previous = previous.unwrap();
        assert!(!bridge.deliver_drag_paint(first, |_| unreachable!()));
        let queued = bridge
            .prepare_drag_paint(id, g, target, publisher.current(), None, Default::default())
            .unwrap();
        if change {
            let mut appearance = publisher.current().appearance;
            appearance.mode = ThemeMode::Dark;
            appearance.direction = Direction::Rtl;
            publisher.publish_appearance(appearance).unwrap();
            assert!(
                bridge
                    .prepare_drag_paint(
                        id,
                        g,
                        target,
                        publisher.current(),
                        None,
                        Default::default()
                    )
                    .is_none()
            );
            publish(&mut bridge, page, &publisher);
            assert!(!bridge.deliver_drag_paint(queued, |_| unreachable!()));
        }
        let patch = DragStylePatch {
            indicator: Some(Color::hex(0x331199)),
            handle: Some(Color::hex(0x00ffee)),
        };
        let paint = bridge
            .prepare_drag_paint(id, g, target, publisher.current(), None, patch)
            .unwrap();
        assert!(!bridge.deliver_drag_paint(queued, |_| unreachable!()));
        assert!(bridge.deliver_drag_paint(paint, |v| {
            assert_eq!(v.indicator, previous.indicator);
            assert_eq!(v.indicator, bounds().indicator(DropPosition::After));
            assert_eq!(v.direction, publisher.current().appearance.direction);
            assert_eq!(v.text, publisher.current().query_surface(None).text);
            assert_eq!(v.surface != previous.surface, change);
            assert_eq!(Some(v.line), patch.indicator);
            assert_eq!(Some(v.handle), patch.handle);
        }));
        let engine = bridge.drag_input(page.page_id).unwrap();
        let PointerStep::Released(Some(proposal)) = engine.drag_sample(
            id,
            NormalizedPointer {
                primary_down: false,
                ..down
            },
            ScrollRoom::default(),
        ) else {
            panic!("缺少提議")
        };
        assert_eq!(
            (proposal.source_key, proposal.target_key, proposal.position),
            (10, 20, DropPosition::After)
        );
        assert_eq!(engine.commit(id).unwrap(), ManipulationTerminal::Committed);
        assert!(!engine.can_preview(id, g));
    }
}

/// <summary>MAN-38、MAN-X。手勢中重載、同號基準重新發布、舊頁補送、舊量測和延後放開都不會復活繪製。</summary>
#[test]
fn recovery_retires_drag_and_pending_paint() {
    let g = bounds().origin.revision;
    let mut bridge = Bridge::new(
        WindowId::try_from(4).unwrap(),
        CatalogCoveragePolicy::RequireFullCatalog,
    );
    let publisher = ThemePublisher::new(&ThemeSpec::default()).unwrap();
    let old = connect(&mut bridge, 1);
    publish(&mut bridge, old, &publisher);
    let (id, _) = start(&mut bridge, old, 1);
    let prepare = |b: &mut Bridge, id| {
        b.prepare_drag_paint(
            id,
            g,
            Some((20, bounds())),
            publisher.current(),
            None,
            Default::default(),
        )
        .unwrap()
    };
    let queued = prepare(&mut bridge, id);
    assert!(bridge.drag_state().capture().is_some());
    bridge.on_page_load();
    assert_eq!(bridge.phase(), TauriBridgePhase::Recovering);
    assert_eq!(
        bridge.drag_state().last_terminal(),
        Some((id, ManipulationTerminal::Cancelled))
    );
    assert_eq!(bridge.drag_state().capture(), None);
    assert!(!bridge.deliver_drag_paint(queued, |_| unreachable!()));
    let new = connect(&mut bridge, 3);
    assert!(bridge.drag_input(new.page_id).is_err());
    publish(&mut bridge, new, &publisher);
    let (next, _) = start(&mut bridge, new, 2);
    assert!(next > id);
    assert!(bridge.drag_input(old.page_id).is_err());
    assert!(!bridge.cancel_drag(old.page_id, next));
    assert!(!bridge.deliver_drag_paint(queued, |_| unreachable!()));
    let moved = prepare(&mut bridge, next);
    let engine = bridge.drag_input(new.page_id).unwrap();
    assert!(engine.measured(next, GeometryRevision::try_from(8).unwrap()));
    assert!(!engine.can_preview(next, g));
    assert!(!bridge.deliver_drag_paint(moved, |_| unreachable!()));
    assert!(bridge.cancel_drag(new.page_id, next));
    assert!(!bridge.cancel_drag(new.page_id, next));
    let (third, _) = start(&mut bridge, new, 3);
    let stale = prepare(&mut bridge, third);
    let _ = connect(&mut bridge, 5);
    assert_eq!(bridge.phase(), TauriBridgePhase::Recovering);
    assert_eq!(bridge.drag_state().capture(), None);
    assert!(!bridge.deliver_drag_paint(stale, |_| unreachable!()));
}

/// <summary>API-51、TH-38。只改指示器後核對每一項預覽，再縮放並讓縮放前排隊的繪圖和命中晚到。</summary>
#[test]
fn palette_repaint_and_resize_have_separate_lifetimes() {
    let mut bridge = Bridge::new(
        WindowId::try_from(1).unwrap(),
        CatalogCoveragePolicy::RequireFullCatalog,
    );
    let mut publisher = ThemePublisher::new(&ThemeSpec::default()).unwrap();
    let page = connect(&mut bridge, 1);
    publish(&mut bridge, page, &publisher);
    let (id, down) = start(&mut bridge, page, 1);
    let g = bounds().origin.revision;
    let target = Some((20, bounds()));
    let expected = Some((20, DropPosition::After));
    let mut history = [None; 3];
    for (i, slot) in history.iter_mut().enumerate() {
        if i == 1 {
            let mut env = publisher.current().appearance;
            env.mode = ThemeMode::Dark;
            publisher.publish_appearance(env).unwrap();
            publish(&mut bridge, page, &publisher);
        }
        let patch = DragStylePatch {
            indicator: (i == 2).then_some(Color::hex(0xff5522)),
            handle: None,
        };
        let p = bridge
            .prepare_drag_paint(id, g, target, publisher.current(), None, patch)
            .unwrap();
        assert!(bridge.deliver_drag_paint(p, |v| *slot = Some(v)));
        assert_eq!(bridge.drag_state().drag_target(id, g), expected);
        assert_eq!(bridge.drag_state().current_id(), Some(id));
    }
    let [light, dark, changed] = history.map(Option::unwrap);
    assert_ne!(light.surface, dark.surface);
    assert_ne!(changed.line, dark.line);
    assert_eq!(
        changed,
        bricks_adapters::tauri::DragVisual {
            line: changed.line,
            ..dark
        }
    );
    let late = bridge
        .prepare_drag_paint(id, g, target, publisher.current(), None, Default::default())
        .unwrap();
    let next = GeometryRevision::try_from(g.raw() + 1).unwrap();
    assert!(bridge.drag_input(page.page_id).unwrap().measured(id, next));
    assert!(!bridge.deliver_drag_paint(late, |_| unreachable!()));
    assert!(
        bridge
            .prepare_drag_paint(
                id,
                next,
                target,
                publisher.current(),
                None,
                Default::default()
            )
            .is_none()
    );
    let engine = bridge.drag_input(page.page_id).unwrap();
    assert!(engine.can_preview(id, next) && !engine.can_preview(id, g));
    assert_eq!(
        (engine.drag_target(id, g), engine.drag_target(id, next)),
        (None, None)
    );
    assert_eq!(
        engine.drag_sample(
            id,
            NormalizedPointer {
                primary_down: false,
                ..down
            },
            ScrollRoom::default()
        ),
        PointerStep::Cancelled
    );
    assert!(engine.pending_proposal().is_none());
}

/// <summary>TH-35、TH-36、TH-40。相同資料與位置分別在兩種品牌下拖曳。邊緣停留期間改游標，行為欄位整批拒絕。</summary>
#[test]
fn decoration_never_changes_target_or_edge_scroll() {
    use bricks_adapters::{DragCursor, DragDecoration};
    use bricks_behavior::scroll_velocity;
    use bricks_tokens::BrandPreset;
    let points = [-1., 0., 1., 16., 31., 32., 50., 69., 99., 100., 101.];
    let reference = points.map(|x| scroll_velocity(x, 100.));
    let mut prior = None;
    for (i, brand) in [BrandPreset::Frost, BrandPreset::Plum]
        .into_iter()
        .enumerate()
    {
        let mut bridge = Bridge::new(
            WindowId::try_from(1).unwrap(),
            CatalogCoveragePolicy::RequireFullCatalog,
        );
        let theme = ThemePublisher::new(&ThemeSpec {
            default_brand: brand,
            ..Default::default()
        })
        .unwrap();
        let page = connect(&mut bridge, 1);
        publish(&mut bridge, page, &theme);
        let (id, down) = start(&mut bridge, page, 1);
        let g = bounds().origin.revision;
        let mut decoration = DragDecoration::default();
        let n = (i + 1) as u16;
        decoration
            .apply(&[
                ("radius", n * 6),
                ("shadow", n * 3),
                ("line-width", n * 2),
                ("cursor", n),
            ])
            .unwrap();
        assert_eq!(
            (
                decoration.radius(),
                decoration.shadow(false),
                decoration.line_width(),
                decoration.shadow(true)
            ),
            (6 * n, 3 * n, 2 * n, 0)
        );
        assert_eq!(
            decoration.cursor(),
            [DragCursor::Grabbing, DragCursor::Move][i]
        );
        let saved = decoration;
        for invalid in [
            "threshold",
            "edge",
            "speed",
            "step",
            "pointer-events",
            "aria-label",
            "can-drop",
            "commit",
            "dragging",
        ] {
            let err = decoration
                .apply(&[("radius", 0), (invalid, 1)])
                .unwrap_err();
            assert_eq!(err.index, 1);
            assert_eq!(decoration, saved);
        }
        let paint = bridge
            .prepare_drag_paint(
                id,
                g,
                Some((20, bounds())),
                theme.current(),
                None,
                Default::default(),
            )
            .unwrap();
        assert!(bridge.deliver_drag_paint(paint, |visual| {
            assert_eq!(visual.indicator, bounds().indicator(DropPosition::After));
            if let Some(line) = prior {
                assert_ne!(line, visual.line);
            }
            prior = Some(visual.line);
        }));
        for cursor in 0..=4 {
            decoration.apply(&[("cursor", cursor)]).unwrap();
            let engine = bridge.drag_input(page.page_id).unwrap();
            assert!(matches!(
                engine.drag_sample(
                    id,
                    NormalizedPointer { y: 99, ..down },
                    ScrollRoom {
                        horizontal: true,
                        vertical: true
                    }
                ),
                PointerStep::Moved(_)
            ));
            assert_eq!(engine.drag_target(id, g), Some((20, DropPosition::After)));
            assert_eq!(points.map(|x| scroll_velocity(x, 100.)), reference);
        }
        assert!(bridge.cancel_drag(page.page_id, id));
    }
}
