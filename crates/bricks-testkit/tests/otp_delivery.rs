//! 只使用固定的示範資料，驗證輸入元件的本機交付規則。
use bricks_components::{
    EditError, OtpLayout, OtpPhase, OtpState,
    behavior::{OtpEngine, OtpPattern},
    tokens::IdAllocator,
};

/// <summary>同一個檢視可連續交付多次，跳號、重送、分歧分支與跨掛載均不可寫回。</summary>
#[test]
fn ordered_burst_and_correction() {
    let mut ids = IdAllocator::new();
    let mut field = OtpState::<5>::new(ids.next_id().unwrap(), OtpPattern::Numeric).unwrap();
    let mut other = OtpState::<5>::new(ids.next_id().unwrap(), OtpPattern::Numeric).unwrap();
    let mut edit = field.editor().unwrap();
    let mut different = field.editor().unwrap();
    assert!(
        edit.edit(|s| {
            s.paste("字-");
        })
        .is_none()
    );
    let first = edit
        .edit(|s| {
            s.input_char('7');
        })
        .unwrap();
    let second = edit
        .edit(|s| {
            s.paste(" 39-20 ");
        })
        .unwrap();
    different.edit(|s| {
        s.input_char('5');
    });
    let fork = different
        .edit(|s| {
            s.input_char('1');
        })
        .unwrap();
    assert_eq!(other.update(first), Err(EditError::ForeignMount));
    assert_eq!(field.update(second), Err(EditError::Stale));
    assert_eq!(field.update(first), Ok(false));
    assert_eq!(field.update(first), Err(EditError::Stale));
    assert_eq!(field.update(fork), Err(EditError::Stale));
    assert_eq!(field.update(second), Ok(true));
    assert_eq!(field.update(second), Err(EditError::Stale));
    assert!(
        edit.edit(|s| {
            s.paste("73920");
        })
        .is_none()
    );
    assert_eq!(
        field.update(
            edit.edit(|s| {
                s.paste("8");
            })
            .unwrap()
        ),
        Ok(true)
    );
    assert_eq!(
        field.update(
            edit.edit(|s| {
                s.move_left();
            })
            .unwrap()
        ),
        Ok(false)
    );
    assert_eq!(field.submit().unwrap().expose(), b"73928");
}

/// <summary>重新發送後，舊輸入、舊計時器及晚到回覆都失效。成功後不得重複接受結果。</summary>
#[test]
fn resend_and_late_delivery() {
    let mut ids = IdAllocator::new();
    let mut field = OtpState::<4>::new(ids.next_id().unwrap(), OtpPattern::Hex).unwrap();
    let old_challenge = field.challenge();
    let mut edit = field.editor().unwrap();
    let fill = edit
        .edit(|s| {
            s.paste("az-2 b3");
        })
        .unwrap();
    assert_eq!(field.update(fill), Ok(true));
    let old = field.submit().unwrap();
    assert_eq!(old.expose(), b"A2B3");
    assert_eq!(field.phase(), OtpPhase::Checking);
    assert!(field.editor().is_none());
    assert_eq!(field.slots().filled_count(), 0);
    let current = field.resend().unwrap();
    let later = edit
        .edit(|s| {
            s.move_left();
        })
        .unwrap();
    assert_eq!(field.update(later), Err(EditError::Stale));
    assert_eq!(field.expire(old_challenge), Err(EditError::Stale));
    let next = field
        .editor()
        .unwrap()
        .edit(|s| {
            s.paste("B3A2");
        })
        .unwrap();
    assert_eq!(field.update(next), Ok(true));
    let active = field.submit().unwrap();
    assert_eq!(
        field.resolve(old.stamp.propose(true)),
        Err(EditError::Stale)
    );
    assert_eq!(field.phase(), OtpPhase::Checking);
    assert_eq!(field.resolve(active.stamp.propose(true)), Ok(()));
    assert_eq!(
        field.resolve(active.stamp.propose(false)),
        Err(EditError::Stale)
    );
    assert_eq!(field.expire(current), Err(EditError::Unchanged));
    assert_eq!(field.phase(), OtpPhase::Accepted);
}

/// <summary>停用、到期與失敗都撤銷舊回覆。重新啟用不恢復已到期狀態或先前的驗證碼。</summary>
#[test]
fn expired_or_disabled_never_resumes_old_work() {
    let mut ids = IdAllocator::new();
    let mut field = OtpState::<4>::new(ids.next_id().unwrap(), OtpPattern::Alphanumeric).unwrap();
    assert_eq!(field.submit().unwrap_err(), EditError::Invalid);
    for mode in 0..3 {
        let ticket = field.resend().unwrap();
        let fill = field
            .editor()
            .unwrap()
            .edit(|s| {
                s.paste("y-1a9");
            })
            .unwrap();
        field.update(fill).unwrap();
        let sent = field.submit().unwrap();
        match mode {
            0 => {
                field.expire(ticket).unwrap();
                field.set_enabled(false).unwrap();
                field.set_enabled(true).unwrap();
                assert_eq!(field.phase(), OtpPhase::Expired);
                assert!(field.editor().is_none());
            }
            1 => {
                field.set_enabled(false).unwrap();
                assert!(field.editor().is_none());
                field.set_enabled(true).unwrap();
                assert!(field.editable());
            }
            _ => {
                field.resolve(sent.stamp.propose(false)).unwrap();
                assert!(field.editable());
            }
        }
        assert_eq!(
            field.resolve(sent.stamp.propose(true)),
            Err(EditError::Stale)
        );
        assert_eq!(field.slots().filled_count(), 0);
    }
}

/// <summary>引擎與送驗訊息的診斷格式不暴露原文或位元組。不能以替換編輯副本繞過模式限制。</summary>
#[test]
fn redacted_debug_and_invariants() {
    let mut ids = IdAllocator::new();
    assert!(OtpState::<0>::new(ids.next_id().unwrap(), OtpPattern::Numeric).is_err());
    assert!(OtpState::<256>::new(ids.next_id().unwrap(), OtpPattern::Numeric).is_err());
    let mut field = OtpState::<5>::new(ids.next_id().unwrap(), OtpPattern::Numeric).unwrap();
    let mut editor = field.editor().unwrap();
    assert!(
        editor
            .edit(|s| {
                s.pattern = OtpPattern::Hex;
                s.paste("F");
                s.pattern = OtpPattern::Numeric;
            })
            .is_none()
    );
    assert!(
        editor
            .edit(|s| {
                *s = OtpEngine::new(1, OtpPattern::Numeric).unwrap();
            })
            .is_none()
    );
    let fill = editor
        .edit(|s| {
            s.paste("73920");
        })
        .unwrap();
    field.update(fill).unwrap();
    let before = format!("{field:?} {:?} {editor:?} {fill:?}", field.slots());
    let debug = format!("{before} {:?}", field.submit().unwrap());
    assert!(!debug.contains("73920") && !debug.contains("55, 51, 57"));
}

/// <summary>確認標準五格尺寸、折行、間隙及最後一行空白的指標座標。</summary>
#[test]
fn wrapping_uses_the_same_hit_boxes() {
    let large = OtpLayout::new(5, 320.);
    assert_eq!(large.size(), (238., 52.));
    assert_eq!(large.cell(1), Some((51., 3., 40., 46.)));
    assert_eq!(large.hit(47., 20.), None);
    assert_eq!(large.hit(71., 26.), Some(1));
    assert_eq!(large.cell(5), None);
    let small = OtpLayout::new(5, 116.);
    assert_eq!(small.size().1, 106.);
    assert_eq!(small.hit(12., 68.), Some(3));
    assert_eq!(small.hit(103., 68.), None);
    for width in 0..320 {
        assert!(OtpLayout::new(8, width as f32).size().0 <= width as f32 + 0.001);
    }
}
