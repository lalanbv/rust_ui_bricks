//! 同名候選、重排和外部回覆都以當時的資料鍵和版次為準。
use bricks_components::{
    ComboboxAction as Action, ComboboxState, EditError,
    behavior::{ComboboxDecision, ComboboxEngine, ComboboxOption},
    tokens::{BricksError, IdAllocator},
};

const STOPS: [ComboboxOption<'static>; 3] = [
    ComboboxOption {
        id: 10,
        label: "北站",
        secondary: "河東",
        enabled: true,
    },
    ComboboxOption {
        id: 11,
        label: "北站",
        secondary: "山城",
        enabled: false,
    },
    ComboboxOption {
        id: 21,
        label: "北站",
        secondary: "港區 Port",
        enabled: true,
    },
];

/// <summary>資料重排不能把鍵盤活動項移交給同位置的另一個站點，重複鍵不能確認。</summary>
#[test]
fn stable_key_is_required_at_confirmation() {
    let mut model = ComboboxEngine::new(30);
    model.on_edit();
    model.move_active(&STOPS, true);
    let changed = [STOPS[2], STOPS[1], STOPS[0]];
    assert_eq!(
        model.confirm_active(&changed),
        ComboboxDecision::BlockedDisabledOrEmpty
    );
    assert_eq!(model.active_key(), None);
    assert_eq!(model.confirmed_id(), 30);
    assert_eq!(
        model.select_index(&[STOPS[2]; 2], 0),
        ComboboxDecision::BlockedDisabledOrEmpty
    );
    model.move_active(&changed, true);
    assert_eq!(model.active_key(), Some(21));
    assert_eq!(
        model.move_active(&STOPS, false),
        ComboboxDecision::MovedActive(0)
    );
    assert_eq!(model.active_key(), Some(10));
}

/// <summary>篩選、鍵盤及點擊走同一條規則，停用、隱藏及重播候選都不得提交。</summary>
#[test]
fn local_filter_and_stale_row() -> Result<(), BricksError> {
    let mut field = ComboboxState::new(IdAllocator::new().next_id()?, 10)?;
    let edit = field.stamp().propose(Action::Input("北"));
    field.update(edit.clone(), &STOPS).unwrap();
    assert!(!field.can_submit());
    let obsolete = field.stamp().propose(Action::Choose(10));
    assert_eq!(
        field.update(field.stamp().propose(Action::Choose(11)), &STOPS),
        Err(EditError::Invalid)
    );
    for key in [10, 21] {
        field
            .update(field.stamp().propose(Action::Next), &STOPS)
            .unwrap();
        assert_eq!(field.active_key(), Some(key));
    }
    field
        .update(field.stamp().propose(Action::Input(" pOrT ")), &STOPS)
        .unwrap();
    assert!(!field.visible(&STOPS[0]));
    assert!(field.visible(&STOPS[2]));
    assert_eq!(field.update(obsolete, &STOPS), Err(EditError::Stale));
    assert_eq!(
        field.update(field.stamp().propose(Action::Choose(10)), &STOPS),
        Err(EditError::Invalid)
    );
    field
        .update(field.stamp().propose(Action::Previous), &STOPS)
        .unwrap();
    field
        .update(field.stamp().propose(Action::Confirm), &STOPS)
        .unwrap();
    assert!(field.can_submit());
    assert_eq!((field.confirmed(), field.query()), (21, ""));
    assert_eq!(field.update(edit, &STOPS), Err(EditError::Stale));
    Ok(())
}

/// <summary>同名查詢來回切換時仍有各自版次。遲到、重複、跨掛載與取消後的回覆不能覆蓋新結果。</summary>
#[test]
fn remote_results_require_current_request() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut field = ComboboxState::remote(ids.next_id()?, 10)?;
    let mut rows = [STOPS[0]];
    let mut requests = Vec::new();
    for query in ["港區", "河東", "港區"] {
        field
            .update(field.stamp().propose(Action::Input(query)), &rows)
            .unwrap();
        let (stamp, sent) = field.request().unwrap();
        assert_eq!(sent, query);
        requests.push(stamp);
    }
    assert_ne!(requests[0], requests[2]);
    assert!(!field.visible(&rows[0]));
    assert_eq!(
        field.update(field.stamp().propose(Action::Choose(10)), &rows),
        Err(EditError::Invalid)
    );
    let reply = requests[2].propose([STOPS[2]]);
    let mut other = ComboboxState::<&str>::remote(ids.next_id()?, 10)?;
    assert_eq!(
        other.resolve(reply, &mut rows),
        Err(EditError::ForeignMount)
    );
    field.resolve(reply, &mut rows).unwrap();
    for stamp in requests {
        assert_eq!(
            field.resolve(stamp.propose([STOPS[0]]), &mut rows),
            Err(EditError::Stale)
        );
    }
    assert_eq!(rows[0].id, 21);
    assert!(field.visible(&rows[0]));
    field
        .update(field.stamp().propose(Action::Input("河東")), &rows)
        .unwrap();
    let late = field.request().unwrap().0.propose([STOPS[0]]);
    field
        .update(field.stamp().propose(Action::Cancel), &rows)
        .unwrap();
    assert_eq!(field.resolve(late, &mut rows), Err(EditError::Stale));
    assert_eq!((field.confirmed(), field.query(), rows[0].id), (10, "", 21));
    assert!(field.can_submit());
    Ok(())
}

/// <summary>失焦保留草稿但撤銷查詢，重啟和同值回填均不得復活舊回覆。</summary>
#[test]
fn blur_disable_and_reset() -> Result<(), BricksError> {
    let mut field = ComboboxState::remote(IdAllocator::new().next_id()?, 10)?;
    let mut rows = STOPS;
    field
        .update(field.stamp().propose(Action::Input("私人草稿")), &rows)
        .unwrap();
    assert!(!format!("{field:?}").contains("私人草稿"));
    let first = field.request().unwrap().0;
    field.update(first.propose(Action::Blur), &rows).unwrap();
    assert_eq!(field.query(), "私人草稿");
    assert!(!field.can_submit());
    field
        .update(field.stamp().propose(Action::Open), &rows)
        .unwrap();
    let second = field.request().unwrap().0;
    field.set_enabled(false).unwrap();
    assert_eq!(
        field.update(field.stamp().propose(Action::Open), &rows),
        Err(EditError::Disabled)
    );
    field.set_enabled(true).unwrap();
    field
        .update(field.stamp().propose(Action::Open), &rows)
        .unwrap();
    let third = field.request().unwrap().0;
    field.reset(10).unwrap();
    for stamp in [first, second, third] {
        assert_eq!(
            field.resolve(stamp.propose([STOPS[2]; 3]), &mut rows),
            Err(EditError::Stale)
        );
    }
    assert!(field.can_submit());
    assert_eq!(rows, STOPS);
    Ok(())
}
