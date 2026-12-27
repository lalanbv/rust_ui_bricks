//! 在沒有宿主的工程也能驗證草稿、失焦和過期交付。所有資料都是合成字串。
use bricks_components::{Control, EditError, PasswordSpec, PasswordText, TextareaSpec};
use bricks_tokens::{BricksError, IdAllocator};

/// <summary>多行草稿保留換行及擴展平面字元。超限與無效掛載都不能改寫正式值。</summary>
#[test]
fn entire_draft_must_be_valid() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut area = TextareaSpec {
        mount: ids.next_id()?,
        field: ids.next_id()?,
        label: "備註",
        rows: 3,
        value: "原文",
        max_chars: Some(3),
        disabled: false,
    };
    let mut state = Control::new(area.mount, area.value)?;
    let stamp = state.stamp();
    for invalid in ["原文", "甲\n𠮷乙", "甲\0"] {
        assert!(!area.accepts_text(invalid));
    }
    assert_eq!(
        state.commit(stamp.propose("甲\n𠮷乙"), |s| area.accepts_text(s)),
        Err(EditError::Invalid)
    );
    assert_eq!(state.value(), &"原文");
    assert_eq!(
        state.commit(stamp.propose("甲\n𠮷"), |s| area.accepts_text(s)),
        Ok(())
    );
    assert_eq!(
        state.commit(stamp.propose("重播"), |_| true),
        Err(EditError::Stale)
    );
    area.rows = 0;
    assert!(!area.editable());
    area.rows = 1;
    area.disabled = true;
    assert!(!area.accepts_text("改"));
    Ok(())
}

/// <summary>顯示狀態不進入後續的焦點週期，規格、草稿及提交訊息的診斷字串都遮蔽原文。</summary>
#[test]
fn password_visibility_and_diagnostics_are_independent() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let text = "合成測例-2a";
    let mut input = PasswordSpec {
        mount: ids.next_id()?,
        field: ids.next_id()?,
        label: "密碼",
        value: text,
        revealed: true,
        disabled: false,
    };
    let mut draft = PasswordText::new(text.to_owned());
    draft.expose_mut().push(' ');
    assert!(input.accepts_text(draft.expose()));
    assert!(!input.accepts_text(text));
    for invalid in ["換\r行", "換\n行", "空\0字元"] {
        assert!(!input.accepts_text(invalid));
    }
    let state = Control::new(input.mount, PasswordText::new(String::new()))?;
    let proposal = state.stamp().propose(draft.clone());
    let log = format!("{input:?} {draft:?} {state:?} {proposal:?}");
    assert!(!log.contains(text));
    input.protect(true);
    assert!(input.revealed);
    input.protect(false);
    input.protect(true);
    assert!(!input.revealed);
    input.revealed = true;
    input.disabled = true;
    input.protect(true);
    assert!(!input.revealed && !input.accepts_text("修改"));
    input.disabled = false;
    input.label = " ";
    assert!(!input.editable());
    Ok(())
}
