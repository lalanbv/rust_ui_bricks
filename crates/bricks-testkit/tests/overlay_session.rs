//! 五類彈層共用測試。先核對公用入口的不變條件，再重播原生及網頁的交錯回覆。
use bricks_behavior::{
    DismissPolicy, DismissReason, FocusScope, LayerClass, Modality, OpenOverlayRequest,
    OverlayArbiter, OverlayKind, ScrollPolicy, overlay::dialog::*,
};
use bricks_tokens::{
    BricksError, GeometryRevision, InputId, MountId, OverlayId, PointerSerial, ScopeId,
};
type TestResult = Result<(), BricksError>;
/// <summary>同一份來源可變換呈現，視覺層級不決定互動順序。</summary>
fn spec(id: u64, kind: OverlayKind) -> OpenOverlayRequest {
    let modal = matches!(kind, OverlayKind::Dialog | OverlayKind::Drawer);
    OpenOverlayRequest {
        overlay_id: OverlayId::try_from(id).unwrap(),
        kind,
        source_scope: Some(ScopeId::try_from(id).unwrap()),
        trigger_mount: Some(MountId::try_from(id + 100).unwrap()),
        modality: if modal {
            Modality::Modal
        } else {
            Modality::NonModal
        },
        focus_scope: if modal {
            FocusScope::Trap
        } else if kind == OverlayKind::Tooltip {
            FocusScope::None
        } else {
            FocusScope::RestoreOnly
        },
        dismiss: DismissPolicy {
            escape: true,
            outside_pointer: true,
            interceptable: false,
        },
        scroll: if modal {
            ScrollPolicy::BlockBackground
        } else {
            ScrollPolicy::Reposition
        },
        layer: match kind {
            OverlayKind::Dialog => LayerClass::Dialog,
            OverlayKind::Drawer => LayerClass::Drawer,
            OverlayKind::Menu => LayerClass::Menu,
            OverlayKind::Popover => LayerClass::Popover,
            OverlayKind::Tooltip => LayerClass::Tooltip,
        },
        opening_input: Some(InputId::try_from(1).unwrap()),
        geometry_revision: GeometryRevision::try_from(1).unwrap(),
    }
}
/// <summary>輸入識別由同一視窗逐筆配置。</summary>
fn event(reason: DismissReason, n: u64) -> DialogDismiss {
    DialogDismiss {
        reason,
        input: Some(InputId::try_from(n).unwrap()),
        pointer: None,
        geometry: GeometryRevision::try_from(1).unwrap(),
        composing: false,
    }
}
/// <summary>OVL-01、OVL-19。非法識別必須在取號與持鎖之前拒絕。</summary>
#[test]
fn invalid_open_never_owns_a_lock() -> TestResult {
    let original = spec(1, OverlayKind::Dialog);
    let mut a = OverlayArbiter::<2>::new();
    for bad in [
        OpenOverlayRequest {
            overlay_id: OverlayId::INVALID,
            ..original
        },
        OpenOverlayRequest {
            geometry_revision: GeometryRevision::INVALID,
            ..original
        },
        OpenOverlayRequest {
            source_scope: Some(ScopeId::INVALID),
            ..original
        },
        OpenOverlayRequest {
            opening_input: Some(InputId::INVALID),
            ..original
        },
        OpenOverlayRequest {
            trigger_mount: Some(MountId::INVALID),
            ..original
        },
    ] {
        assert!(a.open(bad).is_err(), "無效身分取得彈層");
        assert_eq!((a.len(), a.scroll_lock_count()), (0, 0));
    }
    assert_eq!(a.open(original)?.incarnation.raw(), 1);
    Ok(())
}
/// <summary>OVL-11。第一輪攔截拒絕後，無法辨識輪次的舊簡寫不能批准第二輪。</summary>
#[test]
fn unversioned_reply_never_settles_another_request() -> TestResult {
    let mut a = OverlayArbiter::<1>::new();
    let mut req = spec(1, OverlayKind::Dialog);
    req.dismiss.interceptable = true;
    let ticket = a.open(req)?;
    for n in [2, 3] {
        assert!(!a.request_dismiss(
            ticket,
            DismissReason::Escape,
            Some(InputId::try_from(n)?),
            None,
            req.geometry_revision,
            false
        )?);
        if n == 2 {
            assert!(a.resolve_pending_dismiss(ticket, false));
        }
    }
    let current = a.get(req.overlay_id).unwrap().dismiss_generation;
    assert!(
        !a.resolve_pending_dismiss(ticket, true),
        "過期回覆批准了新判斷"
    );
    assert!(a.resolve_pending_dismiss_checked(ticket, current, true));
    Ok(())
}
/// <summary>OVL-11、OVL-28。捲動不能跳過尚未回覆的攔截，不得偷走已佔用的位置。</summary>
#[test]
fn scroll_never_bypasses_pending_interception() -> TestResult {
    let mut a = OverlayArbiter::<1>::new();
    let mut req = spec(1, OverlayKind::Popover);
    req.dismiss.interceptable = true;
    req.scroll = ScrollPolicy::CloseOnScroll;
    let ticket = a.open(req)?;
    a.request_dismiss(
        ticket,
        DismissReason::Escape,
        None,
        None,
        req.geometry_revision,
        false,
    )?;
    let generation = a.get(req.overlay_id).unwrap().dismiss_generation;
    assert_eq!(a.on_scroll(), (0, 0));
    assert!(a.resolve_pending_dismiss_checked(ticket, generation, false));
    assert_eq!(a.on_scroll(), (0, 0));
    let record = a.get(req.overlay_id).unwrap();
    assert!(record.close_pending && record.dismiss_generation != generation);
    Ok(())
}
/// <summary>OVL-35。已接受的應用值不應由意圖或整個視窗的診斷洩漏。</summary>
#[test]
fn debug_never_serializes_overlay_contents() -> TestResult {
    let mut s = DialogStack::<&str, 1>::new()?;
    let req = spec(1, OverlayKind::Dialog);
    let t = s.prepare(req)?;
    assert!(s.positioned(t, req.geometry_revision) && s.activate(t));
    s.request(t, event(DismissReason::Escape, 2), "private-overlay-data")?;
    assert!(!format!("{s:?}").contains("private-overlay-data"));
    let value = s.take_intent(t).unwrap();
    assert!(!format!("{value:?}").contains("private-overlay-data"));
    assert_eq!(value.value, "private-overlay-data");
    Ok(())
}
/// <summary>OVL-09、OVL-F。遮罩按下和放開之間的幾何不可跨越延遲攔截，退出鍵則不受重排影響。</summary>
#[test]
fn relayout_cancels_only_geometric_interception() -> TestResult {
    let mut s = DialogStack::<u32, 1>::new()?;
    let mut req = spec(1, OverlayKind::Dialog);
    req.dismiss.interceptable = true;
    let t = s.prepare(req)?;
    assert!(s.positioned(t, req.geometry_revision) && s.activate(t));
    let mut hit = event(DismissReason::BackdropClick, 2);
    hit.pointer = Some(PointerSerial::try_from(1)?);
    assert!(s.backdrop(t, hit.pointer));
    let DismissOutcome::Pending(check) = s.request(t, hit, 7)? else {
        panic!("未產生攔截")
    };
    assert!(s.advance_geometry(t, GeometryRevision::try_from(2)?));
    assert!(!s.resolve(check, true));
    assert_eq!(s.phase(t), Some(DialogPhase::Open));
    let DismissOutcome::Pending(next) = s.request(t, event(DismissReason::Escape, 3), 8)? else {
        panic!("未產生退出攔截")
    };
    assert!(s.advance_geometry(t, GeometryRevision::try_from(3)?));
    assert!(s.resolve(next, true));
    assert_eq!(s.take_intent(t).map(|i| i.value), Some(8));
    Ok(())
}

/// <summary>預設用同一視窗根節點，不同來源依自己的作用域解析。</summary>
fn origin(n: u64) -> Origin {
    Origin {
        keyboard_trigger: true,
        ..Origin::native(
            MountId::try_from(n).unwrap(),
            MountId::try_from(99).unwrap(),
        )
    }
}
/// <summary>完成一次顯示，所有測試均經實際預留、定位和進入流程。</summary>
fn show<const N: usize>(
    stack: &mut OverlayStack<u64, N>,
    req: OpenOverlayRequest,
    o: Origin,
) -> Result<DialogTicket, BricksError> {
    let t = stack.prepare_overlay(req, o, Content::Present)?;
    assert!(stack.positioned(t, req.geometry_revision) && stack.activate(t));
    Ok(t)
}
/// <summary>OVL-05、OVL-16。空白與無內容不取號，純提示必須可聚焦觸發，數值零仍能顯示。</summary>
#[test]
fn empty_tip_keyboard_and_zero() -> TestResult {
    let mut s = OverlayStack::<u64, 1>::new()?;
    for kind in [OverlayKind::Tooltip, OverlayKind::Popover] {
        let r = spec(1, kind);
        let o = origin(1);
        for c in [Content::Empty, Content::Text("  \n　")] {
            assert!(s.prepare_overlay(r, o, c).is_err());
        }
        if kind == OverlayKind::Tooltip {
            assert!(
                s.prepare_overlay(
                    r,
                    Origin {
                        keyboard_trigger: false,
                        ..o
                    },
                    Content::Text("提示")
                )
                .is_err()
            );
            assert!(s.prepare_overlay(r, o, Content::Interactive).is_err());
            assert!(
                s.prepare_overlay(
                    OpenOverlayRequest {
                        trigger_mount: None,
                        ..r
                    },
                    o,
                    Content::Present
                )
                .is_err()
            );
        }
        assert_eq!(s.occupied(), 0);
        for c in [Content::Number(0), Content::Present, Content::Text("提示")] {
            let t = s.prepare_overlay(r, o, c)?;
            assert!(s.positioned(t, r.geometry_revision) && s.activate(t));
            assert!(s.force(t) && s.released(t, ReleaseRoute::Forced));
        }
    }
    Ok(())
}

/// <summary>OVL-02、OVL-30、OVL-31、OVL-P。分離掛載的兩品牌切換明暗，外觀不改寫焦點、互動、鍵盤和命中政策。</summary>
#[test]
fn detached_surfaces_follow_source_and_keep_independent_recipes() -> TestResult {
    use bricks_adapters::overlay::OverlayRecipes;
    use bricks_resolve::ResolvedScope;
    use bricks_tokens::{AppearanceInput, BrandPreset, EnvironmentRevision, ThemeMode};
    let mut s = OverlayStack::<u64, 3>::new()?;
    let mut o = origin(1);
    o.window = None;
    let pop = spec(1, OverlayKind::Popover);
    assert!(s.prepare_overlay(pop, o, Content::Present).is_err());
    o.scoped = Some(MountId::try_from(52)?);
    let parent = show(&mut s, pop, o)?;
    let a = s.route(parent).unwrap();
    let mut child = Origin {
        parent: Some(parent),
        scoped: Some(MountId::try_from(33)?),
        ..origin(2)
    };
    let tip = spec(2, OverlayKind::Tooltip);
    let t = show(&mut s, tip, child)?;
    let b = s.route(t).unwrap();
    assert_eq!(Some(a.container), o.scoped);
    assert_eq!(b.container, a.container);
    assert_ne!(a.source, b.source);
    let mut blue = ResolvedScope::preset(BrandPreset::Frost);
    blue.scope_id = a.scope;
    let mut plum = ResolvedScope::preset(BrandPreset::Plum);
    plum.scope_id = b.scope;
    let mut recipes = OverlayRecipes::default();
    let mut env = AppearanceInput::default_light(EnvironmentRevision::try_from(1)?);
    assert!(recipes.resolve(b, &blue, env).is_err());
    let baseline = recipes.resolve(a, &blue, env)?;
    assert!(recipes.set(tip.kind, "padding", 22)?);
    assert!(!recipes.set(tip.kind, "surface", 1)?);
    for name in [
        "pointer-events",
        "z-index",
        "trap",
        "inert",
        "aria-hidden",
        "offset",
        "direction",
    ] {
        assert!(recipes.set(tip.kind, name, 1).is_err());
    }
    assert!(recipes.set(tip.kind, "padding", u16::MAX).is_err());
    assert_eq!(recipes.resolve(a, &blue, env)?, baseline);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        env.mode = mode;
        let result = recipes.resolve(b, &plum, env)?;
        assert_eq!(result.panel_background, plum.palette(mode).surface);
        assert_eq!(result.arrow_fill, result.panel_background);
        assert_eq!(result.pad_px, 22);
        assert_eq!(recipes.resolve(a, &blue, env)?, blue.styles(env).overlay());
        assert_eq!(s.route(t), Some(b));
        assert!(s.trap().is_none() && s.accepts(t));
    }
    assert_eq!(s.force_scope(tip.source_scope.unwrap()), 1);
    assert!(s.released(t, ReleaseRoute::Forced) && s.accepts(parent));
    child.explicit = Some(MountId::try_from(55)?);
    let new = show(&mut s, tip, child)?;
    assert_eq!(Some(s.route(new).unwrap().container), child.explicit);
    assert!(!s.advance_geometry(new, tip.geometry_revision));
    Ok(())
}

/// <summary>API-31、LC-45、OVL-A、OVL-06、OVL-C、OVL-10。父觸發與子內容是同一鏈。真正外點只關最內層，同一輸入不可再向下冒泡。</summary>
#[test]
fn detached_menu_bubbling_and_manual_open() -> TestResult {
    let mut s = OverlayStack::<u64, 3>::new()?;
    let r = spec(1, OverlayKind::Menu);
    let a = show(&mut s, r, origin(1))?;
    for kind in [OverlayKind::Menu, OverlayKind::Popover] {
        let req = spec(2, kind);
        let b = show(
            &mut s,
            req,
            Origin {
                parent: Some(a),
                explicit: Some(MountId::try_from(24)?),
                ..origin(2)
            },
        )?;
        let g = r.geometry_revision;
        let n = if kind == OverlayKind::Menu { 3 } else { 7 };
        assert_eq!(
            s.outside(b, Hit::Outside, req.opening_input.unwrap(), g, 1)?,
            DismissOutcome::Ignored
        );
        let i = InputId::try_from(n)?;
        for hit in [
            Hit::Surface(b),
            Hit::Surface(a),
            Hit::Trigger(r.trigger_mount.unwrap()),
            Hit::Trigger(req.trigger_mount.unwrap()),
        ] {
            assert_eq!(s.outside(b, hit, i, g, 0)?, DismissOutcome::Ignored);
        }
        assert_eq!(
            s.outside(a, Hit::Outside, i, g, 0)?,
            DismissOutcome::Ignored
        );
        assert_eq!(
            s.outside(b, Hit::Outside, i, g, n)?,
            DismissOutcome::Accepted
        );
        assert_eq!(s.take_intent(b).unwrap().value, n);
        assert!(s.handoff(b) && s.released(b, ReleaseRoute::Exit));
        assert_eq!(
            s.outside(a, Hit::Outside, i, g, 0)?,
            DismissOutcome::Ignored
        );
        assert_eq!(
            s.outside(a, Hit::Surface(b), InputId::try_from(n + 1)?, g, 0)?,
            DismissOutcome::Ignored
        );
        assert!(s.accepts(a));
    }
    Ok(())
}

/// <summary>OVL-B、OVL-04、OVL-07、OVL-08、OVL-I、OVL-15。提示接收退出而保留父層焦點邊界，組字與重播沒有副作用。</summary>
#[test]
fn top_tooltip_consumes_one_escape_only() -> TestResult {
    let mut s = OverlayStack::<u64, 2>::new()?;
    let a = show(&mut s, spec(1, OverlayKind::Dialog), origin(1))?;
    let mut r = spec(2, OverlayKind::Tooltip);
    r.layer = LayerClass::Popover;
    let b = show(
        &mut s,
        r,
        Origin {
            parent: Some(a),
            ..origin(2)
        },
    )?;
    assert_eq!((s.top(), s.trap(), s.locks()), (Some(b), Some(a), 1));
    assert!(
        s.initial_focus(b, false, [r.trigger_mount, None, None])
            .is_none()
    );
    let key = event(DismissReason::Escape, 3);
    assert_eq!(
        s.request(
            b,
            DialogDismiss {
                composing: true,
                ..key
            },
            0
        )?,
        DismissOutcome::Ignored
    );
    assert_eq!(s.request(a, key, 0)?, DismissOutcome::Ignored);
    assert_eq!(s.request(b, key, 1)?, DismissOutcome::Accepted);
    assert!(s.take_intent(b).is_some() && s.handoff(b));
    assert!(s.take_focus(b, true).is_none());
    assert_eq!(s.request(a, key, 2)?, DismissOutcome::Ignored);
    assert_eq!((s.top(), s.locks()), (Some(a), 1));
    assert!(s.released(b, ReleaseRoute::Exit));
    assert!(
        s.prepare_overlay(
            OpenOverlayRequest {
                focus_scope: FocusScope::Trap,
                ..spec(3, OverlayKind::Popover)
            },
            origin(3),
            Content::Interactive
        )
        .is_err()
    );
    Ok(())
}

/// <summary>OVL-17。左右方向隨文字方向鏡射，跳過停用與分隔線，組字與跳位不產生子選單命令。</summary>
#[test]
fn logical_menu_navigation_has_explicit_leave() -> TestResult {
    use bricks_behavior::navigation::{MenuEffect, MenuEngine, MenuItemSpec, MenuKey};
    use bricks_tokens::Direction;
    let first = MenuItemSpec {
        id: 1,
        label: "開啟",
        disabled: false,
        separator: false,
        has_submenu: true,
    };
    let items = [
        first,
        MenuItemSpec {
            id: 2,
            separator: true,
            ..first
        },
        MenuItemSpec {
            id: 3,
            disabled: true,
            ..first
        },
        MenuItemSpec {
            id: 4,
            has_submenu: false,
            ..first
        },
    ];
    for (dir, enter, back) in [
        (Direction::Rtl, MenuKey::Left, MenuKey::Right),
        (Direction::Ltr, MenuKey::Right, MenuKey::Left),
    ] {
        let mut m = MenuEngine::new();
        assert_eq!(
            m.key(&items, MenuKey::Down, dir, false),
            MenuEffect::Focus(0)
        );
        assert_eq!(m.key(&items, enter, dir, true), MenuEffect::Ignored);
        assert_eq!(m.key(&items, enter, dir, false), MenuEffect::Enter(0));
        assert_eq!(m.key(&items, back, dir, false), MenuEffect::Parent);
        assert_eq!(
            m.key(&items, MenuKey::Down, dir, false),
            MenuEffect::Focus(3)
        );
        assert_eq!(m.key(&items, MenuKey::Up, dir, false), MenuEffect::Focus(0));
        assert_eq!(m.key(&items, enter, dir, false), MenuEffect::Enter(0));
        assert_eq!(m.key(&items, MenuKey::Tab, dir, false), MenuEffect::Leave);
        assert!(m.open_submenu_of.is_none());
        assert_eq!(m.key(&[], MenuKey::Down, dir, false), MenuEffect::Ignored);
    }
    Ok(())
}

/// <summary>OVL-18。返回由已訂閱的頂層消費一次，拒絕、晚到、組字和同次退出都不代辦業務或歷史。</summary>
#[test]
fn back_is_a_single_interceptable_input() -> TestResult {
    let mut s = OverlayStack::<u64, 2>::new()?;
    let a = show(&mut s, spec(1, OverlayKind::Dialog), origin(1))?;
    assert!(s.subscribe(a, Subscription::Back));
    let mut r = spec(2, OverlayKind::Drawer);
    r.dismiss.interceptable = true;
    let b = show(
        &mut s,
        r,
        Origin {
            parent: Some(a),
            ..origin(2)
        },
    )?;
    let input = event(DismissReason::Back, 4);
    assert_eq!(s.request(b, input, 0)?, DismissOutcome::Ignored);
    assert!(s.subscribe(b, Subscription::Back));
    assert_eq!(
        s.request(
            b,
            DialogDismiss {
                composing: true,
                ..input
            },
            0
        )?,
        DismissOutcome::Ignored
    );
    let DismissOutcome::Pending(check) = s.request(b, input, 5)? else {
        panic!("未進入等待")
    };
    assert!(s.resolve(check, false) && !s.resolve(check, true));
    assert_eq!(s.request(b, input, 3)?, DismissOutcome::Ignored);
    let next = event(DismissReason::Back, 5);
    let DismissOutcome::Pending(ok) = s.request(b, next, 6)? else {
        panic!("未進入等待")
    };
    assert!(s.resolve(ok, true));
    let accepted = s.take_intent(b).unwrap();
    assert_eq!((accepted.reason, accepted.value), (DismissReason::Back, 6));
    assert!(
        s.handoff(b) && s.unsubscribed(b, Subscription::Back) && s.released(b, ReleaseRoute::Exit)
    );
    assert_eq!(s.request(a, next, 7)?, DismissOutcome::Ignored);
    assert_eq!(
        s.request(a, event(DismissReason::Escape, 5), 8)?,
        DismissOutcome::Ignored
    );
    Ok(())
}

/// <summary>API-31、LC-45、OVL-F、OVL-09。內容到遮罩以及遮罩到內容都沒有關閉資格，途中開啟純提示亦清掉舊手勢。</summary>
#[test]
fn dragging_in_either_direction_consumes_backdrop_capture() -> TestResult {
    let mut s = OverlayStack::<u64, 2>::new()?;
    let a = show(&mut s, spec(1, OverlayKind::Dialog), origin(1))?;
    let serial = Some(PointerSerial::try_from(1)?);
    let hit = DialogDismiss {
        pointer: serial,
        ..event(DismissReason::BackdropClick, 3)
    };
    assert!(s.backdrop(a, None));
    assert_eq!(s.request(a, hit, 1)?, DismissOutcome::Ignored);
    assert!(s.backdrop(a, serial) && s.backdrop(a, None));
    assert_eq!(s.request(a, hit, 1)?, DismissOutcome::Ignored);
    assert!(s.backdrop(a, serial));
    let b = show(
        &mut s,
        spec(2, OverlayKind::Tooltip),
        Origin {
            parent: Some(a),
            ..origin(2)
        },
    )?;
    assert!(s.force(b));
    assert_eq!(s.request(a, hit, 1)?, DismissOutcome::Ignored);
    assert!(s.backdrop(a, serial));
    assert_eq!(s.request(a, hit, 1)?, DismissOutcome::Accepted);
    Ok(())
}

/// <summary>API-35、LC-49、INV-42、OVL-13、OVL-14、OVL-G、OVL-H。定位前不搶焦點，刪除觸發後逐一回退。等待時移焦與無候選有不同結果。</summary>
#[test]
fn initial_focus_and_restore_are_conditional() -> TestResult {
    let mut s = OverlayStack::<u64, 1>::new()?;
    let mut r = spec(1, OverlayKind::Dialog);
    r.dismiss.interceptable = true;
    let parent = MountId::try_from(5)?;
    let flow = MountId::try_from(6)?;
    let window = MountId::try_from(7)?;
    let all = FocusChoices {
        parent: Some(parent),
        flow: Some(flow),
        window: Some(window),
    };
    let none = FocusChoices::default();
    let cases = [
        (false, true, all, Restore::Moved),
        (true, true, all, Restore::Target(r.trigger_mount.unwrap())),
        (true, false, all, Restore::Target(parent)),
        (
            true,
            false,
            FocusChoices {
                parent: None,
                ..all
            },
            Restore::Target(flow),
        ),
        (
            true,
            false,
            FocusChoices {
                window: Some(window),
                ..none
            },
            Restore::Target(window),
        ),
        (true, false, none, Restore::NoCandidate),
    ];
    for (n, (owned, eligible, choices, result)) in cases.into_iter().enumerate() {
        let t = s.prepare_overlay(r, origin(1), Content::Interactive)?;
        let list = [Some(MountId::INVALID), Some(flow), Some(window)];
        assert!(s.initial_focus(t, false, list).is_none());
        assert!(!s.activate(t));
        assert!(s.positioned(t, r.geometry_revision));
        assert!(s.initial_focus(t, false, list).is_none());
        assert!(s.activate(t));
        assert!(s.initial_focus(t, true, list).is_none());
        assert_eq!(s.initial_focus(t, false, list), Some(flow));
        let DismissOutcome::Pending(check) =
            s.request(t, event(DismissReason::Escape, n as u64 + 2), 0)?
        else {
            panic!("等待中")
        };
        assert!(s.resolve(check, true));
        assert!(s.take_intent(t).is_some() && s.handoff(t));
        assert_eq!(s.restore_focus(t, owned, eligible, choices), result);
        assert_eq!(s.restore_focus(t, true, true, all), Restore::Superseded);
        assert!(s.released(t, ReleaseRoute::Exit));
    }
    Ok(())
}

/// <summary>OVL-22。四角空間不足、無效錨點與實體不符不能把必要互動偷偷裁掉或自動升級模態。</summary>
#[test]
fn fallback_respects_kind_and_modal_permission() {
    use bricks_behavior::overlay::geometry::{Alternative as A, Fallback as F};
    for reason in [
        F::NoSpace,
        F::Unreadable,
        F::CorrectionFailed,
        F::Oscillation,
    ] {
        assert_eq!(
            reason.alternative(OverlayKind::Tooltip, true),
            A::Description
        );
        assert_eq!(reason.alternative(OverlayKind::Menu, false), A::Reject);
        assert_eq!(reason.alternative(OverlayKind::Menu, true), A::Drawer);
        assert_eq!(reason.alternative(OverlayKind::Popover, false), A::Limited);
        assert_eq!(reason.alternative(OverlayKind::Popover, true), A::Dialog);
        for kind in [OverlayKind::Dialog, OverlayKind::Drawer] {
            assert_eq!(reason.alternative(kind, false), A::FullScreen);
        }
    }
    assert_eq!(
        F::ProjectionMismatch.alternative(OverlayKind::Popover, true),
        A::Reject
    );
    assert_eq!(
        F::HiddenAnchor.alternative(OverlayKind::Menu, true),
        A::Reject
    );
}

/// <summary>OVL-28、OVL-L、OVL-N。門檻以最初位置計算，視口變動只保留最新重排，同幀舊命中和攔截沒有交付資格。</summary>
#[test]
fn internal_scroll_viewport_and_threshold_use_distinct_paths() -> TestResult {
    use ScrollEffect as E;
    use ScrollEvent as S;
    let mut s = OverlayStack::<u64, 2>::new()?;
    let mut r = spec(1, OverlayKind::Menu);
    r.dismiss.interceptable = true;
    r.scroll = ScrollPolicy::CloseOnScroll;
    let a = s.prepare_overlay(r, origin(1), Content::Present)?;
    assert!(s.scroll_origin(a, [2, 10], 8));
    assert!(!s.scroll_origin(a, [2, 15], 8));
    assert!(s.positioned(a, r.geometry_revision) && s.activate(a));
    let rev = GeometryRevision::try_from;
    let bg = |y| S::Background { position: [2, y] };
    assert_eq!(s.scroll_event(a, S::Inside, rev(1)?, 1)?, E::Ignored);
    assert_eq!(s.scroll_event(a, bg(18), rev(1)?, 2)?, E::Ignored);
    let E::Dismiss(DismissOutcome::Pending(p)) = s.scroll_event(a, bg(19), rev(1)?, 3)? else {
        panic!("未超過門檻")
    };
    assert_eq!(s.scroll_event(a, bg(20), rev(1)?, 4)?, E::Ignored);
    assert_eq!(s.scroll_event(a, S::Viewport, rev(2)?, 4)?, E::Reflow);
    assert!(!s.resolve(p, true));
    assert_eq!(s.scroll_event(a, S::Viewport, rev(3)?, 4)?, E::Reflow);
    assert_eq!(s.scroll_event(a, bg(20), rev(1)?, 4)?, E::Ignored);
    assert_eq!(s.take_reflow(a), Some(rev(3)?));
    assert_eq!(s.take_reflow(a), None);
    let E::Dismiss(DismissOutcome::Pending(q)) = s.scroll_event(a, bg(i32::MIN), rev(3)?, 5)?
    else {
        panic!("極值遺失")
    };
    assert!(s.resolve(q, true));
    let command = s.take_intent(a).unwrap();
    assert_eq!(
        (command.reason, command.value),
        (DismissReason::ScrollThreshold, 5)
    );
    assert!(s.handoff(a) && s.released(a, ReleaseRoute::Exit));
    for (policy, result) in [
        (ScrollPolicy::Ignore, E::Ignored),
        (ScrollPolicy::Reposition, E::Reflow),
    ] {
        let b = show(
            &mut s,
            OpenOverlayRequest {
                scroll: policy,
                ..r
            },
            origin(1),
        )?;
        assert_eq!(s.scroll_event(b, bg(35), rev(2)?, 7)?, result);
        assert!(s.force(b) && s.take_reflow(b).is_none() && s.released(b, ReleaseRoute::Forced));
    }
    Ok(())
}

/// <summary>API-39、LC-52、OVL-M、OVL-27、OVL-03、OVL-D。兩個獨立模態持有同一背景，先後退出、提前完成下層動畫或容器換代都只恢復一次。</summary>
#[test]
fn scoped_lock_restores_original_only_at_last_handoff() -> TestResult {
    let mut s = OverlayStack::<u64, 3>::new()?;
    let original = Background {
        mount: MountId::try_from(40)?,
        position: [13, 87],
        gutter: 17,
        style: 112,
    };
    let g = GeometryRevision::try_from(1)?;
    for reverse in [false, true] {
        for changed in [false, true] {
            let a = s.prepare_overlay(
                spec(1, OverlayKind::Dialog),
                origin(1),
                Content::Interactive,
            )?;
            let b = s.prepare_overlay(
                spec(2, OverlayKind::Drawer),
                origin(2),
                Content::Interactive,
            )?;
            assert!(s.positioned(a, g) && s.positioned(b, g));
            assert_eq!(s.activate_locked(a, original), Some(true));
            assert_eq!(
                s.activate_locked(
                    b,
                    Background {
                        position: [0, 0],
                        style: 0,
                        gutter: 0,
                        ..original
                    }
                ),
                Some(false)
            );
            assert_eq!(
                s.scroll_event(b, ScrollEvent::Background { position: [0, 0] }, g, 0)?,
                ScrollEffect::Blocked
            );
            assert_eq!(s.locks(), 2);
            let child = show(
                &mut s,
                spec(3, OverlayKind::Menu),
                Origin {
                    parent: Some(b),
                    ..origin(3)
                },
            )?;
            assert_eq!(
                s.scroll_event(child, ScrollEvent::Inside, g, 0)?,
                ScrollEffect::Ignored
            );
            let newer = GeometryRevision::try_from(2)?;
            assert_eq!(
                s.scroll_event(child, ScrollEvent::Viewport, newer, 0)?,
                ScrollEffect::Reflow
            );
            assert_eq!(s.take_reflow(child), Some(newer));
            assert!(s.force(child) && s.released(child, ReleaseRoute::Forced));
            assert_eq!(s.locks(), 2);
            let (first, last) = if reverse { (b, a) } else { (a, b) };
            let close = event(DismissReason::Programmatic, 4);
            assert_eq!(s.request(first, close, 3)?, DismissOutcome::Accepted);
            assert!(s.take_intent(first).is_some() && s.handoff(first));
            assert_eq!(s.take_background(first, Some(original.mount)), None);
            assert!(s.released(first, ReleaseRoute::Exit));
            assert!(s.accepts(last) && s.locks() == 1);
            assert_eq!(s.request(last, close, 4)?, DismissOutcome::Accepted);
            assert!(s.take_intent(last).is_some() && s.handoff(last));
            assert!(!s.released(last, ReleaseRoute::Exit));
            let actual = if changed {
                MountId::try_from(41)?
            } else {
                original.mount
            };
            assert_eq!(
                s.take_background(last, Some(actual)),
                (!changed).then_some(original)
            );
            assert_eq!(s.take_background(last, Some(original.mount)), None);
            assert!(s.released(last, ReleaseRoute::Exit));
            assert_eq!((s.locks(), s.depth(), s.occupied()), (0, 0, 0));
        }
    }
    Ok(())
}

/// <summary>LC-05、OVL-12、OVL-34。容量已滿時卸載父作用域，包括定位中的孫層。保留子層已接受意圖，原生釋放與交付順序獨立。</summary>
#[test]
fn parent_detach_retires_the_entire_lineage() -> TestResult {
    let mut s = OverlayStack::<u64, 3>::new()?;
    let a = show(&mut s, spec(1, OverlayKind::Dialog), origin(1))?;
    let b = show(
        &mut s,
        spec(2, OverlayKind::Menu),
        Origin {
            parent: Some(a),
            ..origin(2)
        },
    )?;
    let c = s.prepare_overlay(
        spec(3, OverlayKind::Tooltip),
        Origin {
            parent: Some(b),
            ..origin(3)
        },
        Content::Text("鍵盤"),
    )?;
    assert!(s.prepare(spec(4, OverlayKind::Dialog)).is_err());
    assert_eq!(
        s.request(b, event(DismissReason::Escape, 9), 49)?,
        DismissOutcome::Accepted
    );
    assert_eq!(s.force_scope(ScopeId::try_from(1)?), 1);
    assert_eq!((s.locks(), s.depth(), s.occupied()), (0, 0, 3));
    assert!(!s.positioned(c, GeometryRevision::try_from(1)?) && !s.activate(c));
    assert!(!s.released(c, ReleaseRoute::Exit));
    assert!(
        s.released(c, ReleaseRoute::Forced)
            && s.released(b, ReleaseRoute::Forced)
            && s.released(a, ReleaseRoute::Forced)
    );
    assert_eq!(
        s.phase(c),
        Some(DialogPhase::Closed(CloseStatus::NeverOpened))
    );
    assert_eq!(s.occupied(), 1);
    assert_eq!(s.take_intent(b).unwrap().value, 49);
    assert_eq!(s.occupied(), 0);
    assert!(s.take_intent(b).is_none());
    // 已交接的子層只等待自己的動畫。父作用域卸載不得把它改為強制退場。
    let parent = show(&mut s, spec(1, OverlayKind::Dialog), origin(1))?;
    assert_ne!(parent, a);
    assert!(s.route(a).is_none());
    assert!(s.route(parent).is_some());
    let child = show(
        &mut s,
        spec(2, OverlayKind::Menu),
        Origin {
            parent: Some(parent),
            ..origin(2)
        },
    )?;
    assert_eq!(
        s.request(child, event(DismissReason::Escape, 10), 50)?,
        DismissOutcome::Accepted
    );
    assert!(s.take_intent(child).is_some() && s.handoff(child));
    assert!(s.force(parent) && s.awaits_exit(child));
    assert!(s.released(parent, ReleaseRoute::Forced) && s.released(child, ReleaseRoute::Exit));
    assert_eq!(s.occupied(), 0);
    Ok(())
}

/// <summary>API-43、LC-56、INV-48、OVL-01、OVL-E、OVL-O、OVL-29。千輪重開，交錯強制卸載、舊攔截和動畫，每次觀察器、返回訂閱和計時器逐一核銷。</summary>
#[test]
fn thousand_reopens_balance_every_subscription() -> TestResult {
    let mut s = OverlayStack::<u64, 1>::new()?;
    let mut r = spec(1, OverlayKind::Popover);
    r.dismiss.interceptable = true;
    let resources = [
        Subscription::Observer,
        Subscription::Timer,
        Subscription::Back,
    ];
    let mut old: Option<(DialogTicket, DismissCheck)> = None;
    for n in 0..1000 {
        let t = show(&mut s, r, origin(1))?;
        assert!(
            s.prepare_overlay(spec(2, OverlayKind::Menu), origin(2), Content::Present)
                .is_err()
        );
        assert_eq!(s.geometry(t), Some(r.geometry_revision));
        assert!(s.advance_geometry(t, GeometryRevision::try_from(2)?));
        for kind in resources {
            assert!(s.subscribe(t, kind) && !s.subscribe(t, kind));
        }
        if let Some((previous, check)) = old {
            assert!(previous.open().incarnation < t.open().incarnation);
            assert!(!s.positioned(previous, r.geometry_revision) && s.geometry(previous).is_none());
            assert_eq!(
                s.restore_focus(previous, true, true, FocusChoices::default()),
                Restore::Superseded
            );
            assert!(!s.resolve(check, true) && !s.released(previous, ReleaseRoute::Exit));
            assert!(
                !s.unsubscribed(previous, Subscription::Timer)
                    && s.subscribed(t, Subscription::Timer)
            );
            assert!(s.accepts(t));
        }
        let DismissOutcome::Pending(check) =
            s.request(t, event(DismissReason::Escape, 2 * n + 2), n)?
        else {
            panic!("缺少攔截")
        };
        assert!(s.resolve(check, false));
        let route = if n % 2 == 0 {
            assert!(s.force(t));
            ReleaseRoute::Forced
        } else {
            let DismissOutcome::Pending(ok) =
                s.request(t, event(DismissReason::Escape, 2 * n + 3), n)?
            else {
                panic!("缺少重試")
            };
            assert!(!s.resolve(check, true) && s.resolve(ok, true));
            assert_eq!(s.take_intent(t).unwrap().value, n);
            assert!(s.handoff(t));
            ReleaseRoute::Exit
        };
        for kind in resources {
            assert!(!s.released(t, route) && s.unsubscribed(t, kind));
            assert!(!s.unsubscribed(t, kind));
        }
        assert!(s.released(t, route) && !s.released(t, route));
        assert_eq!((s.depth(), s.locks(), s.occupied()), (0, 0, 0));
        old = Some((t, check));
    }
    Ok(())
}

/// <summary>API-42、LC-54、INV-46、OVL-32、OVL-R。沒有共同焦點權威時雙向拒絕混用，包括尚未釋放的退場動畫。</summary>
#[test]
fn authority_cannot_be_swapped_mid_handoff() -> TestResult {
    let mut s = OverlayStack::<u64, 3>::new()?;
    let r = spec(1, OverlayKind::Dialog);
    let web = Origin {
        authority: Authority::Web,
        ..origin(2)
    };
    let menu = spec(2, OverlayKind::Menu);
    let a = show(&mut s, r, origin(1))?;
    assert!(
        s.prepare_overlay(
            menu,
            Origin {
                parent: Some(a),
                ..web
            },
            Content::Present
        )
        .is_err()
    );
    assert!(s.accepts(a) && s.trap() == Some(a));
    assert!(s.force(a));
    assert!(s.prepare_overlay(menu, web, Content::Present).is_err());
    assert!(s.released(a, ReleaseRoute::Forced));
    let b = show(&mut s, menu, web)?;
    assert!(s.prepare(r).is_err());
    assert!(
        s.prepare_overlay(r, origin(1), Content::Interactive)
            .is_err()
    );
    assert_eq!(
        s.restore_focus(a, true, true, FocusChoices::default()),
        Restore::Superseded
    );
    assert!(s.accepts(b) && s.trap().is_none());
    Ok(())
}

/// <summary>API-40、LC-53、INV-45、OVL-33、OVL-Q。舊頁同時有量測、已確認命令與關閉攔截。重載後不能再經舊頁存取，新頁等待資源核銷且不重播。</summary>
#[test]
fn tauri_reload_fences_position_interception_and_delivery() -> TestResult {
    use bricks_adapters::tauri::{HandshakeRequest, TauriBridge};
    use bricks_resolve::{CatalogCoveragePolicy, CatalogVersion};
    use bricks_tokens::{EnvironmentRevision, PublicationId, WindowId};
    let mut bridge = TauriBridge::<2>::new(
        WindowId::try_from(1)?,
        CatalogCoveragePolicy::RequireFullCatalog,
    );
    let setup = |b: &mut TauriBridge<2>, n: u8| -> Result<_, BricksError> {
        let h = b.begin_handshake(
            HandshakeRequest {
                protocol_major: 1,
                protocol_minor: 0,
                frontend_catalog: CatalogVersion { major: 1, minor: 0 },
                client_challenge: [n; 32],
                frontend_has_uncovered_entries: false,
            },
            [n + 1; 32],
        )?;
        assert!(b.page_overlays(h.page_id).is_err());
        let p = PublicationId::try_from(1)?;
        let env = EnvironmentRevision::try_from(1)?;
        b.prepare_publish(p, env)?;
        b.mark_committing()?;
        b.accept_applied_ack(h.page_id, h.page_token, p, env)?;
        Ok(h)
    };
    let h = setup(&mut bridge, 1)?;
    assert!(!format!("{bridge:?}").contains(&format!("{:?}", h.page_token)));
    let s = bridge.page_overlays(h.page_id)?;
    let o = Origin {
        authority: Authority::Web,
        ..origin(1)
    };
    let mut r = spec(1, OverlayKind::Menu);
    let a = show(s, r, o)?;
    assert_eq!(
        s.request(a, event(DismissReason::Programmatic, 2), 101)?,
        DismissOutcome::Accepted
    );
    r.overlay_id = OverlayId::try_from(2)?;
    r.dismiss.interceptable = true;
    let b = show(s, r, o)?;
    let DismissOutcome::Pending(old) = s.request(b, event(DismissReason::Escape, 3), 102)? else {
        panic!("缺少關閉判斷")
    };
    let c = s.prepare_overlay(spec(3, OverlayKind::Popover), o, Content::Number(0))?;
    assert!(s.subscribe(c, Subscription::Observer));
    bridge.on_page_load();
    assert!(bridge.page_overlays(h.page_id).is_err());
    let next = setup(&mut bridge, 3)?;
    assert!(!bridge.accept_overlay_position(h.page_id, o.source, c, r.geometry_revision));
    assert!(!bridge.accept_overlay_position(next.page_id, o.source, c, r.geometry_revision));
    assert!(bridge.page_overlays(h.page_id).is_err());
    assert!(bridge.page_overlays(next.page_id).is_err());
    let retired = bridge.retired_overlays().unwrap();
    assert_eq!(retired.retiring().count(), 3);
    assert!(retired.retiring().all(|t| [a, b, c].contains(&t)));
    assert!(!retired.positioned(c, r.geometry_revision) && !retired.resolve(old, true));
    assert!(retired.unsubscribed(c, Subscription::Observer));
    for t in [b, c, a] {
        assert!(retired.released(t, ReleaseRoute::Forced));
    }
    assert!(retired.prepare_overlay(r, o, Content::Present).is_err());
    assert_eq!(retired.take_intent(a).unwrap().value, 101);
    assert_eq!(retired.retiring().count(), 0);
    assert!(retired.take_intent(a).is_none() && retired.take_intent(b).is_none());
    let fresh = bridge.page_overlays(next.page_id)?;
    assert_eq!((fresh.depth(), fresh.occupied()), (0, 0));
    let new = fresh.prepare_overlay(r, o, Content::Present)?;
    let g = GeometryRevision::try_from(2)?;
    assert!(fresh.advance_geometry(new, g));
    assert!(!bridge.accept_overlay_position(h.page_id, o.source, new, g));
    assert!(!bridge.accept_overlay_position(next.page_id, origin(2).source, new, g));
    assert!(!bridge.accept_overlay_position(next.page_id, o.source, new, r.geometry_revision));
    assert!(!bridge.accept_overlay_position(next.page_id, o.source, b, g));
    assert!(bridge.accept_overlay_position(next.page_id, o.source, new, g));
    assert!(!bridge.accept_overlay_position(next.page_id, o.source, new, g));
    let fresh = bridge.page_overlays(next.page_id)?;
    assert!(fresh.activate(new));
    assert_ne!(new, b);
    assert!(
        !fresh.resolve(old, true)
            && fresh.take_intent(a).is_none()
            && !fresh.positioned(c, r.geometry_revision)
    );
    assert!(fresh.accepts(new));
    Ok(())
}

/// <summary>API-34、LC-48、INV-40。舊遮罩放開不能奪走新版面已捕捉的另一指標。重播舊事件後，新放開應仍可關閉。</summary>
#[test]
fn stale_release_cannot_steal_a_new_pointer() -> TestResult {
    let mut s = OverlayStack::<u64, 1>::new()?;
    let t = show(&mut s, spec(1, OverlayKind::Dialog), origin(1))?;
    let first = Some(PointerSerial::try_from(1)?);
    let second = Some(PointerSerial::try_from(2)?);
    let newer = GeometryRevision::try_from(2)?;
    assert!(s.backdrop(t, first) && s.advance_geometry(t, newer) && s.backdrop(t, second));
    let old = DialogDismiss {
        pointer: first,
        ..event(DismissReason::BackdropClick, 2)
    };
    assert_eq!(s.request(t, old, 3)?, DismissOutcome::Ignored);
    let current = DialogDismiss {
        geometry: newer,
        pointer: second,
        ..event(DismissReason::BackdropClick, 3)
    };
    assert_eq!(s.request(t, current, 4)?, DismissOutcome::Accepted);
    assert_eq!(s.take_intent(t).unwrap().value, 4);
    Ok(())
}

/// <summary>API-34、LC-48、INV-40。三種依靠命中的關閉報告過期，三種命令即使攜帶舊版仍各自按政策仲裁。</summary>
#[test]
fn stale_geometry_has_a_typed_reply_only_for_hit_dependent_input() -> TestResult {
    use DismissReason::*;
    for reason in [
        BackdropClick,
        OutsidePointer,
        ScrollThreshold,
        Escape,
        Cancel,
        Programmatic,
    ] {
        let mut s = OverlayStack::<u64, 1>::new()?;
        let mut r = spec(1, OverlayKind::Popover);
        r.scroll = ScrollPolicy::CloseOnScroll;
        r.dismiss.interceptable = true;
        let key = show(&mut s, r, origin(1))?;
        let geometry = GeometryRevision::try_from(2)?;
        assert!(s.advance_geometry(key, geometry));
        let mut e = event(reason, 5);
        e.pointer = Some(PointerSerial::try_from(7)?);
        assert!(s.backdrop(key, e.pointer));
        let report = s.request_checked(key, e, 9)?;
        match reason {
            BackdropClick | OutsidePointer | ScrollThreshold => {
                assert_eq!(report, DismissReport::StaleGeometry);
                assert_eq!(s.phase(key), Some(DialogPhase::Open));
                assert_eq!(s.geometry(key), Some(geometry));
                assert!(s.take_intent(key).is_none() && s.accepts(key));
                if reason == BackdropClick {
                    assert_eq!(
                        s.request_checked(key, DialogDismiss { geometry, ..e }, 0)?,
                        DismissReport::Current(DismissOutcome::Ignored)
                    );
                }
                assert!(s.force(key) && s.released(key, ReleaseRoute::Forced));
                continue;
            }
            Programmatic => assert_eq!(report, DismissReport::Current(DismissOutcome::Accepted)),
            Escape | Cancel => {
                let DismissReport::Current(DismissOutcome::Pending(p)) = report else {
                    panic!("鍵盤命令丟失")
                };
                assert!(s.resolve(p, true) && !s.resolve(p, true));
            }
            _ => unreachable!(),
        }
        let intent = s.take_intent(key).unwrap();
        assert_eq!((intent.reason, intent.value), (reason, 9));
        assert!(s.handoff(key) && s.geometry(key).is_none() && s.released(key, ReleaseRoute::Exit));
    }
    Ok(())
}

/// <summary>TH-30、INV-41。字型或方向可能在首輪定位中或進場期間變更，舊回覆與上一輪的啟動均不能越過新量測。</summary>
#[test]
fn invalidation_before_first_frame_requires_new_position() -> TestResult {
    for entered in [false, true] {
        let mut s = OverlayStack::<u64, 1>::new()?;
        let r = spec(1, OverlayKind::Dialog);
        let t = s.prepare_overlay(r, origin(1), Content::Interactive)?;
        if entered {
            assert!(s.positioned(t, r.geometry_revision));
        }
        let g = GeometryRevision::try_from(2)?;
        assert!(s.advance_geometry(t, g));
        assert!(!s.positioned(t, r.geometry_revision) && !s.activate(t));
        assert_eq!(
            (s.phase(t), s.locks(), s.geometry(t)),
            (Some(DialogPhase::Preparing), 0, Some(g))
        );
        assert!(!s.advance_geometry(t, g) && !s.advance_geometry(t, r.geometry_revision));
        assert!(s.positioned(t, g) && s.activate(t));
        assert_eq!(s.locks(), 1);
        assert!(s.force(t) && s.released(t, ReleaseRoute::Forced));
    }
    Ok(())
}

use bricks_adapters::overlay::{OverlayEnvironment, OverlayRecipes, ResolvedScope};
use bricks_tokens::{
    AppearanceInput, BrandPreset, Direction, EnvironmentRevision, LayoutRevision, ThemeMode,
};

/// <summary>為一個邏輯來源固定一份品牌和字型。外部容器沒有它自己的配色權限。</summary>
fn appearance(r: OpenOverlayRequest, brand: BrandPreset) -> (ResolvedScope, OverlayEnvironment) {
    let mut scope = ResolvedScope::preset(brand);
    scope.scope_id = r.source_scope;
    let env = OverlayEnvironment {
        appearance: AppearanceInput::default_light(EnvironmentRevision::try_from(1).unwrap()),
        font: LayoutRevision::try_from(1).unwrap(),
        hovered: false,
    };
    (scope, env)
}

/// <summary>API-44、TH-29、TH-31、INV-44。兩品牌的五個來源分別覆寫外觀，改變懸停或箭頭不會改寫其他四類的配方或關閉政策。</summary>
#[test]
fn five_surface_roles_keep_independent_hover_and_focus() -> TestResult {
    use OverlayKind::*;
    let kinds = [Dialog, Drawer, Menu, Popover, Tooltip];
    for brand in [BrandPreset::Frost, BrandPreset::Plum] {
        let mut s = OverlayStack::<u64, 1>::new()?;
        for (i, kind) in kinds.into_iter().enumerate() {
            let mut recipes = OverlayRecipes::default();
            let pad = 21 + i as u16;
            recipes
                .apply(
                    kind,
                    &[
                        ("padding", pad),
                        ("surface", 1),
                        ("arrow", 1),
                        ("focus-ring", 1),
                        ("hover", 1),
                    ],
                )
                .unwrap();
            for (j, test) in kinds.into_iter().enumerate() {
                let r = spec(j as u64 + 1, test);
                let o = Origin {
                    explicit: Some(MountId::try_from(80)?),
                    ..origin(j as u64 + 1)
                };
                let t = show(&mut s, r, o)?;
                let route = s.route(t).unwrap();
                let (scope, mut env) = appearance(r, brand);
                let mut frame = recipes.frame(&s, t, &scope, env)?;
                assert_eq!(route.kind, test);
                assert_eq!(route.container, o.explicit.unwrap());
                let pal = scope.palette(ThemeMode::Light);
                if test == kind {
                    assert_eq!(frame.panel().pad_px, pad);
                    assert_eq!(frame.panel().panel_background, pal.surface);
                    assert_eq!(frame.panel().arrow_fill, pal.accent);
                    assert_eq!(frame.focus_ring(), pal.text);
                }
                env.hovered = true;
                assert_eq!(
                    frame.refresh(&mut s, &recipes, &scope, env)?,
                    r.geometry_revision
                );
                if test == kind {
                    assert_eq!(frame.panel().panel_background, pal.chosen_subtle);
                    assert_eq!(frame.panel().arrow_fill, pal.accent);
                } else {
                    assert_eq!(frame, OverlayRecipes::default().frame(&s, t, &scope, env)?);
                }
                assert_eq!(s.route(t), Some(route));
                assert_eq!(s.trap() == Some(t), r.modality == Modality::Modal);
                assert_eq!(
                    s.request(t, event(DismissReason::Escape, (i * 5 + j + 10) as u64), 0)?,
                    DismissOutcome::Accepted
                );
                assert!(
                    s.take_intent(t).is_some() && s.handoff(t) && s.released(t, ReleaseRoute::Exit)
                );
                assert!(frame.refresh(&mut s, &recipes, &scope, env).is_err());
            }
        }
    }
    Ok(())
}

/// <summary>TH-30、INV-24。只換色、陰影或動效保留版次。含字型在內的尺寸變更各使原定位失效，失敗時不部分換色。</summary>
#[test]
fn style_refresh_only_invalidates_measured_properties() -> TestResult {
    let mut s = OverlayStack::<u64, 1>::new()?;
    let mut recipes = OverlayRecipes::default();
    let r = spec(1, OverlayKind::Popover);
    let (scope, mut env) = appearance(r, BrandPreset::Plum);
    let t = s.prepare_overlay(r, origin(1), Content::Interactive)?;
    let mut frame = recipes.frame(&s, t, &scope, env)?;
    recipes
        .apply(
            r.kind,
            &[("surface", 1), ("shadow", 10), ("motion-percent", 50)],
        )
        .unwrap();
    env.appearance.mode = ThemeMode::Dark;
    env.appearance.revision = EnvironmentRevision::try_from(2)?;
    assert_eq!(
        frame.refresh(&mut s, &recipes, &scope, env)?,
        r.geometry_revision
    );
    assert_eq!(frame.panel().shadow_offset_px, 10);
    assert_eq!(frame.duration_ms(), 110);
    for n in 2..=5 {
        let prev = GeometryRevision::try_from(n - 1)?;
        let fresh = GeometryRevision::try_from(n)?;
        assert!(s.positioned(t, prev));
        match n {
            2 => env.font = LayoutRevision::try_from(2)?,
            3 => recipes.apply(r.kind, &[("padding", 37)]).unwrap(),
            4 => env.appearance.direction = Direction::Rtl,
            _ => env.appearance.scale_percent = 200,
        }
        env.appearance.revision = EnvironmentRevision::try_from(n + 1)?;
        assert_eq!(frame.refresh(&mut s, &recipes, &scope, env)?, fresh);
        assert_eq!(frame.panel().environment_revision, env.appearance.revision);
        assert_eq!(frame.refresh(&mut s, &recipes, &scope, env)?, fresh);
        assert!(!s.activate(t) && !s.positioned(t, prev));
        let mut late = env;
        late.appearance.revision = EnvironmentRevision::try_from(1)?;
        late.appearance.mode = ThemeMode::Light;
        assert!(frame.refresh(&mut s, &recipes, &scope, late).is_err());
        assert_eq!(frame.panel().panel_background, scope.dark.surface);
    }
    let g = GeometryRevision::try_from(5)?;
    assert!(s.positioned(t, g) && s.activate(t));
    env.appearance.revision = EnvironmentRevision::try_from(7)?;
    env.appearance.reduced_motion = true;
    env.appearance.forced_colors = true;
    assert_eq!(frame.refresh(&mut s, &recipes, &scope, env)?, g);
    assert_eq!(
        (
            frame.panel().shadow_offset_px,
            frame.duration_ms(),
            frame.focus_ring()
        ),
        (0, 0, scope.dark.text)
    );
    Ok(())
}

/// <summary>API-41、LC-55、TH-32、INV-18。所有資源類別與關閉攔截已滿，惡意欄位連同前面的合法欄位一起拒絕，清理和核銷不受影響。</summary>
#[test]
fn full_overlay_rejects_non_visual_fields_atomically() -> TestResult {
    let mut r = spec(1, OverlayKind::Popover);
    r.dismiss.interceptable = true;
    let mut s = OverlayStack::<u64, 1>::new()?;
    let t = show(&mut s, r, origin(1))?;
    let resources = [
        Subscription::Back,
        Subscription::Timer,
        Subscription::Observer,
    ];
    for res in resources {
        assert!(s.subscribe(t, res) && !s.subscribe(t, res));
    }
    let secret = 73145090019;
    let DismissOutcome::Pending(check) = s.request(t, event(DismissReason::Cancel, 2), secret)?
    else {
        panic!("缺少攔截")
    };
    assert!(
        s.prepare_overlay(
            spec(2, OverlayKind::Tooltip),
            origin(2),
            Content::Text("private-data")
        )
        .is_err()
    );
    assert_eq!(
        s.request(t, event(DismissReason::Escape, 3), 0)?,
        DismissOutcome::Ignored
    );
    let (scope, env) = appearance(r, BrandPreset::Frost);
    let mut recipes = OverlayRecipes::default();
    let first = recipes.frame(&s, t, &scope, env)?;
    for blocked in [
        "z-index",
        "offset",
        "pointer-events",
        "aria-hidden",
        "tabindex",
        "focus-policy",
        "content-log",
        "padding",
        "private-data",
    ] {
        let err = recipes
            .apply(r.kind, &[("padding", 45), (blocked, 1)])
            .unwrap_err();
        assert_eq!(err.index, 1);
        assert_eq!(recipes.frame(&s, t, &scope, env)?, first);
        assert!(!format!("{err:?} {s:?}").contains("private-data"));
        assert!(!format!("{s:?}").contains("73145090019"));
    }
    assert!(recipes.apply(r.kind, &[("hover", 0); 8]).is_err());
    assert!(s.resolve(check, true) && !s.resolve(check, true));
    assert_eq!(s.take_intent(t).unwrap().value, secret);
    assert!(s.handoff(t));
    for res in resources {
        assert!(!s.released(t, ReleaseRoute::Exit) && s.unsubscribed(t, res));
    }
    assert!(s.released(t, ReleaseRoute::Exit) && s.occupied() == 0);
    Ok(())
}

/// <summary>API-32、LC-46。模態內先退出提示，再以兩層選單重播中文組字與真實退出，最後點外部。每次只有一個擁有者。</summary>
#[test]
fn modal_menu_chain_has_one_keyboard_owner() -> TestResult {
    let mut s = OverlayStack::<u64, 3>::new()?;
    let modal = show(&mut s, spec(1, OverlayKind::Dialog), origin(1))?;
    let child = |n, parent| Origin {
        parent: Some(parent),
        ..origin(n)
    };
    let tip = show(&mut s, spec(2, OverlayKind::Tooltip), child(2, modal))?;
    let exit = event(DismissReason::Escape, 2);
    assert_eq!(s.request(tip, exit, 1)?, DismissOutcome::Accepted);
    assert!(s.take_intent(tip).is_some() && s.handoff(tip) && s.released(tip, ReleaseRoute::Exit));
    let menu = spec(3, OverlayKind::Menu);
    let g = menu.geometry_revision;
    let parent = show(&mut s, menu, child(3, modal))?;
    let leaf = show(&mut s, spec(4, OverlayKind::Menu), child(4, parent))?;
    let escape = event(DismissReason::Escape, 4);
    for t in [leaf, parent, modal] {
        assert_eq!(
            s.request(
                t,
                DialogDismiss {
                    composing: true,
                    ..escape
                },
                2
            )?,
            DismissOutcome::Ignored
        );
        assert!(s.take_intent(t).is_none());
    }
    for hit in [
        Hit::Surface(leaf),
        Hit::Trigger(menu.trigger_mount.unwrap()),
    ] {
        assert_eq!(
            s.outside(leaf, hit, InputId::try_from(3)?, g, 3)?,
            DismissOutcome::Ignored
        );
    }
    assert_eq!((s.top(), s.trap(), s.locks()), (Some(leaf), Some(modal), 1));
    assert_eq!(s.request(leaf, escape, 4)?, DismissOutcome::Accepted);
    assert!(
        s.take_intent(leaf).is_some() && s.handoff(leaf) && s.released(leaf, ReleaseRoute::Exit)
    );
    assert_eq!(s.request(parent, escape, 4)?, DismissOutcome::Ignored);
    let click = InputId::try_from(5)?;
    assert_eq!(
        s.outside(parent, Hit::Outside, click, g, 5)?,
        DismissOutcome::Accepted
    );
    assert!(
        s.take_intent(parent).is_some()
            && s.handoff(parent)
            && s.released(parent, ReleaseRoute::Exit)
    );
    assert_eq!(
        s.outside(modal, Hit::Outside, click, g, 6)?,
        DismissOutcome::Ignored
    );
    assert!(s.accepts(modal) && s.force(modal) && s.released(modal, ReleaseRoute::Forced));
    Ok(())
}

/// <summary>API-33、LC-47、INV-48。下層先交接，頂層拒絕一次後立即關閉重開。舊攔截、復焦、動畫各送兩次。</summary>
#[test]
fn reopening_before_animations_finish_keeps_the_latest_lock() -> TestResult {
    let mut s = OverlayStack::<u64, 3>::new()?;
    let lower = show(&mut s, spec(1, OverlayKind::Dialog), origin(1))?;
    let mut req = spec(2, OverlayKind::Drawer);
    req.dismiss.interceptable = true;
    let upper = show(&mut s, req, origin(2))?;
    let close = event(DismissReason::Programmatic, 4);
    assert_eq!(s.request(lower, close, 0)?, DismissOutcome::Accepted);
    assert!(s.take_intent(lower).is_some() && s.handoff(lower) && s.accepts(upper));
    let DismissOutcome::Pending(p) = s.request(upper, event(DismissReason::Escape, 2), 1)? else {
        panic!("缺少攔截")
    };
    assert!(s.resolve(p, false) && s.accepts(upper));
    assert_eq!(s.request(upper, close, 2)?, DismissOutcome::Accepted);
    assert!(s.take_intent(upper).is_some() && s.handoff(upper));
    let fresh = show(&mut s, req, origin(2))?;
    for previous in [lower, upper] {
        for expected in [true, false] {
            assert!(!s.resolve(p, true));
            assert_eq!(
                s.restore_focus(previous, true, true, FocusChoices::default()),
                Restore::Superseded
            );
            assert_eq!(s.released(previous, ReleaseRoute::Exit), expected);
            assert_eq!(
                (s.top(), s.trap(), s.locks()),
                (Some(fresh), Some(fresh), 1)
            );
            assert!(s.accepts(fresh) && s.take_intent(previous).is_none());
        }
    }
    assert!(s.force(fresh) && s.released(fresh, ReleaseRoute::Forced));
    assert_eq!((s.depth(), s.locks(), s.occupied()), (0, 0, 0));
    Ok(())
}
