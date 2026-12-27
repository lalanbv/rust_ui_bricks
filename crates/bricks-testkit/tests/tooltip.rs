//! 提示在對話框上方時，鍵盤的退出目標和焦點擁有者不同。定位以全範圍整數為輸入。
use bricks_behavior::*;
use bricks_tokens::{BricksError, GeometryRevision, InputId, MountId, OverlayId};

/// <summary>同一視窗內有鎖的模態與不取焦點的提示。</summary>
fn layer(number: u64, tip: bool) -> Result<OpenOverlayRequest, BricksError> {
    Ok(OpenOverlayRequest {
        overlay_id: OverlayId::try_from(number)?,
        kind: if tip {
            OverlayKind::Tooltip
        } else {
            OverlayKind::Dialog
        },
        source_scope: None,
        trigger_mount: Some(MountId::try_from(number)?),
        modality: if tip {
            Modality::NonModal
        } else {
            Modality::Modal
        },
        focus_scope: if tip {
            FocusScope::None
        } else {
            FocusScope::Trap
        },
        dismiss: DismissPolicy {
            escape: true,
            outside_pointer: false,
            interceptable: false,
        },
        scroll: if tip {
            ScrollPolicy::Reposition
        } else {
            ScrollPolicy::BlockBackground
        },
        layer: if tip {
            LayerClass::Tooltip
        } else {
            LayerClass::Dialog
        },
        opening_input: None,
        geometry_revision: GeometryRevision::try_from(1)?,
    })
}

/// <summary>OVL-04。提示可以在最上方顯示，但不得取代原先的焦點限制。</summary>
#[test]
fn tooltip_does_not_own_modal_focus() -> Result<(), BricksError> {
    let mut stack = OverlayArbiter::<2>::new();
    let dlg = stack.open(layer(1, false)?)?;
    let tip = stack.open(layer(2, true)?)?;
    assert_eq!(stack.top().map(|r| r.ticket), Some(tip));
    assert_eq!(
        stack.topmost_focus_scope().map(|f| (f.0, f.1)),
        Some((dlg, FocusScope::Trap))
    );
    assert_eq!(stack.scroll_lock_count(), 1);
    Ok(())
}

/// <summary>OVL-08。下層先收到、組字期間或同一次退出鍵在事件傳遞中重播，都不能關閉父層。</summary>
#[test]
fn escape_only_dismisses_top_once() -> Result<(), BricksError> {
    let mut stack = OverlayArbiter::<2>::new();
    let dlg = stack.open(layer(1, false)?)?;
    let tip = stack.open(layer(2, true)?)?;
    let rev = GeometryRevision::try_from(1)?;
    let key = Some(InputId::try_from(3)?);
    assert!(!stack.request_dismiss(dlg, DismissReason::Escape, key, None, rev, false)?);
    assert!(!stack.request_dismiss(tip, DismissReason::Escape, key, None, rev, true)?);
    assert!(stack.request_dismiss(tip, DismissReason::Escape, key, None, rev, false)?);
    assert!(!stack.request_dismiss(dlg, DismissReason::Escape, key, None, rev, false)?);
    assert_eq!((stack.len(), stack.scroll_lock_count()), (1, 1));
    assert!(stack.request_dismiss(
        dlg,
        DismissReason::Escape,
        Some(InputId::try_from(4)?),
        None,
        rev,
        false
    )?);
    assert_eq!((stack.len(), stack.scroll_lock_count()), (0, 0));
    Ok(())
}

/// <summary>窄視窗預設向下置中，頂部、底部和視口外候選皆會走同一定位介面。</summary>
fn geometry() -> Result<FloatingMiddlewareInput, BricksError> {
    Ok(FloatingMiddlewareInput {
        geometry_revision: GeometryRevision::try_from(1)?,
        viewport: Rect {
            x: 0,
            y: 0,
            width: 340,
            height: 400,
        },
        anchor: Rect {
            x: 110,
            y: 100,
            width: 80,
            height: 24,
        },
        content_width: 160,
        content_height: 40,
        main_axis_offset: 6,
        cross_axis_offset: 0,
        viewport_padding: 4,
        arrow_size: 8,
        arrow_padding: 4,
        preferred: Placement::BottomCenter,
        enable_flip: true,
        enable_shift: true,
    })
}

/// <summary>極端座標和偏移不得溢位，輸出可用尺寸也不能大於安全範圍。</summary>
#[test]
fn extreme_positions_do_not_overflow() -> Result<(), BricksError> {
    let mut g = geometry()?;
    let limits = [i32::MIN, -1, 0, 1, i32::MAX];
    for x in limits {
        for y in limits {
            for offset in limits {
                g.anchor.x = x;
                g.anchor.y = y;
                g.cross_axis_offset = offset;
                g.main_axis_offset = offset;
                g.arrow_size = x;
                g.arrow_padding = y;
                for preferred in Placement::ALL_TWELVE {
                    g.preferred = preferred;
                    let plan = compute_floating_position(g);
                    assert!((0..=332).contains(&plan.available_width));
                    assert!((0..=392).contains(&plan.available_height));
                    assert!(plan.rect.x >= 4 && plan.rect.right() <= 336);
                    assert!(plan.rect.y >= 4 && plan.rect.bottom() <= 396);
                    let span = match plan.placement.side() {
                        FloatingSide::Top | FloatingSide::Bottom => plan.rect.width,
                        _ => plan.rect.height,
                    };
                    assert!(
                        (0..=span.saturating_sub(x.max(0)).max(0)).contains(&plan.arrow.offset_px)
                    );
                }
            }
        }
    }
    Ok(())
}

/// <summary>退化或完全裁切的視口與錨點不能產生可見提示。</summary>
#[test]
fn empty_boxes_are_hidden() -> Result<(), BricksError> {
    let mut g = geometry()?;
    g.anchor.height = 0;
    assert!(compute_floating_position(g).hide.reference_hidden);
    g = geometry()?;
    g.content_width = 0;
    assert!(compute_floating_position(g).hide.escaped);
    g = geometry()?;
    g.viewport_padding = i32::MAX;
    let plan = compute_floating_position(g);
    assert!(plan.hide.escaped && plan.available_width == 0 && plan.available_height == 0);
    Ok(())
}

/// <summary>OVL-08。延遲批准後按鍵仍由原層持有，晚到的同號和更舊的按鍵都不能影響父層。</summary>
#[test]
fn pending_escape_cannot_be_replayed_after_approval() -> Result<(), BricksError> {
    let mut stack = OverlayArbiter::<2>::new();
    let dlg = stack.open(layer(1, false)?)?;
    let mut req = layer(2, false)?;
    req.dismiss.interceptable = true;
    let child = stack.open(req)?;
    let rev = GeometryRevision::try_from(1)?;
    let key = Some(InputId::try_from(3)?);
    assert!(!stack.request_dismiss(child, DismissReason::Escape, key, None, rev, false)?);
    let ticket = stack
        .top()
        .ok_or_else(|| BricksError::invalid("test.pending"))?
        .dismiss_generation;
    assert!(stack.resolve_pending_dismiss_checked(child, ticket, true));
    assert!(!stack.request_dismiss(dlg, DismissReason::Escape, key, None, rev, false)?);
    assert!(!stack.request_dismiss(
        dlg,
        DismissReason::Escape,
        Some(InputId::try_from(2)?),
        None,
        rev,
        false
    )?);
    assert!(stack.request_dismiss(
        dlg,
        DismissReason::Escape,
        Some(InputId::try_from(4)?),
        None,
        rev,
        false
    )?);
    Ok(())
}

use bricks_components::{TooltipInput, TooltipPlan, TooltipSpec, TooltipState};

/// <summary>在複製按鈕上方有足夠空間的測試視口。</summary>
fn trigger() -> Result<TooltipInput, BricksError> {
    let g = geometry()?;
    Ok(TooltipInput {
        revision: g.geometry_revision,
        anchor: g.anchor,
        viewport: g.viewport,
        size: (160, 40),
        focused: true,
        hovered: false,
        pointer: None,
        inline_only: false,
    })
}

/// <summary>提示保留指標移入內容的閱讀時間，退出直到焦點及指標都離開才重設。</summary>
#[test]
fn tooltip_suppression_and_pointer_transfer() -> Result<(), BricksError> {
    let mut state = TooltipState::default();
    let spec = TooltipSpec::plain("0");
    let mut input = trigger()?;
    assert_eq!(
        state.update(TooltipSpec::plain(" \t　"), input),
        TooltipPlan::Hidden
    );
    assert_eq!(
        state.update(
            TooltipSpec {
                text: "動作",
                kind: OverlayKind::Menu
            },
            input
        ),
        TooltipPlan::Hidden
    );
    let shown = TooltipPlan::Floating(Rect {
        x: 70,
        y: 60,
        width: 160,
        height: 40,
    });
    assert_eq!(state.update(spec, input), shown);
    input.focused = false;
    input.pointer = Some((74, 99));
    assert_eq!(state.update(spec, input), shown);
    input.pointer = Some((74, 100));
    assert_eq!(state.update(spec, input), TooltipPlan::Hidden);
    input.pointer = Some((74, 99));
    assert_eq!(state.update(spec, input), TooltipPlan::Hidden);
    input.hovered = true;
    assert_eq!(state.update(spec, input), shown);
    assert!(!state.dismiss(true));
    assert!(state.dismiss(false));
    assert!(!state.dismiss(false));
    input.focused = true;
    assert_eq!(state.update(spec, input), TooltipPlan::Hidden);
    input.hovered = false;
    assert_eq!(state.update(spec, input), TooltipPlan::Hidden);
    input.focused = false;
    assert_eq!(state.update(spec, input), TooltipPlan::Hidden);
    input.focused = true;
    assert_eq!(state.update(spec, input), shown);
    Ok(())
}

/// <summary>重排應翻面，過窄、無法避開來源或觸控情境交出完整行內文字，不關閉上層頁面。</summary>
#[test]
fn tooltip_reposition_and_inline_fallback() -> Result<(), BricksError> {
    let mut state = TooltipState::default();
    let spec = TooltipSpec::plain("複製編號");
    let mut input = trigger()?;
    input.anchor.y = 0;
    assert_eq!(
        state.update(spec, input),
        TooltipPlan::Floating(Rect {
            x: 70,
            y: 24,
            width: 160,
            height: 40
        })
    );
    input.anchor.y = -25;
    assert_eq!(state.update(spec, input), TooltipPlan::Hidden);
    input = trigger()?;
    input.size = (341, 401);
    assert_eq!(state.update(spec, input), TooltipPlan::Inline);
    input.size = (340, 400);
    assert_eq!(state.update(spec, input), TooltipPlan::Inline);
    input.inline_only = true;
    input.focused = false;
    assert_eq!(state.update(spec, input), TooltipPlan::Inline);
    assert!(!state.dismiss(false));
    Ok(())
}

use bricks_adapters::tooltip::{TooltipHandle, TooltipMetrics};

/// <summary>延後繪製重新量測相同位置也要換票，舊畫面不能證明新畫面已經繪製。</summary>
#[test]
fn paint_receipts_stay_with_the_measured_frame() -> Result<(), BricksError> {
    let h = TooltipHandle::default();
    let spec = TooltipSpec::plain("說明");
    let mut m = TooltipMetrics {
        anchor: [5.75, 55.5, 55., 19.],
        viewport: [0.5, 0.5, 260., 200.],
        size: [120.25, 25.5],
        pointer: Some([6., 56.]),
        focused: false,
        inline_only: false,
    };
    let shown = h.project(spec, m);
    assert_eq!(
        shown,
        TooltipPlan::Floating(Rect {
            x: 1,
            y: 29,
            width: 121,
            height: 26
        })
    );
    let take = || {
        h.pending()
            .ok_or_else(|| BricksError::invalid("test.receipt"))
    };
    let old = take()?;
    assert_eq!(h.project(spec, m), shown);
    assert!(old.rect().is_none() && !old.complete() && !h.painted());
    let current = take()?;
    assert!(current.complete() && !current.complete() && h.painted());
    m.pointer = Some([6., 40.]);
    assert_eq!(h.project(spec, m), shown);
    let painting = take()?;
    assert!(!h.dismiss(true) && h.dismiss(false) && !painting.complete() && !h.painted());
    assert_eq!(h.project(spec, m), TooltipPlan::Hidden);
    m.focused = true;
    h.project(spec, m);
    let other = TooltipHandle::default();
    other.project(spec, m);
    assert!(take()?.complete() && !other.painted());
    Ok(())
}

/// <summary>非有限座標、零寬來源及視口之外的指標都不得偽造懸停。</summary>
#[test]
fn malformed_or_clipped_metrics_cannot_create_hover() {
    let h = TooltipHandle::default();
    let hint = TooltipSpec::plain("說明");
    let m = TooltipMetrics {
        anchor: [-25., 70., 50., 20.],
        viewport: [0., 0., 300., 200.],
        size: [90., 24.],
        pointer: Some([-10., 80.]),
        focused: false,
        inline_only: false,
    };
    for invalid in [
        m,
        TooltipMetrics {
            pointer: Some([f32::NAN, 80.]),
            ..m
        },
        TooltipMetrics {
            anchor: [1.2, 70., 0., 20.],
            focused: true,
            ..m
        },
        TooltipMetrics {
            size: [f32::INFINITY, 15.],
            focused: true,
            ..m
        },
    ] {
        assert_eq!(h.project(hint, invalid), TooltipPlan::Hidden);
        assert!(h.pending().is_none() && !h.dismiss(false));
    }
}

/// <summary>跨視窗、跨版次、同位置重畫及重開的舊票都不得證明新畫面。</summary>
#[test]
fn layout_receipts_require_the_current_mount_and_paint() -> Result<(), BricksError> {
    use bricks_adapters::tooltip::TooltipLayout;
    let mut layout = TooltipLayout::default();
    let mut other = TooltipLayout::default();
    let anchor = Rect {
        x: 50,
        y: 50,
        width: 20,
        height: 20,
    };
    let viewport = Rect {
        x: 0,
        y: 0,
        width: 200,
        height: 180,
    };
    let observe = |l: &mut TooltipLayout| -> Result<_, BricksError> {
        assert_eq!(
            l.measure(anchor, viewport, [60, 25])?,
            Some(Rect {
                x: 30,
                y: 25,
                width: 60,
                height: 25
            })
        );
        assert!(l.confirmed().is_none());
        l.pending()
            .ok_or_else(|| BricksError::invalid("test.no_ticket"))
    };
    let actual = Rect {
        x: 30,
        y: 25,
        width: 60,
        height: 25,
    };
    let old = observe(&mut layout)?;
    let foreign = observe(&mut other)?;
    let fresh = observe(&mut layout)?;
    assert!(!layout.acknowledge(old, actual));
    assert!(!layout.acknowledge(foreign, actual));
    assert!(layout.acknowledge(fresh, actual));
    assert!(!layout.acknowledge(fresh, actual));
    assert_eq!(layout.confirmed(), Some(actual));
    let late = observe(&mut layout)?;
    layout.close();
    let reopened = observe(&mut layout)?;
    assert!(!layout.acknowledge(late, actual));
    assert!(layout.acknowledge(reopened, actual));
    let changed = observe(&mut layout)?;
    assert!(
        layout
            .measure(Rect { y: 60, ..anchor }, viewport, [60, 25])?
            .is_some()
    );
    assert!(!layout.acknowledge(changed, actual));
    assert!(layout.confirmed().is_none());
    Ok(())
}

/// <summary>錯位第一次和已確認後都要撤回浮層。回退時讓出退出鍵，保留原文直到來源移動。</summary>
#[test]
fn displaced_panels_fall_back_until_geometry_changes() -> Result<(), BricksError> {
    let spec = TooltipSpec::plain("複製編號");
    let m = TooltipMetrics {
        anchor: [50., 50., 20., 20.],
        viewport: [0., 0., 200., 180.],
        size: [60., 25.],
        pointer: None,
        focused: true,
        inline_only: false,
    };
    let actual = Rect {
        x: 30,
        y: 25,
        width: 60,
        height: 25,
    };
    for confirmed_before in [false, true] {
        let h = TooltipHandle::default();
        let take = || {
            h.pending()
                .ok_or_else(|| BricksError::invalid("test.receipt"))
        };
        assert_eq!(h.project(spec, m), TooltipPlan::Floating(actual));
        if confirmed_before {
            assert!(take()?.acknowledge(actual));
            assert_eq!(h.confirmed(), Some(actual));
            h.project(spec, m);
        }
        let pending = take()?;
        assert!(h.confirmed().is_none());
        assert!(!pending.acknowledge(Rect { x: 31, ..actual }));
        assert!(!pending.acknowledge(actual));
        assert_eq!(h.plan(), TooltipPlan::Inline);
        assert_eq!(h.project(spec, m), TooltipPlan::Inline);
        assert!(!h.dismiss(false) && h.pending().is_none() && !h.painted());
        let moved = TooltipMetrics {
            anchor: [50., 60., 20., 20.],
            ..m
        };
        h.project(spec, moved);
        assert!(take()?.acknowledge(Rect { y: 35, ..actual }));
        assert!(h.dismiss(false) && h.confirmed().is_none());
        assert_eq!(h.project(spec, moved), TooltipPlan::Hidden);
        assert_eq!(
            h.project(
                spec,
                TooltipMetrics {
                    focused: false,
                    ..moved
                }
            ),
            TooltipPlan::Hidden
        );
        h.project(spec, moved);
        assert!(take()?.complete() && h.confirmed().is_none());
    }
    Ok(())
}
