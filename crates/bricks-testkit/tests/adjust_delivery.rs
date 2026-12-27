//! 分段控制器和人數步進器的輸入順序、版次、窄欄與持續按壓。
use bricks_components::{
    AdjustAction as A, AdjustHold, EditError, NumberState, NumberStepperSpec, SegmentState,
    SegmentedControlSpec,
};
use bricks_tokens::{BrandPreset, IdAllocator, MountId, ThemeMode, palette::SemanticPalette};

/// <summary>每份測例使用自己的掛載域。</summary>
fn mount() -> MountId {
    IdAllocator::new().next_id().unwrap()
}
/// <summary>使用同名標籤驗證操作目標由索引決定。</summary>
fn segments() -> SegmentState<'static> {
    SegmentState::new(
        SegmentedControlSpec {
            mount: mount(),
            labels: &["甲", "乙", "甲"],
            selected_index: 0,
            full_width: true,
        },
        &[false, true, false],
    )
    .unwrap()
}
/// <summary>使用能跨越零的數值範圍。</summary>
fn number() -> NumberState<'static> {
    NumberState::new(NumberStepperSpec {
        mount: mount(),
        label: "旅客",
        min: -4,
        max: 4,
        step: 2,
        value: 0,
        disabled: false,
    })
    .unwrap()
}
/// <summary>鍵盤順序、跳過停用項、首尾、鏡射及同一輪多次提交。</summary>
#[test]
fn skip_and_mirror() {
    let mut s = segments();
    let mut e = s.editor("模式");
    assert!(e.act(A::Select(1)).is_none());
    assert!(e.act(A::Select(usize::MAX)).is_none());
    let a = e.act(A::Right).unwrap();
    assert_eq!(e.value(), 2);
    let b = e.act(A::Next).unwrap();
    assert_eq!(s.update(b), Err(EditError::Stale));
    s.update(a).unwrap();
    s.update(b).unwrap();
    assert_eq!(s.selected(), 0);
    assert_eq!(s.update(a), Err(EditError::Stale));
    s.reset(
        SegmentedControlSpec {
            labels: &["甲", "乙", "丙"],
            ..s.spec()
        },
        &[],
    )
    .unwrap();
    s.set_rtl(true).unwrap();
    let mut e = s.editor("模式");
    e.act(A::Right).unwrap();
    assert_eq!(e.value(), 2);
    assert_eq!(e.selection(), Some("丙"));
    e.act(A::First).unwrap();
    assert_eq!(e.value(), 0);
    e.act(A::Last).unwrap();
    assert_eq!(e.value(), 2);
}
/// <summary>與原先相同的索引也可能已指向別的業務資料，須由回填撤銷。</summary>
#[test]
fn reject_reordered_and_invalid() {
    let mut s = segments();
    let c = s.editor("模式").act(A::Last).unwrap();
    for bad in [&[true, false, false][..], &[false][..]] {
        assert_eq!(s.reset(s.spec(), bad), Err(EditError::Invalid));
    }
    assert_eq!(
        s.reset(
            SegmentedControlSpec {
                labels: &["  "],
                ..s.spec()
            },
            &[]
        ),
        Err(EditError::Invalid)
    );
    s.reset(
        SegmentedControlSpec {
            labels: &["丙", "乙", "甲"],
            ..s.spec()
        },
        &[],
    )
    .unwrap();
    assert_eq!(s.update(c), Err(EditError::Stale));
    assert_eq!(s.selected(), 0);
    s.set_enabled(false).unwrap();
    assert_eq!(s.update(c), Err(EditError::Disabled));
    assert!(s.editor("名稱").hit(240, (45., 20.)).is_none());
    s.set_enabled(true).unwrap();
    assert_eq!(s.update(c), Err(EditError::Stale));
}
/// <summary>跨過窄欄臨界點後，每一塊的中心都應命中同一個標籤，停用項保持無效。</summary>
#[test]
fn all_dimensions_match() {
    let mut s = segments();
    for rtl in [false, true] {
        s.set_rtl(rtl).unwrap();
        let e = s.editor("模式");
        for width in [96, 142, 195, 196, 197, 232, 511, 1024] {
            let (w, h) = e.dimensions(width);
            assert_eq!(h, if width < 196 { 112 } else { 40 });
            let mut i = 0;
            e.tiles(
                w,
                &SemanticPalette::preset(BrandPreset::Frost, ThemeMode::Light),
                true,
                None,
                |t| {
                    if !t.text.is_empty() {
                        let (x, y, b, d) = t.bounds;
                        assert!(x >= 0 && y >= 0 && x + b <= w && y + d <= h);
                        assert_eq!(
                            e.hit(w, ((x + b / 2) as f32, (y + d / 2) as f32)),
                            (i != 1).then_some(A::Select(i))
                        );
                        assert_eq!(t.ring.is_some(), i == 0);
                        i += 1;
                    }
                },
            );
            assert_eq!(i, 3);
            assert_eq!(e.hit(w, (f32::NAN, 15.)), None);
        }
    }
}
/// <summary>跨符號邊界、觸達極值且不能再加一。錯誤範圍不會破壞原先版本。</summary>
#[test]
fn max_stride_and_edges() {
    let mut n = number();
    let c = n.editor().act(A::Next).unwrap();
    assert_eq!(
        n.reset(NumberStepperSpec { max: 3, ..n.spec() }),
        Err(EditError::Invalid)
    );
    n.update(c).unwrap();
    assert_eq!(n.value(), 2);
    n.reset(NumberStepperSpec {
        min: i32::MIN,
        max: i32::MAX,
        step: 1,
        value: i32::MAX,
        ..n.spec()
    })
    .unwrap();
    let mut e = n.editor();
    assert!(e.act(A::Next).is_none());
    n.update(e.act(A::First).unwrap()).unwrap();
    assert!(e.act(A::Previous).is_none());
    assert_eq!(n.value(), i32::MIN);
    let mut value = String::new();
    e.tiles(
        320,
        &SemanticPalette::preset(BrandPreset::Plum, ThemeMode::Dark),
        true,
        None,
        |t| {
            if t.ring.is_some() {
                value.push_str(t.text);
            }
        },
    );
    assert_eq!(value, "-2147483648");
    n.reset(NumberStepperSpec {
        min: -i32::MAX,
        max: i32::MAX,
        value: 0,
        step: i32::MAX,
        ..n.spec()
    })
    .unwrap();
    n.set_rtl(true).unwrap();
    n.update(n.editor().act(A::Left).unwrap()).unwrap();
    assert_eq!(n.value(), i32::MAX);
    assert_eq!(n.editor().hit(260, (10., 17.)), None);
}
/// <summary>同值改版、切換控制項、改變步距與停用都不允許舊命令生效。</summary>
#[test]
fn stale_reentrant_and_foreign() {
    let mut n = number();
    let a = n.editor().act(A::Next).unwrap();
    let mut ids = IdAllocator::new();
    ids.next_id::<MountId>().unwrap();
    let mut other = NumberState::new(NumberStepperSpec {
        mount: ids.next_id().unwrap(),
        ..n.spec()
    })
    .unwrap();
    assert_eq!(other.update(a), Err(EditError::ForeignMount));
    assert_eq!(segments().update(a), Err(EditError::Invalid));
    n.reset(NumberStepperSpec { max: 2, ..n.spec() }).unwrap();
    assert_eq!(n.update(a), Err(EditError::Stale));
    let mut e = n.editor();
    let inc = e.act(A::Next).unwrap();
    let dec = e.act(A::Previous).unwrap();
    n.update(inc).unwrap();
    n.set_enabled(false).unwrap();
    n.set_enabled(true).unwrap();
    assert_eq!(n.update(dec), Err(EditError::Stale));
}
/// <summary>長按在一輪卡頓後不能補發大量加一，達端點後不再喚醒，放開不再多算一次。</summary>
#[test]
fn hold_stops_at_bound() {
    let mut n = number();
    let mut e = n.editor();
    let mut hold = AdjustHold::new(&e, A::Next, 100).unwrap();
    let hit = Some(A::Next);
    assert!(hold.tick(&mut e, hit, 519).is_none());
    let first = hold.tick(&mut e, hit, 10000).unwrap();
    assert_eq!(hold.wait(&e, 10000), Some(85));
    assert!(hold.tick(&mut n.editor(), hit, 12000).is_none());
    n.update(first).unwrap();
    assert_eq!(n.value(), 2);
    n.update(hold.tick(&mut n.editor(), hit, 10085).unwrap())
        .unwrap();
    assert_eq!(n.value(), 4);
    assert!(hold.wait(&n.editor(), 10170).is_none());
    assert!(hold.release(&mut n.editor(), hit).is_none());
}
/// <summary>重繪不打斷按壓，回填、移出及切換目標會阻斷短按或連發。</summary>
#[test]
fn press_is_bound_to_target() {
    let mut n = number();
    let hit = Some(A::Next);
    let h = AdjustHold::new(&n.editor(), A::Next, 0).unwrap();
    assert!(h.release(&mut n.editor(), Some(A::Previous)).is_none());
    assert!(h.release(&mut n.editor(), None).is_none());
    n.update(h.release(&mut n.editor(), hit).unwrap()).unwrap();
    let mut h = AdjustHold::new(&n.editor(), A::Previous, 0).unwrap();
    n.update(h.tick(&mut n.editor(), Some(A::Previous), 421).unwrap())
        .unwrap();
    n.reset(n.spec()).unwrap();
    assert!(h.tick(&mut n.editor(), Some(A::Previous), 600).is_none());
    assert!(h.release(&mut n.editor(), Some(A::Previous)).is_none());
}

/// <summary>窄欄不得遺失長標籤，換行後各行仍命中原選項，標題不可覆蓋數字。</summary>
#[test]
fn narrow_labels_remain_readable() {
    let title = "臺北車站東側接駁區域與行李寄放";
    let labels = ["甲", title, "乙"];
    let s = SegmentState::from_labels(mount(), &labels, 1).unwrap();
    let e = s.editor("模式");
    let pal = SemanticPalette::preset(BrandPreset::Frost, ThemeMode::Light);
    let mut text = String::new();
    let mut rings = 0;
    let (w, h) = e.dimensions(96);
    assert!(h > 112);
    e.tiles(w, &pal, true, None, |t| {
        if t.ring.is_some() {
            rings += 1;
        }
        let (x, y, b, d) = t.bounds;
        assert!(y + d <= h);
        if !t.text.is_empty()
            && e.hit(w, ((x + b / 2) as f32, (y + d / 2) as f32)) == Some(A::Select(1))
        {
            text.push_str(t.text);
        }
    });
    assert_eq!(text, title);
    assert_eq!(rings, 1);
    let mut n = NumberState::from_range(mount(), title, 1, 1..=6, 1).unwrap();
    for rtl in [false, true] {
        n.set_rtl(rtl).unwrap();
        text.clear();
        let (w, h) = n.editor().dimensions(115);
        n.editor().tiles(w, &pal, false, None, |t| {
            if t.align != core::fmt::Alignment::Center {
                text.push_str(t.text);
                assert!(t.bounds.1 + t.bounds.3 <= h - 33);
                assert_eq!(t.align == core::fmt::Alignment::Right, rtl);
            }
        });
        assert_eq!(text, title);
    }
}
