//! 直接操作的幾何約束、預覽、交付與中止。只從公開入口重播。
use bricks_behavior::{CarouselEngine, snap_slider_value};
use bricks_list_data::{ColumnPin, TableEngine};

/// <summary>MAN-25。相同頁數、可見性與排序不能在每一幀製造新版本。</summary>
#[test]
fn table_observation_does_not_expire_geometry() {
    let mut table = TableEngine::<2, 2>::new(10);
    table
        .register_column(1, true, true, true, ColumnPin::None)
        .unwrap();
    table.set_total_rows(11);
    let previous = table.state_revision();
    for _ in 0..64 {
        table.set_total_rows(11);
        table.set_column_visible(1, true).unwrap();
        table.set_page_index(0);
        table.set_page_size(10).unwrap();
        table.clear_sorts();
        table.set_active_filters(0);
    }
    assert_eq!(table.state_revision(), previous);
    table.next_page();
    let end = table.state_revision();
    table.set_page_index(usize::MAX);
    assert_eq!(table.state_revision(), end);
    table.set_total_rows(2);
    assert_eq!(table.pagination().page_index, 0);
    assert_eq!(table.state_revision(), end + 1);
}

/// <summary>MAN-30、MAN-S。整數軌道上的最後兩個像素各佔一側，99 吸附到 100。</summary>
#[test]
fn final_short_step_uses_the_same_tie_rule() {
    for (raw, want) in (96..=100).zip([98, 98, 98, 100, 100]) {
        assert_eq!(snap_slider_value(0, 100, 7, raw), want, "raw={raw}");
        assert_eq!(snap_slider_value(-100, 0, 7, raw - 100), want - 100);
    }
}

/// <summary>MAN-32。應用或鍵盤已換頁時，舊指標放開不得再多跳一頁。</summary>
#[test]
fn navigation_retires_the_previous_drag() {
    let mut c = CarouselEngine::new(4, true).unwrap();
    c.drag_start();
    c.drag_move(-80);
    c.scroll_to(2);
    assert_eq!(c.drag_end(-1000), 2);
    c.drag_start();
    assert!(c.handle_arrow_key(true));
    assert!(!c.is_dragging());
    assert_eq!(c.drag_end(2000), 3);
}

use bricks_behavior::{
    DropLocation, EdgeGesture, ExternalDrop, IndexChangeSource, PaneGroup, PaneKey, PaneSpec,
    RangeSliderEngine, RangeSwap, RangeThumb, Separator, SeparatorKey, SplitMode,
};
use bricks_list_data::{ColumnDef, ColumnKey, ColumnLayoutEngine, LockedColumn, ResizeMode};
use bricks_tokens::{
    GeometryRevision, SizeLimits,
    SizeValue::{Percent, Pixels},
};

/// <summary>三欄共用限制，最末欄靠右。中欄可鎖定。</summary>
fn columns(locked: bool) -> ColumnLayoutEngine<3> {
    let mut c = ColumnLayoutEngine::new();
    for id in [41, 2, 99] {
        let limits = SizeLimits {
            min: Percent(10),
            max: Some(Percent(50)),
        };
        c.push_column(
            ColumnDef::sized(
                ColumnKey(id),
                100,
                limits,
                300,
                if id == 99 {
                    ColumnPin::Right
                } else {
                    ColumnPin::None
                },
                id != 2 || !locked,
            )
            .unwrap(),
        )
        .unwrap();
    }
    c
}

/// <summary>MAN-25、MAN-P。代理線只改預覽，確認一次才改正式欄寬。跨視窗和過期票拒絕。</summary>
#[test]
fn column_proposals_keep_one_owner() {
    assert_eq!("120".parse(), Ok(Pixels(120)));
    assert_eq!(" 120px ".parse(), Ok(Pixels(120)));
    assert_eq!("50%".parse(), Ok(Percent(50)));
    for bad in ["101%", "-1", "0.5", "9em", "px", "+2", "1 px", "4294967296"] {
        assert!(bad.parse::<bricks_tokens::SizeValue>().is_err());
    }
    assert_eq!(
        SizeLimits {
            min: Percent(10),
            max: Some(Percent(50))
        }
        .resolve(101)
        .unwrap(),
        (11, 50)
    );
    let mut c = columns(false);
    let policy = c.resize_policy(300, 80);
    assert_eq!(policy.mode, ResizeMode::ShiftNeighbour);
    let revision = c.geometry_revision();
    let ticket = c.begin_resize(ColumnKey(41), policy).unwrap();
    assert!(c.begin_resize(ColumnKey(2), policy).is_err());
    for (raw, want) in [(i32::MAX, 120), (20, 120), (12, 112), (i32::MIN, 80)] {
        let p = c.preview_resize(ticket, raw).unwrap();
        assert_eq!((p.width_px, p.min_px, p.max_px), (want, 80, 120));
        assert_eq!(c.geometry_of(0).unwrap().width_px, 100);
    }
    let e = c.propose_resize(ticket).unwrap().unwrap();
    assert_eq!(
        (e.old_px, e.new_px, e.key, e.manipulation),
        (100, 80, ColumnKey(41), ticket.manipulation())
    );
    assert!(c.propose_resize(ticket).is_err());
    assert!(c.preview_resize(ticket, 12).is_err());
    assert_eq!(c.geometry_revision(), revision);
    let mut other = c.clone();
    let fresh = other.begin_resize(ColumnKey(41), policy).unwrap();
    assert!(!other.cancel_resize(ticket));
    assert!(other.resolve_resize(ticket, true).is_err());
    assert!(other.finish_resize(fresh).unwrap().is_none());
    c.resolve_resize(ticket, true).unwrap();
    assert!(c.resolve_resize(ticket, true).is_err());
    assert_eq!(c.geometry_revision(), revision + 1);
    assert_eq!(c.content_width(), 300);
    assert_eq!(c.geometry_of(1).unwrap().width_px, 120);
    let t = c.begin_resize(ColumnKey(41), policy).unwrap();
    c.preview_resize(t, 20).unwrap();
    c.propose_resize(t).unwrap();
    c.resolve_resize(t, false).unwrap();
    assert_eq!(c.geometry_revision(), revision + 1);
    let t = c.begin_resize(ColumnKey(41), policy).unwrap();
    c.set_column_pin(2, ColumnPin::Right).unwrap();
    assert!(c.finish_resize(t).is_err());
}

/// <summary>MAN-26、MAN-Q。反轉鄰接與方向、越過鎖定欄、溢出後僅改本欄。</summary>
#[test]
fn pinned_and_overflowing_columns_choose_the_correct_side() {
    let mut c = columns(true);
    let mut policy = c.resize_policy(300, 20);
    let key = ColumnKey(99);
    assert!(c.begin_resize(key, policy).is_err());
    policy.locked = LockedColumn::Skip;
    policy.mode = ResizeMode::FixedNeighbour;
    assert!(c.begin_resize(key, policy).is_err());
    policy.mode = ResizeMode::ShiftNeighbour;
    let t = c.begin_resize(key, policy).unwrap();
    assert_eq!(c.preview_resize(t, i32::MIN).unwrap().offset_px, -50);
    c.finish_resize(t).unwrap();
    assert_eq!(c.geometry_of(0).unwrap().width_px, 50);
    assert_eq!(c.geometry_of(1).unwrap().width_px, 100);
    assert_eq!(c.geometry_of(2).unwrap().width_px, 150);
    policy = c.resize_policy(299, 1);
    assert_eq!(policy.mode, ResizeMode::GrowTotal);
    let t = c.begin_resize(key, policy).unwrap();
    c.preview_resize(t, i32::MAX).unwrap();
    c.finish_resize(t).unwrap();
    assert_eq!(c.content_width(), 180);
    let mut col = ColumnDef::sized(
        key,
        100,
        SizeLimits {
            min: Pixels(1),
            max: None,
        },
        0,
        ColumnPin::Right,
        true,
    )
    .unwrap();
    assert!(col.resize_hit(true, 8));
    assert!(!col.resize_hit(false, 0));
    assert!(!col.resize_hit(true, 9));
    col.width_px = 12;
    assert!(!col.resize_hit(true, 1));
    let mut wide = ColumnLayoutEngine::<2>::new();
    col.width_px = u32::MAX;
    wide.push_column(col).unwrap();
    col.id += 1;
    wide.push_column(col).unwrap();
    assert_eq!(wide.resize_policy(u32::MAX, 0).mode, ResizeMode::GrowTotal);
    assert_eq!(wide.content_width(), 2 * u64::from(u32::MAX));
}

/// <summary>小空間逐一列出所有可行寬度，對照引擎交集，避免把同一公式再寫一次當作檢查。</summary>
#[test]
fn all_small_column_pairs_match_feasible_widths() {
    for a in 1..=8 {
        for b in 2..=9 {
            let mut c = ColumnLayoutEngine::<2>::new();
            for (id, width) in [(1, a), (2, b)] {
                c.push_column(ColumnDef {
                    id,
                    width_px: width,
                    min_width_px: id,
                    max_width_px: id + 7,
                    pin: ColumnPin::None,
                    resizable: true,
                })
                .unwrap();
            }
            let t = c
                .begin_resize(ColumnKey(1), c.resize_policy(18, 1))
                .unwrap();
            for d in -12..=12 {
                let best = (1..=8i32)
                    .filter(|x| (2..=9).contains(&((a + b) as i32 - x)))
                    .min_by_key(|x| (a as i32 + d - x).abs())
                    .unwrap();
                assert_eq!(c.preview_resize(t, d).unwrap().width_px, best as u32);
            }
        }
    }
}

/// <summary>面板初值合計三百，額外保留十點給把手。</summary>
fn specs() -> [PaneSpec; 3] {
    [9, 40, 2].map(|key| PaneSpec {
        key: PaneKey(key),
        initial_px: 100,
        limits: SizeLimits {
            min: Pixels(50),
            max: Some(Percent(60)),
        },
    })
}
const BARS: [Separator; 2] = [
    Separator {
        key: SeparatorKey(6),
        thickness_px: 3,
    },
    Separator {
        key: SeparatorKey(4),
        thickness_px: 7,
    },
];
/// <summary>讀出鍵序，與當前實際欄序無關。</summary>
fn sizes(p: &PaneGroup<3>) -> [u32; 3] {
    [9, 40, 2].map(|key| p.width(PaneKey(key)).unwrap())
}
/// <summary>以有效版次提供不同的量測幀。</summary>
fn revision(value: u64) -> GeometryRevision {
    GeometryRevision::try_from(value).unwrap()
}

/// <summary>MAN-27。保留第三欄，換模式還原，舊量測及重複鍵不得消耗可用手勢。</summary>
#[test]
fn pane_pairs_ignore_unrelated_keys_and_cancel_on_mode_change() {
    let mut p = PaneGroup::new(revision(1), 310, specs(), &BARS, SplitMode::Immediate).unwrap();
    let t = p.begin(SeparatorKey(6), revision(1)).unwrap();
    p.preview(t, i32::MAX).unwrap();
    assert_eq!(sizes(&p), [150, 50, 100]);
    p.set_mode(SplitMode::Lazy);
    assert!(p.finish(t, true).is_err());
    assert_eq!(sizes(&p), [100; 3]);
    let t = p.begin(SeparatorKey(4), revision(1)).unwrap();
    let line = p.preview(t, i32::MIN).unwrap();
    assert_eq!(
        (line.before_px, line.after_px, line.offset_px),
        (50, 150, -50)
    );
    assert_eq!(sizes(&p), [100; 3]);
    let mut specs = specs();
    specs.swap(0, 2);
    assert!(p.remeasure(revision(1), 310, specs, &BARS).is_err());
    assert!(p.remeasure(revision(2), 310, specs, &[BARS[0]; 2]).is_err());
    assert!(p.remeasure(revision(2), 310, [specs[0]; 3], &BARS).is_err());
    assert!(p.finish(t, true).unwrap());
    p.remeasure(revision(2), 310, specs, &BARS).unwrap();
    assert_eq!(sizes(&p), [100, 50, 150]);
    assert!(p.begin(SeparatorKey(4), revision(1)).is_err());
    let t = p.begin(SeparatorKey(6), revision(2)).unwrap();
    p.preview(t, -17).unwrap();
    p.finish(t, true).unwrap();
    assert_eq!(sizes(&p), [100, 67, 133]);
}

/// <summary>MAN-28、MAN-R。從零到正常容器逐點重測。把手佔位不重複計入，恢復永遠不超過可用寬度。</summary>
#[test]
fn restoring_after_collapse_never_overflows() {
    for available in 0..=351 {
        let mut p = PaneGroup::new(revision(1), 310, specs(), &BARS, SplitMode::Immediate).unwrap();
        p.set_collapsed(PaneKey(9), true).unwrap();
        assert_eq!(sizes(&p)[0], 0);
        assert!(!p.set_collapsed(PaneKey(9), true).unwrap());
        p.remeasure(revision(2), available + 10, specs(), &BARS)
            .unwrap();
        p.set_collapsed(PaneKey(9), false).unwrap();
        let widths = sizes(&p);
        assert_eq!(widths.iter().sum::<u32>(), available);
        if available >= 150 {
            assert!(
                widths
                    .iter()
                    .all(|&x| (50..=available * 6 / 10).contains(&x))
            );
            assert_eq!(widths[0], 100.min(available - 100));
        }
    }
    let mut panes = specs();
    panes[0].limits = SizeLimits {
        min: Pixels(110),
        max: Some(Pixels(105)),
    };
    let mut p = PaneGroup::new(revision(1), 310, panes, &BARS, SplitMode::Immediate).unwrap();
    assert_eq!(sizes(&p), [110, 100, 90]);
    p.set_collapsed(PaneKey(9), true).unwrap();
    p.set_collapsed(PaneKey(40), true).unwrap();
    assert!(p.set_collapsed(PaneKey(2), true).is_err());
}

/// <summary>MAN-29、MAN-T。非規則標記、格點重合、鏡射方向、間距及雙向交換。</summary>
#[test]
fn marked_steps_and_crossings_preserve_the_active_thumb() {
    let mut range = RangeSliderEngine::new(0, 31, 7, 0, 0, 31)
        .unwrap()
        .with_marks(&[3, 7, 9, 10, 21, 29])
        .unwrap();
    assert!(range.with_marks(&[3, 3]).is_err());
    assert!(range.with_marks(&[32]).is_err());
    let grid = [0, 3, 7, 9, 10, 14, 21, 28, 29, 31];
    for (i, x) in grid.iter().copied().enumerate() {
        for d in -12..=12 {
            let mut r = range;
            r.set_thumb(RangeThumb::Start, x);
            r.step_active(d);
            assert_eq!(r.range().0, grid[(i as i32 + d).clamp(0, 9) as usize]);
        }
    }
    assert_eq!(range.snap(8), 9);
    range.set_thumb(RangeThumb::End, 10);
    assert_eq!(range.set_thumb(RangeThumb::Start, 28), (10, 10));
    assert_eq!(range.active_thumb, RangeThumb::Start);
    range.swap = RangeSwap::Allow;
    assert_eq!(range.set_thumb(RangeThumb::Start, 28), (10, 28));
    assert_eq!(range.active_thumb, RangeThumb::End);
    assert_eq!(range.set_thumb(RangeThumb::End, 3), (3, 10));
    assert_eq!(range.active_thumb, RangeThumb::Start);
    let mut gap = RangeSliderEngine::new(0, 100, 10, 15, 0, 60)
        .unwrap()
        .with_marks(&[45, 61])
        .unwrap();
    assert_eq!(gap.limits(RangeThumb::Start), (0, 45));
    assert_eq!(gap.set_thumb(RangeThumb::Start, 100), (45, 60));
}

/// <summary>MAN-S。從圓心偏右處按下不跳動。用兩千點有效軌道重播半點兩側的實數位置。</summary>
#[test]
fn fractional_pointer_does_not_jump_on_grab() {
    use bricks_components::{ScaleEditor, ScaleValue};
    let range = RangeSliderEngine::new(0, 100, 7, 0, 0, 98).unwrap();
    let editor = ScaleEditor::immediate(ScaleValue::Range(range));
    let mut drag = editor.press(1980., 2024.).unwrap();
    for (x, end) in [(1980., 98), (1990., 98), (1991., 100), (1940., 98)] {
        drag.move_to(editor, x, 2024.).unwrap();
        let Some(ScaleValue::Range(r)) = drag.preview(editor) else {
            panic!()
        };
        assert_eq!(r.range(), (0, end));
    }
}

/// <summary>MAN-31。斜拖延後判向，縱向交還捲動，慢拖看距離、快甩看濾波速度。</summary>
#[test]
fn edge_direction_and_velocity_have_strict_thresholds() {
    let mut g = EdgeGesture::new(0);
    assert_eq!(g.sample(3, 0, 1), None);
    assert_eq!(g.sample(4, 4, 2), None);
    assert_eq!(g.sample(4, 5, 3), Some(false));
    assert_eq!(g.sample(300, 6, 4), Some(false));
    assert!(!g.commits(100, 300, 450));
    let mut g = EdgeGesture::new(0);
    g.sample(30, 0, 1000);
    assert!(!g.commits(100, 300, 450));
    g.sample(31, 0, 2000);
    assert!(g.commits(100, 300, 450));
    let mut g = EdgeGesture::new(0);
    g.sample(10, 0, 10);
    assert_eq!(g.velocity(), 600);
    assert!(g.commits(100, 300, 450));
    g.sample(15, 0, 20);
    assert_eq!(g.velocity(), 540);
    g.sample(i32::MIN, 0, 19);
    assert_eq!(g.velocity(), 540);
    g.sample(15, 0, 400);
    assert!(!g.commits(100, 300, 450));
}

/// <summary>MAN-32。極端甩動仍只跨一頁，自動、尺寸與手勢分別交付來源。</summary>
#[test]
fn carousel_reports_actual_changes_once() {
    let mut c = CarouselEngine::new(5, true).unwrap();
    let mut g = EdgeGesture::new(0);
    g.sample(i32::MAX, 0, 1);
    c.drag_start();
    assert_eq!(c.release_gesture(g, 300, 300, 450), 4);
    assert_eq!(c.take_change().unwrap().source, IndexChangeSource::Gesture);
    assert!(c.take_change().is_none());
    c.drag_start();
    assert_eq!(c.resize(3), Ok(2));
    assert_eq!(c.release_gesture(g, 300, 300, 450), 2);
    assert_eq!(c.take_change().unwrap().source, IndexChangeSource::Resize);
    c.autoplay_interval_ms = 10;
    assert!(c.tick_autoplay(10, false));
    assert_eq!(c.take_change().unwrap().source, IndexChangeSource::Auto);
    assert_eq!(c.selected_index(), 0);
    let mut g = EdgeGesture::new(0);
    g.sample(-180, 0, 300);
    g.sample(-100, 0, 310);
    c.drag_start();
    assert_eq!(c.release_gesture(g, 300, 300, 450), 0);
    assert!(c.take_change().is_none());
}

/// <summary>MAN-33、MAN-V。保留原始類型、座標及修飾鍵，跨窗離開與停用都不能把檔案交出去。</summary>
#[test]
fn external_drop_only_delivers_to_the_current_window() {
    let (mut a, mut b) = (ExternalDrop::default(), ExternalDrop::default());
    let p = DropLocation {
        window: (45, 20),
        local: (5, 7),
        shift: true,
        ..Default::default()
    };
    let files = [("text/plain", "TxT"), ("image/svg+xml", "SVG")];
    assert!(!a.drag_over(false, Some(p)));
    assert!(a.drag_over(true, Some(p)));
    a.leave();
    assert!(b.drag_over(true, Some(p)));
    assert!(a.deliver(true, &files, |_, _| panic!()).is_none());
    assert!(b.deliver(false, &files, |_, _| panic!()).is_none());
    assert!(b.deliver(true, &files, |_, _| panic!()).is_none());
    b.drag_over(true, Some(p));
    assert_eq!(
        b.deliver(true, &files, |pos, list| {
            assert_eq!(pos, p);
            list.iter()
                .find(|(mime, _)| mime.starts_with("image/"))
                .copied()
        }),
        Some(Some(("image/svg+xml", "SVG")))
    );
    assert!(b.deliver(true, &files, |_, _| panic!()).is_none());
}

/// <summary>API-52。短末格取較大值，兩個把手從兩個方向越界後，焦點仍留在原把手。</summary>
#[test]
fn uneven_end_step_preserves_both_thumb_identities() {
    let mut range = RangeSliderEngine::new(0, 100, 7, 0, 0, 100).unwrap();
    range.swap = RangeSwap::Forbid;
    for (value, snapped) in [(97, 98), (99, 100)] {
        assert_eq!(range.set_thumb(RangeThumb::End, value), (0, snapped));
        assert_eq!(range.active_thumb, RangeThumb::End);
    }
    assert_eq!(range.set_thumb(RangeThumb::Start, 97), (98, 100));
    assert_eq!(range.set_thumb(RangeThumb::End, 7), (98, 98));
    assert_eq!(range.active_thumb, RangeThumb::End);
    assert_eq!(range.set_thumb(RangeThumb::Start, 99), (98, 98));
    assert_eq!(range.active_thumb, RangeThumb::Start);
}
