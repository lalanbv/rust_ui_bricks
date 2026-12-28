//! 表單公開入口的值、回饋與延後結果重播。參考值與版次由測試自行維護。
use bricks_behavior::{FieldOwnership, FieldValidationState as State, FormEngine};
use bricks_components::apps::{
    FIELD_STATION as STATION, FIELD_WORKSPACE_NAME as NAME, SettingsPresenter,
};
use bricks_tokens::{BricksError, IdAllocator};

type Result = std::result::Result<(), BricksError>;

/// <summary>分開發出視窗、編輯器和動作識別，避免把不同生命週期綁在同一數字。</summary>
fn settings(ids: &mut IdAllocator) -> std::result::Result<SettingsPresenter, BricksError> {
    SettingsPresenter::new(
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
    )
}

/// <summary>FORM-10。放棄真實改動要推進各自的值版次，第二次還原只撤銷驗證。</summary>
#[test]
fn discard_tracks_only_values_that_actually_changed() -> Result {
    let mut ids = IdAllocator::new();
    let mut app = settings(&mut ids)?;
    app.edit_name("新站名")?;
    app.select_station(8)?;
    let before = app.form.edit_revision();
    let late = app.form.begin_field_validation(NAME, ids.next_id()?)?;
    app.discard_changes()?;
    assert_eq!(app.draft, app.baseline);
    assert_eq!(
        app.form.edit_revision(),
        before + 2,
        "還原兩個值必須各推進版次"
    );
    for key in [STATION, NAME] {
        assert!(
            app.form
                .field(key)
                .is_some_and(|f| f.edit_revision > before && f.validation == State::Unknown)
        );
    }
    assert!(!app.form.apply_validation(late, State::Valid));
    let stable = app.form.field(NAME).copied().unwrap();
    app.discard_changes()?;
    assert_eq!(app.form.edit_revision(), before + 2);
    assert_eq!(
        app.form.field(NAME).unwrap().validation_revision,
        stable.validation_revision + 1
    );
    Ok(())
}

/// <summary>FORM-16。重選站點只結束搜尋，不能假冒正式值改變或使仍有效的伺服器錯誤消失。</summary>
#[test]
fn accepting_the_same_station_keeps_the_error() -> Result {
    let mut ids = IdAllocator::new();
    let mut app = settings(&mut ids)?;
    app.edit_name("東站")?;
    app.form.set_external_error(STATION, "station.closed")?;
    let before = app.form.field(STATION).copied();
    app.select_station(0)?;
    assert_eq!(app.form.field(STATION).copied(), before);
    assert_eq!(
        app.begin_save(ids.next_id()?),
        Err(BricksError::invalid("form.has_errors"))
    );
    app.select_station(8)?;
    assert_eq!(app.form.first_error_field(), None);
    Ok(())
}

/// <summary>FORM-09。更換整組規則後，舊規則的通過、錯誤、警告都不得沿用。伺服器結論按值保留。</summary>
#[test]
fn replacing_rules_retires_finished_local_checks() -> Result {
    let mut ids = IdAllocator::new();
    for outcome in [
        State::Valid,
        State::Error {
            code: "name.invalid",
            external: false,
        },
        State::Warning { code: "name.short" },
    ] {
        let mut form = FormEngine::<2>::new(ids.next_id()?);
        for key in [STATION, NAME] {
            form.register_field(key, ids.next_id()?, FieldOwnership::Local, true)?;
        }
        let ticket = form.begin_field_validation(NAME, ids.next_id()?)?;
        assert!(form.apply_validation(ticket, outcome));
        form.set_external_error(STATION, "station.closed")?;
        let kept = form.field(STATION).copied();
        form.bump_rules();
        assert_eq!(form.field(NAME).unwrap().validation, State::Unknown);
        assert_eq!(form.field(STATION).copied(), kept);
    }
    Ok(())
}

use bricks_behavior::form::{
    ChangeReason as Why, FieldEffect as Effect, FieldOperation as Op, WarningPolicy as Policy,
    WarningStage,
};
use bricks_tokens::{FieldKey, RequestId};

/// <summary>FORM-03。數字零、假、已填空字串和未填保留各自的型別；空值政策由應用登錄。</summary>
#[test]
fn required_and_clear_use_the_declared_empty_value() -> Result {
    fn check<T: Copy + Eq + std::fmt::Debug>(value: T, empty: T) -> Result {
        let mut ids = IdAllocator::new();
        let mut form = FormEngine::<1>::new(ids.next_id()?);
        let mut field = form.register_value(
            NAME,
            ids.next_id()?,
            FieldOwnership::Local,
            true,
            empty,
            empty,
        )?;
        assert_eq!(
            field.apply(&mut form, Op::Edit(value))?,
            Effect::Changed(Why::User)
        );
        assert_eq!(field.value(), value);
        assert!(field.is_dirty());
        assert_eq!(
            field
                .validate(&mut form, ids.next_id()?, |_| None, |_| None)?
                .state,
            State::Valid
        );
        assert_eq!(
            field.apply(&mut form, Op::ClearValues)?,
            Effect::Changed(Why::Clear)
        );
        assert_eq!(field.value(), empty);
        let result = field.validate(
            &mut form,
            ids.next_id()?,
            |_| unreachable!(),
            |_| unreachable!(),
        )?;
        assert_eq!(
            result.state,
            State::Error {
                code: "form.required",
                external: false
            }
        );
        assert_eq!(result.warnings, WarningStage::NotRun);
        assert!(!field.is_dirty());
        let rev = form.edit_revision();
        assert_eq!(
            field.apply(&mut form, Op::ClearValues)?,
            Effect::FeedbackCleared
        );
        assert_eq!(form.edit_revision(), rev);
        Ok(())
    }
    check(Some(0_i64), None)?;
    check(Some(false), None)?;
    check(Some(""), None)?;
    check("鏽磚", "")?;
    Ok(())
}

/// <summary>FORM-07、FORM-14。先錯誤、再警告、再通過。警告確認只屬於原提交，不能把前一輪的同值確認挪用。</summary>
#[test]
fn warnings_are_lazy_and_confirmation_is_scoped() -> Result {
    let mut ids = IdAllocator::new();
    let mut form = FormEngine::<1>::new(ids.next_id()?);
    let mut count = form.register_value(
        NAME,
        ids.next_id()?,
        FieldOwnership::Local,
        true,
        Some(-1),
        None,
    )?;
    let report = count.validate(
        &mut form,
        ids.next_id()?,
        |v| (v < Some(0)).then_some("negative"),
        |_| unreachable!(),
    )?;
    assert_eq!(report.warnings, WarningStage::NotRun);
    assert_eq!(
        report.state,
        State::Error {
            code: "negative",
            external: false
        }
    );
    let action = ids.next_id()?;
    assert!(form.freeze(action, ids.next_id()?).is_err());
    count.apply(&mut form, Op::SetValue(Some(0)))?;
    let report = count.validate(
        &mut form,
        ids.next_id()?,
        |_| None,
        |v| (v == Some(0)).then_some("none"),
    )?;
    assert_eq!(report.warnings, WarningStage::Warning("none"));
    assert_eq!(report.state, State::Warning { code: "none" });
    let mut allow = form.freeze(action, ids.next_id()?)?;
    let previous = allow.key();
    assert_eq!(
        form.dispatch_review(&mut allow, Policy::Allow, None)?
            .action,
        action
    );
    assert!(
        form.dispatch_review(&mut allow, Policy::Allow, None)
            .is_err()
    );
    assert!(form.complete_review(previous)?);
    assert_eq!(form.warnings().next(), Some((NAME, "none")));
    let mut review = form.freeze(action, ids.next_id()?)?;
    let key = review.key();
    for ack in [None, Some(previous)] {
        assert!(
            form.dispatch_review(&mut review, Policy::RequireConfirmation, ack)
                .is_err()
        );
        assert!(!review.dispatched());
    }
    form.dispatch_review(&mut review, Policy::RequireConfirmation, Some(key))?;
    assert!(review.dispatched());
    assert!(form.complete_review(key)?);
    count.apply(&mut form, Op::Normalize(Some(2)))?;
    let report = count.validate(&mut form, ids.next_id()?, |_| None, |_| None)?;
    assert_eq!(report.warnings, WarningStage::Passed);
    assert_eq!(report.state, State::Valid);
    Ok(())
}

/// <summary>FORM-09。單欄改規則不影響別欄在途票或已結案回饋，無效要求不改版次。</summary>
#[test]
fn selected_rule_change_preserves_unrelated_work() -> Result {
    let mut ids = IdAllocator::new();
    let other = FieldKey::try_from(3)?;
    for auto in [true, false] {
        let mut form = FormEngine::<3>::new(ids.next_id()?);
        for key in [NAME, STATION, other] {
            form.register_field(key, ids.next_id()?, FieldOwnership::Local, false)?;
        }
        let old = form.begin_field_validation(NAME, ids.next_id()?)?;
        let untouched = form.begin_field_validation(STATION, ids.next_id()?)?;
        let done = form.begin_field_validation(other, ids.next_id()?)?;
        assert!(form.apply_validation(done, State::Warning { code: "visible" }));
        let retained = form.field(other).copied();
        let previous = form.rule_revision();
        assert!(
            form.revise_field_rules(NAME, true, Some(RequestId::INVALID))
                .is_err()
        );
        assert_eq!(form.rule_revision(), previous);
        let new = form.revise_field_rules(NAME, true, auto.then_some(old.request))?;
        assert_eq!(new.is_some(), auto);
        assert!(form.field(NAME).unwrap().required);
        assert!(!form.apply_validation(old, State::Valid));
        form.reorder(&[other, STATION, NAME])?;
        assert!(form.apply_validation(untouched, State::Valid));
        if let Some(ticket) = new {
            assert!(form.apply_validation(ticket, State::Valid));
        } else {
            assert_eq!(form.field(NAME).unwrap().validation, State::Unknown);
        }
        assert_eq!(form.field(other).copied(), retained);
        let review = form.freeze(ids.next_id()?, ids.next_id()?)?;
        form.revise_field_rules(NAME, false, None)?;
        assert_eq!(
            form.check_review(&review),
            Err(BricksError::stale("form.rules_changed"))
        );
        assert!(form.abort_review(review.key()));
        form.set_external_error(NAME, "taken")?;
        assert!(
            form.revise_field_rules(NAME, true, Some(ids.next_id()?))?
                .is_none()
        );
        assert_eq!(form.first_error_field(), Some(NAME));
    }
    Ok(())
}

/// <summary>API-20、FORM-10、FORM-02。重設與清空是受控提議。舊基準、舊提議、跨表單與重掛都不能改動新值。</summary>
#[test]
fn controlled_changes_require_current_authority() -> Result {
    let mut ids = IdAllocator::new();
    let mut form = FormEngine::<2>::new(ids.next_id()?);
    form.register_field(STATION, ids.next_id()?, FieldOwnership::Local, false)?;
    let mut draft = form.register_value(
        NAME,
        ids.next_id()?,
        FieldOwnership::Controlled,
        true,
        "秘密",
        "",
    )?;
    assert!(!format!("{draft:?} {:?}", Op::Edit("秘密")).contains("秘密"));
    assert_eq!(
        draft.apply(&mut form, Op::SetValue("乙"))?,
        Effect::Changed(Why::Program)
    );
    form.set_external_error(NAME, "taken")?;
    let before = form.field(NAME).copied();
    assert_eq!(
        draft.apply(&mut form, Op::SetBaseline("丙"))?,
        Effect::BaselineChanged
    );
    assert_eq!(form.field(NAME).copied(), before);
    assert_eq!((draft.value(), draft.baseline()), ("乙", "丙"));
    let late = form.begin_field_validation(NAME, ids.next_id()?)?;
    draft.apply(&mut form, Op::ResetToBaseline)?;
    assert!(!form.apply_validation(late, State::Valid));
    let (old, value) = draft.proposal().unwrap();
    assert_eq!((value, draft.value()), ("丙", "乙"));
    assert!(form.freeze(ids.next_id()?, ids.next_id()?).is_err());
    draft.apply(&mut form, Op::SetBaseline("甲"))?;
    assert!(draft.resolve(&mut form, old, true).is_err());
    draft.apply(&mut form, Op::ResetToBaseline)?;
    let key = draft.proposal().unwrap().0;
    form.reorder(&[NAME, STATION])?;
    form.unregister_field(STATION);
    assert_eq!(
        draft.resolve(&mut form, key, true)?,
        Effect::Changed(Why::Reset)
    );
    assert_eq!(draft.value(), "甲");
    assert!(draft.resolve(&mut form, key, true).is_err());
    assert_eq!(
        form.freeze(ids.next_id()?, ids.next_id()?).err(),
        Some(BricksError::invalid("form.not_validated"))
    );
    draft.validate(&mut form, ids.next_id()?, |_| None, |_| None)?;
    let review = form.freeze(ids.next_id()?, ids.next_id()?)?;
    draft.apply(&mut form, Op::Edit("秘密"))?;
    let old = draft.proposal().unwrap().0;
    draft.apply(&mut form, Op::SetValue("甲"))?;
    assert!(draft.resolve(&mut form, old, true).is_err());
    assert!(form.check_review(&review).is_err());
    assert!(form.abort_review(review.key()));
    draft.apply(&mut form, Op::ClearValues)?;
    let (request, empty) = draft.proposal().unwrap();
    assert_eq!(empty, "");
    assert_eq!(draft.resolve(&mut form, request, false)?, Effect::Unchanged);
    assert_eq!(draft.value(), "甲");
    let rev = form.edit_revision();
    let other = form.begin_field_validation(NAME, ids.next_id()?)?;
    draft.apply(&mut form, Op::ClearFeedback)?;
    assert!(!form.apply_validation(other, State::Valid));
    assert_eq!(
        (draft.value(), draft.baseline(), form.edit_revision()),
        ("甲", "甲", rev)
    );
    form.remount_field(NAME, ids.next_id()?)?;
    assert!(draft.apply(&mut form, Op::SetValue("新")).is_err());
    assert!(form.unregister_field(NAME));
    let _new = form.register_value(NAME, ids.next_id()?, FieldOwnership::Local, true, "新", "")?;
    assert!(draft.apply(&mut form, Op::SetValue("舊")).is_err());
    Ok(())
}

/// <summary>API-23、INV-06、FORM-11。讓指標、鍵盤與輔助技術輪流首先啟動，從框架適配器一路核對到快照交付與結案。</summary>
#[test]
fn activation_sources_share_one_frozen_delivery() -> Result {
    use bricks_adapters::iced::{ActivationSource::*, IcedAdapter};
    use bricks_behavior::ActionSlot;
    let sources = [PointerReleaseInside, KeyboardEnterOrSpace, AssistivePress];
    for first in 0..3 {
        let mut ids = IdAllocator::new();
        let window = ids.next_id()?;
        let mut adapter = IcedAdapter::try_new(window)?;
        let mut form = FormEngine::<1>::new(ids.next_id()?);
        form.register_field(NAME, ids.next_id()?, FieldOwnership::Local, false)?;
        let mut slot = ActionSlot::new(ids.next_id()?, ids.next_id()?);
        let mut issued = 0;
        let mut key = None;
        for n in 0..9 {
            let req = ids.next_id()?;
            let event = adapter.arbitrate_button_activation(
                &mut slot,
                window,
                req,
                sources[(first + n) % 3],
                false,
                false,
            )?;
            if let Some(event) = event {
                let mut review = form.freeze(event.action, event.request)?;
                let snapshot = form.dispatch_review(&mut review, Policy::Allow, None)?;
                assert_eq!((snapshot.request, snapshot.action), (req, slot.action));
                assert!(
                    form.dispatch_review(&mut review, Policy::Allow, None)
                        .is_err()
                );
                issued += 1;
                key = Some((review.key(), snapshot.request));
            } else {
                assert!(form.freeze(slot.action, req).is_err());
            }
        }
        assert_eq!(issued, 1);
        let (delivery, req) = key.unwrap();
        assert!(slot.complete(req));
        assert!(form.complete_review(delivery)?);
        assert!(form.complete_review(delivery).is_err());
    }
    Ok(())
}

/// <summary>LC-35、INV-11、FORM-21。兩個原生視窗可有相同數字。換色不改票，換頁時連同號請求、掛載和驗證版次也一併隔離。</summary>
#[test]
fn reload_separates_form_validation_and_delivery() -> Result {
    use bricks_adapters::tauri::{HandshakeRequest, TauriBridge};
    use bricks_resolve::{CatalogCoveragePolicy, CatalogVersion};
    use bricks_tokens::{EnvironmentRevision, MountId, PublicationId, WindowId};
    let make = || {
        TauriBridge::<2>::new(
            WindowId::try_from(8).unwrap(),
            CatalogCoveragePolicy::RequireFullCatalog,
        )
    };
    let mut bridge = make();
    let mut peer = make();
    let mount = MountId::try_from(1)?;
    let request = RequestId::try_from(1)?;
    let publication = PublicationId::try_from(1)?;
    let environment = EnvironmentRevision::try_from(1)?;
    let begin = |b: &mut TauriBridge<2>, n: u8| {
        b.begin_handshake(
            HandshakeRequest {
                protocol_major: 1,
                protocol_minor: 0,
                frontend_catalog: CatalogVersion { major: 1, minor: 0 },
                client_challenge: [n; 32],
                frontend_has_uncovered_entries: false,
            },
            [n + 1; 32],
        )
    };
    let attach = |b: &mut TauriBridge<2>, n: u8| -> std::result::Result<_, BricksError> {
        let p = begin(b, n)?;
        assert!(b.mount_form::<1>(p.page_id, mount).is_err());
        b.prepare_publish(publication, environment)?;
        b.mark_committing()?;
        b.accept_applied_ack(p.page_id, p.page_token, publication, environment)?;
        let mut form = b.mount_form::<1>(p.page_id, mount)?;
        let f = b.form_input(p.page_id, &mut form)?;
        f.register_field(NAME, mount, FieldOwnership::Local, true)?;
        let t = f.begin_field_validation(NAME, request)?;
        Ok((p, form, t))
    };
    let (old, mut page, check) = attach(&mut bridge, 1)?;
    let (other, mut second, _) = attach(&mut peer, 2)?;
    assert_eq!(old.page_id, other.page_id);
    assert!(bridge.form_input(old.page_id, &mut second).is_err());
    bridge.prepare_publish(publication, environment)?;
    assert!(bridge.form_input(old.page_id, &mut page).is_err());
    bridge.mark_committing()?;
    bridge.accept_applied_ack(old.page_id, old.page_token, publication, environment)?;
    let engine = bridge.form_input(old.page_id, &mut page)?;
    assert!(engine.apply_validation(check, State::Valid));
    let action = bricks_tokens::ActionId::try_from(1)?;
    let mut review = engine.freeze(action, request)?;
    engine.dispatch_review(&mut review, Policy::Allow, None)?;
    let late = engine.begin_field_validation(NAME, request)?;
    bridge.on_page_load();
    assert!(bridge.form_input(old.page_id, &mut page).is_err());
    let (current, mut live, first) = attach(&mut bridge, 3)?;
    assert!(bridge.form_input(current.page_id, &mut page).is_err());
    assert!(bridge.form_input(old.page_id, &mut live).is_err());
    let next = bridge.form_input(current.page_id, &mut live)?;
    assert_eq!(first.request, check.request);
    assert!(!next.apply_validation(check, State::Valid));
    let new = next.begin_field_validation(NAME, request)?;
    assert_eq!(late.validation_revision, new.validation_revision);
    assert!(!next.apply_validation(
        late,
        State::Error {
            code: "old",
            external: false
        }
    ));
    assert!(next.has_validating_fields());
    assert!(next.apply_validation(new, State::Valid));
    let next_review = next.freeze(action, request)?;
    assert!(next.complete_review(review.key()).is_err());
    assert!(next.check_review(&next_review).is_ok());
    assert!(!next_review.dispatched());
    assert!(next.abort_review(next_review.key()));
    Ok(())
}

/// <summary>FORM-26、FORM-10。獨立保存值和驗證歷史，逐步比較公開狀態。中斷時丟棄舊表單，刻意保留舊結果。</summary>
#[test]
fn randomized_local_field_matches_a_history_model() -> Result {
    use bricks_behavior::form::FieldDraft;
    struct Model {
        value: i16,
        baseline: i16,
        edit: u64,
        validation: u64,
        pending: Option<usize>,
        state: State,
    }
    /// <summary>新一代沿用相同的數字識別與初值，刻意讓舊票的其他欄位有機會重合。</summary>
    fn start() -> std::result::Result<(FormEngine<1>, FieldDraft<i16>, Model), BricksError> {
        let mut ids = IdAllocator::new();
        let mut form = FormEngine::new(ids.next_id()?);
        let v = form.register_value(NAME, ids.next_id()?, FieldOwnership::Local, true, 1, 0)?;
        Ok((
            form,
            v,
            Model {
                value: 1,
                baseline: 1,
                edit: 1,
                validation: 1,
                pending: None,
                state: State::Unknown,
            },
        ))
    }
    let (mut form, mut v, mut m) = start()?;
    let mut history = Vec::new();
    let mut seed = 0xa15b_0caf_u32;
    let mut accepted = 0;
    let mut refused = 0;
    let mut resets = 0;
    let mut duplicates = 0;
    let mut delivered = None;
    for step in 0..16_384 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let x = ((seed >> 12) % 9) as i16 - 4;
        let request = RequestId::try_from(1 + u64::from((seed >> 8) % 3))?;
        let op = seed % 20;
        match op {
            0..=5 => {
                let (cmd, next) = match op {
                    0 => (Op::Edit(x), x),
                    1 => (Op::SetValue(x), x),
                    2 => (Op::ResetToBaseline, m.baseline),
                    3 => (Op::ClearValues, 0),
                    4 => (Op::Normalize(x), x),
                    _ => (Op::ClearFeedback, m.value),
                };
                v.apply(&mut form, cmd)?;
                if next != m.value || matches!(op, 2 | 3 | 5) {
                    m.pending = None;
                    m.state = State::Unknown;
                    m.validation += 1;
                }
                if next != m.value {
                    m.value = next;
                    m.edit += 1;
                }
            }
            6 => {
                m.baseline = x;
                v.apply(&mut form, Op::SetBaseline(x))?;
            }
            7..=11 => {
                m.validation += 1;
                m.pending = Some(history.len());
                m.state = State::Validating {
                    ticket_rev: m.validation,
                };
                history.push(form.begin_field_validation(NAME, request)?);
            }
            12..=16 if !history.is_empty() => {
                let idx = match op {
                    12 | 13 => history.len() - 1,
                    14 => delivered.unwrap_or(0),
                    _ => (seed >> 5) as usize % history.len(),
                };
                let state = if x < 0 {
                    State::Warning { code: "warning" }
                } else {
                    State::Valid
                };
                let expected = m.pending == Some(idx);
                assert_eq!(
                    form.apply_validation(history[idx], state),
                    expected,
                    "步驟 {step}"
                );
                if expected {
                    m.state = state;
                    m.pending = None;
                    delivered = Some(idx);
                    accepted += 1;
                } else {
                    if Some(idx) == delivered {
                        duplicates += 1;
                    }
                    refused += 1;
                }
            }
            17 => {
                m.state = State::Error {
                    code: "conflict",
                    external: true,
                };
                m.pending = None;
                m.validation += 1;
                form.set_external_error(NAME, "conflict")?;
            }
            18 => {
                form.revise_field_rules(NAME, true, None)?;
                m.pending = None;
                if !matches!(m.state, State::Error { external: true, .. }) {
                    m.state = State::Unknown;
                }
            }
            _ => {
                (form, v, m) = start()?;
                resets += 1;
            }
        }
        let visible = form.field(NAME).unwrap();
        assert_eq!(
            (v.value(), v.baseline(), v.is_dirty()),
            (m.value, m.baseline, m.value != m.baseline),
            "值 {step}"
        );
        assert_eq!(
            (
                visible.edit_revision,
                visible.validation_revision,
                visible.validation
            ),
            (m.edit, m.validation, m.state),
            "回饋 {step}"
        );
        assert_eq!(form.has_validating_fields(), m.pending.is_some());
        assert_eq!(form.edit_revision(), m.edit);
        let candidate = form.freeze(bricks_tokens::ActionId::try_from(1)?, request);
        assert_eq!(
            candidate.is_ok(),
            matches!(m.state, State::Valid | State::Warning { .. }),
            "提交資格 {step}"
        );
        if let Ok(review) = candidate {
            assert!(form.abort_review(review.key()));
        }
    }
    assert!(accepted > 200 && refused > 2000 && duplicates > 200 && resets > 500);
    println!("轉移 16384 接受 {accepted} 拒絕 {refused} 重複 {duplicates} 重建 {resets}");
    Ok(())
}

use bricks_behavior::form::{
    ValidationRule,
    ValidationSelection::{All, Explicit},
    ValidationStatus,
};

/// <summary>API-21、FORM-05、FORM-06。明確空選取不改狀態，單欄擴展到兩個輸出，未覆蓋的既有錯誤保持原樣。</summary>
#[test]
fn partial_validation_freezes_the_declared_output_set() -> Result {
    let mut ids = IdAllocator::new();
    let mut f = FormEngine::<4>::new(ids.next_id()?);
    let extra = FieldKey::try_from(3)?;
    let borrowed = FieldKey::try_from(4)?;
    assert_eq!(
        f.validation_report().status(),
        ValidationStatus::Indeterminate
    );
    assert_eq!(
        f.begin_validation_batch(All, &[], ids.next_id()?)
            .unwrap_err()
            .code,
        "form.no_active_fields"
    );
    for key in [NAME, STATION, extra] {
        f.register_field(key, ids.next_id()?, FieldOwnership::Controlled, false)?;
    }
    f.register_field(
        borrowed,
        ids.next_id()?,
        FieldOwnership::BorrowedSemantics,
        false,
    )?;
    let error = State::Error {
        code: "required",
        external: false,
    };
    let first = f.begin_validation_batch(All, &[], ids.next_id()?)?;
    assert!(first.selected().eq([NAME, STATION, extra]));
    let report = f.apply_validation_batch(
        &first,
        &[(extra, error), (NAME, error), (STATION, State::Valid)],
    )?;
    assert_eq!(
        (
            report.selected,
            report.updated,
            report.errors,
            report.excluded
        ),
        (3, 3, 2, 1)
    );
    assert_eq!(report.status(), ValidationStatus::Blocked);
    let old = [NAME, STATION, extra, borrowed].map(|key| f.field(key).copied());
    for keys in [
        &[][..],
        &[FieldKey::INVALID],
        &[borrowed],
        &[NAME, borrowed],
    ] {
        assert!(
            f.begin_validation_batch(Explicit(keys), &[], ids.next_id()?)
                .is_err()
        );
        assert_eq!(
            old,
            [NAME, STATION, extra, borrowed].map(|key| f.field(key).copied())
        );
    }
    let rules = [ValidationRule {
        inputs: &[NAME, extra],
        outputs: &[NAME, STATION],
    }];
    let checked = f.begin_validation_batch(Explicit(&[NAME]), &rules, ids.next_id()?)?;
    assert!(checked.selected().eq([NAME]) && checked.outputs().eq([NAME, STATION]));
    assert_eq!(f.validation_report().validating, 2);
    assert_eq!(f.validation_report().status(), ValidationStatus::Blocked);
    for invalid in [
        [(NAME, error), (NAME, error)],
        [(STATION, State::Valid), (extra, State::Valid)],
        [(NAME, error), (STATION, State::Unknown)],
    ] {
        assert!(f.apply_validation_batch(&checked, &invalid).is_err());
        assert_eq!(f.validation_report().validating, 2);
    }
    let valid = [(STATION, State::Valid), (NAME, State::Valid)];
    let some = f.apply_validation_batch(&checked, &valid)?;
    assert_eq!(
        (some.selected, some.updated, some.passed, some.errors),
        (1, 2, 2, 1)
    );
    assert_eq!(some.status(), ValidationStatus::Blocked);
    assert_eq!(f.field(extra).copied(), old[2]);
    assert!(f.apply_validation_batch(&checked, &valid).is_err());
    let all = f.begin_validation_batch(All, &rules, ids.next_id()?)?;
    assert_eq!(f.validation_report().status(), ValidationStatus::Validating);
    let complete = f.apply_validation_batch(
        &all,
        &[valid[0], valid[1], (extra, State::Warning { code: "name" })],
    )?;
    assert_eq!(complete.status(), ValidationStatus::PassedWithWarnings);
    assert_eq!(complete.excluded, 1);
    Ok(())
}

/// <summary>API-21、INV-11。其他欄位的編輯、同欄較新的驗證和伺服器錯誤都能撤銷跨欄舊票，且不允許半批成功。</summary>
#[test]
fn cross_field_dependencies_are_checked_before_any_write() -> Result {
    let mut ids = IdAllocator::new();
    let extra = FieldKey::try_from(3)?;
    for change in 0..4 {
        let mut f = FormEngine::<3>::new(ids.next_id()?);
        for key in [NAME, STATION, extra] {
            f.register_field(key, ids.next_id()?, FieldOwnership::Local, false)?;
        }
        let rules = [ValidationRule {
            inputs: &[NAME, extra],
            outputs: &[NAME, STATION],
        }];
        let batch = f.begin_validation_batch(Explicit(&[NAME]), &rules, ids.next_id()?)?;
        let mut fresh = None;
        match change {
            0 => {
                f.record_edit(extra)?;
            }
            1 => {
                fresh = Some(f.begin_field_validation(STATION, ids.next_id()?)?);
            }
            2 => {
                f.set_external_error(STATION, "conflict")?;
            }
            _ => {
                f.remount_field(extra, ids.next_id()?)?;
            }
        }
        let results = [(NAME, State::Valid), (STATION, State::Valid)];
        assert!(f.apply_validation_batch(&batch, &results).is_err());
        assert_eq!(f.cancel_validation_batch(&batch), 0);
        assert_eq!(f.field(NAME).unwrap().validation, State::Unknown);
        if let Some(ticket) = fresh {
            assert!(f.apply_validation(ticket, State::Valid));
        }
        if change == 2 {
            let before = f.field(NAME).copied();
            assert!(
                f.begin_validation_batch(All, &rules, ids.next_id()?)
                    .is_err()
            );
            assert_eq!(f.field(NAME).copied(), before);
            assert_eq!(
                f.field(STATION).unwrap().validation,
                State::Error {
                    code: "conflict",
                    external: true
                }
            );
        }
        assert!(!f.has_validating_fields());
    }
    Ok(())
}

/// <summary>API-24、FORM-15。新增與刪除依業務順序定址。視覺移動不會撤回票，業務排序、同鍵重掛則必須阻止舊結果。</summary>
#[test]
fn semantic_order_and_navigation_use_independent_revisions() -> Result {
    let mut ids = IdAllocator::new();
    let mut f = FormEngine::<3>::new(ids.next_id()?);
    let extra = FieldKey::try_from(3)?;
    let initial = f.registration_revision();
    for key in [NAME, STATION, extra] {
        f.register_field(key, ids.next_id()?, FieldOwnership::Local, false)?;
    }
    let registered = f.registration_revision();
    assert_eq!(registered, initial + 3);
    let nav = f.navigation_revision();
    let first = f.begin_validation_batch(All, &[], ids.next_id()?)?;
    for _ in 0..2 {
        f.reorder(&[extra, STATION, NAME])?;
    }
    assert_eq!(
        (f.navigation_revision(), f.registration_revision()),
        (nav + 1, registered)
    );
    assert_eq!(f.data_order(), [NAME, STATION, extra]);
    let err = State::Error {
        code: "needs_review",
        external: false,
    };
    let outcomes = [(NAME, err), (STATION, State::Valid), (extra, err)];
    f.apply_validation_batch(&first, &outcomes)?;
    assert_eq!(f.first_error_field(), Some(extra));
    let old = f.begin_validation_batch(All, &[], ids.next_id()?)?;
    assert!(f.reorder_data(&[NAME, NAME, extra]).is_err());
    assert!(f.reorder_data(&[extra, STATION, NAME])?);
    assert!(!f.reorder_data(&[extra, STATION, NAME])?);
    assert_eq!(
        (f.navigation_revision(), f.registration_revision()),
        (nav + 1, registered + 1)
    );
    assert!(f.apply_validation_batch(&old, &outcomes).is_err());
    f.reorder(&[NAME, extra, STATION])?;
    let late = f.begin_field_validation(NAME, ids.next_id()?)?;
    assert!(f.unregister_field(STATION));
    assert_eq!(f.registration_revision(), registered + 2);
    assert_eq!(f.data_order(), [extra, NAME]);
    let current = f.begin_field_validation(NAME, ids.next_id()?)?;
    f.remount_field(NAME, ids.next_id()?)?;
    let fresh = f.begin_field_validation(NAME, ids.next_id()?)?;
    assert!(!f.apply_validation(late, err) && !f.apply_validation(current, err));
    assert!(f.apply_validation(fresh, State::Valid));
    assert_eq!(f.first_error_field(), None);
    Ok(())
}
