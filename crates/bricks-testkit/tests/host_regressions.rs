//! 接入實體宿主時的跨視窗、重掛、回復與排序回歸案例。

use bricks_behavior::{FieldOwnership, FieldValidationState, FormEngine};
use bricks_components::apps::{RecordsModel, SettingsPresenter};
use bricks_resolve::{ThemePublisher, ThemeSpec};
use bricks_tokens::{BrandPreset, BricksError, IdAllocator, ThemeMode};

/// <summary>同號候選不可跨視窗提交，環境與回復都會作廢舊候選。</summary>
#[test]
fn preparation_is_bound_to_window_and_revision() -> Result<(), BricksError> {
    let initial = ThemeSpec::default();
    let other = ThemeSpec {
        default_brand: BrandPreset::Clay,
        ..initial.clone()
    };
    let mut a = ThemePublisher::new(&initial)?;
    let mut b = ThemePublisher::new(&initial)?;
    let pa = a.prepare_spec(&initial)?;
    let pb = b.prepare_spec(&other)?;
    assert_eq!(pa.publication_id(), pb.publication_id());
    assert!(a.commit_prepared(pb.clone()).is_err());
    a.commit_prepared(pa)?;
    b.commit_prepared(pb)?;
    let stale = b.prepare_spec(&other)?;
    let restored = b.rollback()?;
    assert!(b.commit_prepared(stale).is_err());
    assert_eq!(b.current().publication_id, restored);
    let prepared = a.prepare_spec(&other)?;
    let mut dark = a.current().appearance;
    dark.mode = ThemeMode::Dark;
    a.publish_appearance(dark)?;
    assert!(a.commit_prepared(prepared).is_err());
    assert!(!a.has_pending_preparation());
    Ok(())
}

/// <summary>原驗證請求不可換號、重播或留在無法結案的驗證中。</summary>
#[test]
fn registration_changes_cancel_pending_fields() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut form = FormEngine::<2>::new(ids.next_id()?);
    let a = ids.next_id()?;
    let b = ids.next_id()?;
    form.register_field(a, ids.next_id()?, FieldOwnership::Local, true)?;
    let ticket = form.begin_field_validation(a, ids.next_id()?)?;
    let mut wrong = ticket;
    wrong.request = ids.next_id()?;
    assert!(!form.apply_validation(wrong, FieldValidationState::Valid));
    assert!(!form.apply_validation(ticket, FieldValidationState::Validating { ticket_rev: 1 }));
    form.register_field(b, ids.next_id()?, FieldOwnership::Local, true)?;
    assert!(!form.has_validating_fields());
    assert!(!form.apply_validation(ticket, FieldValidationState::Valid));
    let ticket = form.begin_field_validation(a, ids.next_id()?)?;
    form.set_composing(Some(b));
    form.remount_field(b, ids.next_id()?)?;
    assert!(!form.has_validating_fields() && !form.is_composing());
    assert!(!form.apply_validation(ticket, FieldValidationState::Valid));
    form.begin_field_validation(a, ids.next_id()?)?;
    assert!(form.unregister_field(b));
    form.begin_submission(ids.next_id()?, ids.next_id()?)?;
    Ok(())
}

/// <summary>失敗發布不污染草稿，停用站與晚到結果無法覆蓋新選擇。</summary>
#[test]
fn settings_failures_are_atomic() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut p = SettingsPresenter::new(
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
    )?;
    p.publisher = ThemePublisher::with_allocators(
        &ThemeSpec::default(),
        IdAllocator::with_limit(1),
        IdAllocator::new(),
    )?;
    assert!(p.preview_mode(ThemeMode::Dark).is_err());
    assert!(!p.is_dirty());
    assert!(p.select_station(4).is_err());
    p.select_station(8)?;
    let save = ids.next_id()?;
    p.begin_save(save)?;
    p.edit_name("第二版")?;
    assert!(p.discard_changes().is_err());
    assert_eq!(p.draft.name, "第二版");
    assert!(!p.finish_save(save, true)?);
    assert_eq!(p.baseline.station_id, 8);
    Ok(())
}

/// <summary>搜尋、排序與分頁只改變順序，動作票仍保有頁外目標。</summary>
#[test]
fn filtered_records_use_one_order() -> Result<(), BricksError> {
    let mut m = RecordsModel::new(IdAllocator::new().next_id()?)?;
    m.select_current_page(true);
    m.filter("潮汐誌")?;
    m.toggle_sort()?;
    let (slice, len) = m.current_page_slice();
    assert_eq!(len, 2);
    assert_eq!(slice[0].id, 2406);
    assert_eq!(m.current_page_keys()[1], 2418);
    assert_eq!(m.prepare_export().off_page_count, 4);
    m.filter("不存在")?;
    assert!(m.current_page_slice().0.is_empty());
    assert_eq!(m.prepare_export().off_page_count, 5);
    m.filter("")?;
    assert_eq!(m.page_count(), 3);
    Ok(())
}

/// <summary>固定容量耗盡時不驅逐活躍掛載，回收前綴後舊訊息仍無效。</summary>
#[test]
fn iced_capacity_does_not_restore_old_requests() -> Result<(), BricksError> {
    use bricks_adapters::iced::{ActivationSource, IcedAdapter};
    use bricks_behavior::ActionSlot;
    use bricks_tokens::{ActionId, MountId, RequestId, WindowId};
    let window = WindowId::try_from(1)?;
    let mut adapter = IcedAdapter::try_new(window)?;
    let first = MountId::try_from(1)?;
    let action = ActionId::try_from(1)?;
    let request = RequestId::try_from(7)?;
    let activate = |host: &mut IcedAdapter, slot: &mut ActionSlot| {
        host.arbitrate_button_activation(
            slot,
            window,
            request,
            ActivationSource::AssistivePress,
            false,
            false,
        )
    };
    for id in 1..=32 {
        let mut slot = ActionSlot::new(MountId::try_from(id)?, action);
        assert!(activate(&mut adapter, &mut slot)?.is_some());
        assert!(slot.complete(request));
    }
    let mut extra = ActionSlot::new(MountId::try_from(33)?, action);
    assert_eq!(
        activate(&mut adapter, &mut extra),
        Err(BricksError::quota("iced.mount_table_full"))
    );
    assert!(!extra.is_busy());
    let mut stale = ActionSlot::new(first, action);
    assert!(activate(&mut adapter, &mut stale).is_err());
    adapter.retire_through(first)?;
    assert!(activate(&mut adapter, &mut extra)?.is_some());
    assert!(activate(&mut adapter, &mut stale).is_err());
    assert!(!stale.is_busy());
    assert!(stale.activate(false, RequestId::INVALID).is_err());
    assert!(!stale.is_busy());
    Ok(())
}

/// <summary>無效的註冊或提交不取得槽位，未註冊欄位不能留下組字狀態。</summary>
#[test]
fn invalid_identifiers_do_not_reserve_slots() -> Result<(), BricksError> {
    use bricks_tokens::{ActionId, FieldKey, MountId, RequestId};
    let mut ids = IdAllocator::new();
    let mut form = FormEngine::<1>::new(ids.next_id()?);
    let key = ids.next_id()?;
    assert!(
        form.register_field(key, MountId::INVALID, FieldOwnership::Local, true)
            .is_err()
    );
    form.register_field(key, ids.next_id()?, FieldOwnership::Local, true)?;
    form.set_composing(Some(FieldKey::INVALID));
    assert!(!form.is_composing());
    assert!(form.remount_field(key, MountId::INVALID).is_err());
    assert!(
        form.begin_submission(ActionId::INVALID, ids.next_id()?)
            .is_err()
    );
    assert!(
        form.begin_submission(ids.next_id()?, RequestId::INVALID)
            .is_err()
    );
    form.begin_submission(ids.next_id()?, ids.next_id()?)?;
    assert!(form.abort_submission());
    Ok(())
}

/// <summary>以固定種子與獨立的集合、字串篩選模型逐步比對。錯誤訊息保留種子與步數。</summary>
#[test]
fn seeded_record_order_and_ticket_replay() -> Result<(), BricksError> {
    use bricks_components::apps::RECORD_FIXTURES;
    use std::collections::BTreeSet;
    for seed in 1..=100u64 {
        let mut state = seed;
        let mut model = RecordsModel::new(IdAllocator::new().next_id()?)?;
        let mut selected = BTreeSet::new();
        let mut page = 0;
        let mut descending = true;
        let mut query = "";
        let mut rows = RECORD_FIXTURES.to_vec();
        for step in 0..150 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let event = (state >> 32) as usize;
            let visible: Vec<_> = rows.iter().skip(page * 6).take(6).collect();
            match event % 8 {
                0 | 1 => {
                    query = ["241", "1", "2406", "不存在", "潮汐誌", "", " 2418 "][(event / 8) % 7];
                    model.filter(query)?;
                    page = 0;
                }
                2 => {
                    model.toggle_sort()?;
                    descending = !descending;
                    page = 0;
                }
                3 => {
                    page = (event / 8) % rows.len().div_ceil(6).max(1);
                    model.page = page;
                }
                4 | 5 => {
                    let checked = event % 8 == 4;
                    model.select_current_page(checked);
                    for row in visible.iter().filter(|r| r.eligible) {
                        if checked {
                            selected.insert(row.id);
                        } else {
                            selected.remove(&row.id);
                        }
                    }
                }
                6 if !visible.is_empty() => {
                    let row = visible[(event / 8) % visible.len()];
                    model.store.toggle_row(row.id, false);
                    if row.eligible && !selected.insert(row.id) {
                        selected.remove(&row.id);
                    }
                }
                _ => {
                    selected.clear();
                    model.store.clear_selection();
                }
            }
            let q = query.trim();
            rows = RECORD_FIXTURES
                .iter()
                .copied()
                .filter(|row| {
                    row.id.to_string().contains(q) || row.owner.contains(q) || row.title.contains(q)
                })
                .collect();
            rows.sort_by_key(|r| r.id);
            if descending {
                rows.reverse();
            }
            let visible: Vec<_> = rows.iter().skip(page * 6).take(6).map(|r| r.id).collect();
            let current: Vec<_> = model.current_page_slice().0.iter().map(|r| r.id).collect();
            assert_eq!(current, visible, "seed={seed} step={step}");
            let ticket = model.prepare_export();
            let actual: BTreeSet<_> = ticket
                .ready_slice()
                .iter()
                .flatten()
                .map(|r| r.key)
                .collect();
            assert_eq!(selected, actual, "seed={seed} step={step}");
            assert_eq!(
                ticket.off_page_count,
                selected
                    .iter()
                    .filter(|id| { !visible.contains(id) })
                    .count(),
                "seed={seed} step={step}"
            );
        }
    }
    Ok(())
}

/// <summary>預算超過可表示的位址時不能崩潰或在失敗後留下可見會話。</summary>
#[test]
fn oversized_runtime_budgets_are_fallible() -> Result<(), BricksError> {
    use bricks_behavior::{Runtime, RuntimeBudget};
    for budget in [
        RuntimeBudget {
            max_windows: usize::MAX,
            ..RuntimeBudget::default()
        },
        RuntimeBudget {
            max_diagnostics: usize::MAX,
            ..RuntimeBudget::default()
        },
    ] {
        assert!(Runtime::new(budget).is_err());
    }
    for budget in [
        RuntimeBudget {
            max_mounts_per_window: usize::MAX,
            ..RuntimeBudget::default()
        },
        RuntimeBudget {
            max_intents_per_window: usize::MAX,
            ..RuntimeBudget::default()
        },
    ] {
        let mut runtime = Runtime::new(budget)?;
        assert!(runtime.create_window().is_err());
        assert!(
            runtime
                .window(bricks_tokens::WindowId::try_from(1)?)
                .is_none()
        );
        runtime.finish_shutdown(None);
    }
    Ok(())
}

/// <summary>小容量執行期和無界參考帳本並排重播，核對拒絕、重掛、關窗、交付順序與取消數。</summary>
#[test]
fn seeded_window_sessions_reject_stale_sources() -> Result<(), BricksError> {
    use bricks_behavior::{ComponentIntent, Runtime, RuntimeBudget};
    use bricks_testkit::RecordingSink;
    use bricks_tokens::ActionId;
    let action = ActionId::try_from(1)?;
    for seed in 1..=100u64 {
        let mut state = seed;
        let mut runtime = Runtime::new(RuntimeBudget {
            max_windows: 2,
            max_mounts_per_window: 1,
            max_intents_per_window: 3,
            max_diagnostics: 2,
        })?;
        let peer = runtime.create_window()?;
        let foreign = runtime.mount(peer, None)?;
        let mut window = runtime.create_window()?;
        let mut mount = runtime.mount(window, None)?;
        let mut stale = foreign;
        let mut pending = Vec::new();
        let mut sink = RecordingSink::with_capacity(3);
        for step in 0..200 {
            state = state
                .wrapping_mul(2862933555777941757)
                .wrapping_add(3037000493);
            let op = (state >> 32) % 12;
            let request = runtime.next_request_id()?;
            let session = runtime
                .window_mut(window)
                .ok_or(BricksError::stale("window.missing"))?;
            match op {
                0 => {
                    stale = mount;
                    assert!(session.unmount(mount));
                    mount = runtime.mount(window, None)?;
                }
                1 => {
                    session.begin_close();
                    session.begin_close();
                    assert_eq!(session.live_mount_count(), 0);
                    assert_eq!(
                        session.finish_close(),
                        pending.len(),
                        "seed={seed} step={step}"
                    );
                    assert_eq!(session.finish_close(), 0);
                    pending.clear();
                    stale = mount;
                    window = runtime.create_window()?;
                    mount = runtime.mount(window, None)?;
                }
                2 | 3 => {
                    sink.clear();
                    assert_eq!(session.drain_intents(&mut sink), pending.len());
                    assert_eq!(sink.intents, pending, "seed={seed} step={step}");
                    pending.clear();
                }
                _ => {
                    let intent = ComponentIntent::ButtonActivated {
                        window: if op == 4 { peer } else { window },
                        mount: match op {
                            5 => foreign,
                            6 => stale,
                            _ => mount,
                        },
                        action,
                        request,
                    };
                    let accepted = session.enqueue_intent(intent).is_ok();
                    let expected = op >= 7 && pending.len() < 3;
                    assert_eq!(accepted, expected, "seed={seed} step={step}");
                    if expected {
                        pending.push(intent);
                    }
                }
            }
            let session = runtime
                .window(window)
                .ok_or(BricksError::stale("window.missing"))?;
            assert_eq!(session.pending_intent_count(), pending.len());
            assert_eq!(session.live_mount_count(), 1);
        }
        sink.clear();
        runtime.finish_shutdown(Some(&mut sink));
        assert_eq!(sink.intents, pending);
    }
    Ok(())
}

/// <summary>組字結束和取消提交只能作用於仍持有控制權的欄位與請求。</summary>
#[test]
fn stale_composition_end_and_cancel_do_not_unlock_a_new_owner() -> Result<(), BricksError> {
    use bricks_components::apps::{FIELD_STATION, FIELD_WORKSPACE_NAME};
    let mut ids = IdAllocator::new();
    let mut settings = SettingsPresenter::new(
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
        ids.next_id()?,
    )?;
    settings.edit_name("工作室")?;
    settings.form.set_composing(Some(FIELD_WORKSPACE_NAME));
    settings.form.set_composing(Some(FIELD_STATION));
    assert!(!settings.form.finish_composing(FIELD_WORKSPACE_NAME));
    assert!(settings.begin_save(ids.next_id()?).is_err());
    assert!(settings.form.finish_composing(FIELD_STATION));
    let old = ids.next_id()?;
    settings.begin_save(old)?;
    assert!(settings.cancel_save(old));
    assert!(!settings.cancel_save(old));
    settings.edit_name("新草稿")?;
    let current = ids.next_id()?;
    settings.begin_save(current)?;
    assert!(!settings.cancel_save(old));
    assert!(settings.finish_save(old, true).is_err());
    assert!(settings.save_slot.is_busy());
    assert!(settings.finish_save(current, true)?);
    assert_eq!(settings.baseline.name, "新草稿");
    Ok(())
}

/// <summary>已送出候選的版次不可重用，取消後整個穩定外觀保持不變。</summary>
#[test]
fn visual_installs_only_after_confirming_the_reserved_revision() -> Result<(), BricksError> {
    let spec = ThemeSpec::default();
    let mut publisher = ThemePublisher::new(&spec)?;
    let stable = publisher.current().clone();
    let mut dark = stable.appearance;
    dark.mode = ThemeMode::Dark;
    let pending = publisher.prepare_with_appearance(&spec, dark)?;
    assert_eq!(publisher.current().appearance, stable.appearance);
    assert!(publisher.prepare_with_appearance(&spec, dark).is_err());
    let abandoned = pending.preview();
    assert!(publisher.cancel_prepared(&pending));
    assert!(!publisher.cancel_prepared(&pending));
    assert_eq!(publisher.current().publication_id, stable.publication_id);
    assert_eq!(
        publisher.current().environment_revision,
        stable.environment_revision
    );
    let retry = publisher.prepare_with_appearance(&spec, dark)?;
    assert!(publisher.commit_prepared(pending).is_err());
    let expected = retry.preview();
    assert_ne!(expected.publication_id, abandoned.publication_id);
    assert_ne!(
        expected.environment_revision,
        abandoned.environment_revision
    );
    publisher.commit_prepared(retry)?;
    assert_eq!(publisher.current().appearance, expected.appearance);
    assert_eq!(publisher.current().appearance.mode, ThemeMode::Dark);
    assert_eq!(
        publisher.current().appearance.revision,
        publisher.current().environment_revision
    );
    assert_eq!(publisher.current().publication_id, expected.publication_id);
    Ok(())
}
