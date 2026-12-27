//! 與研究表第 0 至 7 步獨立對照，所有名稱皆為合成測試資料。
use bricks_components::presentation::{
    DeferredCommand, Property, SettingsBindings, SettingsController, SettingsEffect, SettingsFlow,
    SettingsMessage::*, SettingsProjection, SettingsView,
};
use bricks_list_data::ListStore;
use bricks_tokens::{BricksError, IdAllocator, MountId, ThemeMode};

#[derive(Default)]
struct Passive {
    renders: Vec<SettingsProjection>,
    calls: Vec<&'static str>,
}

impl SettingsView for Passive {
    /// <summary>記錄交付給被動視圖的值。</summary>
    fn render(&mut self, p: &SettingsProjection) {
        self.renders.push(p.clone());
        self.calls.push("render");
    }
    /// <summary>記錄錯誤顯示次序。</summary>
    fn show_error(&mut self, _: &'static str) {
        self.calls.push("error");
    }
    /// <summary>記錄欄位關聯。</summary>
    fn describe(&mut self, _: MountId, _: &'static str) {
        self.calls.push("describe");
    }
    /// <summary>記錄一次性焦點。</summary>
    fn focus(&mut self, _: MountId) {
        self.calls.push("focus");
    }
}

/// <summary>ARCH-01、02 分別從控制器讀取、被動投影、單向繫結及訊息更新邊界驗收同一條流程。</summary>
#[test]
fn four_presentations_preserve_one_frozen_write() -> Result<(), BricksError> {
    // 逐步預期由驗收表給定，不從被測模型計算。
    let expected = [
        ("甲", 1, "甲", false, false, 0, 0),
        ("甲", 1, "甲", false, false, 1, 0),
        ("乙", 2, "甲", true, false, 1, 0),
        ("乙", 2, "甲", false, true, 1, 1),
        ("丙", 3, "甲", false, true, 2, 1),
        ("丙", 3, "乙", true, false, 2, 1),
        ("丁", 4, "乙", true, false, 3, 1),
        ("戊", 1, "戊", false, false, 3, 1),
    ];
    for mode in ["MVC", "MVP", "MVVM", "MVU"] {
        let mut ids = IdAllocator::new();
        let mut flow = SettingsFlow::mount(&mut ids, "甲")?;
        let mount = flow.projection().unwrap().mount;
        let mut controller = SettingsController::new(&flow, 3)?;
        let mut passive = Passive::default();
        let mut bindings = SettingsBindings::default();
        let mut bound_name = String::new();
        let mut bound_enabled = false;
        let mut pending = None;
        let mut save = None;
        let mut held = None;
        let mut proposals = 0;
        let mut writes = Vec::new();
        for (step, want) in expected.iter().enumerate() {
            if matches!(step, 1 | 4 | 6) {
                if step == 6 {
                    let SettingsEffect::Validate(ticket) = flow.update(Save(ids.next_id()?))?
                    else {
                        return Err(BricksError::invalid("fixture.save2"));
                    };
                    held = Some(ticket);
                }
                let value = match step {
                    1 => "乙",
                    4 => "丙",
                    _ => "丁",
                };
                let SettingsEffect::Proposal(stamp, text) = flow.update(Edit(value))? else {
                    return Err(BricksError::invalid("fixture.proposal"));
                };
                assert_eq!(text, value);
                pending = Some(stamp);
                proposals += 1;
                assert_eq!(flow.update(Save(ids.next_id()?))?, SettingsEffect::None);
            }
            if matches!(step, 2 | 4 | 6) {
                let prior = flow.projection().unwrap();
                let summary = prior.name.clone();
                assert_eq!(
                    flow.update(Resolve(pending.take().unwrap(), true))?,
                    SettingsEffect::None
                );
                assert_eq!(prior.name, summary);
                assert_ne!(flow.projection().unwrap().name, prior.name);
            }
            match step {
                3 => {
                    let SettingsEffect::Validate(ticket) = flow.update(Save(ids.next_id()?))?
                    else {
                        return Err(BricksError::invalid("fixture.save"));
                    };
                    assert_eq!(flow.update(Save(ids.next_id()?))?, SettingsEffect::None);
                    let SettingsEffect::Persist(ticket, snapshot) =
                        flow.update(Validated(ticket, true))?
                    else {
                        return Err(BricksError::invalid("fixture.delivery"));
                    };
                    writes.push(snapshot.name);
                    save = Some(ticket);
                    assert_eq!(flow.update(Validated(ticket, true))?, SettingsEffect::None);
                }
                4 => {
                    flow.update(Theme(ThemeMode::Dark))?;
                }
                5 => {
                    let ticket = save.unwrap();
                    flow.update(Finished(ticket, true))?;
                    let after = flow.projection();
                    flow.update(Finished(ticket, false))?;
                    assert_eq!(after, flow.projection());
                }
                7 => {
                    flow.update(Close)?;
                    assert!(flow.projection().is_none());
                    bindings.flush(&flow, |_, _| unreachable!());
                    flow = SettingsFlow::mount(&mut ids, "戊")?;
                    assert_eq!(
                        flow.update(Validated(held.unwrap(), true))?,
                        SettingsEffect::None
                    );
                }
                _ => {}
            }
            let observed = match mode {
                "MVC" => {
                    controller.advance(&mut flow, |_, _| unreachable!());
                    controller.read().unwrap().clone()
                }
                "MVP" => {
                    flow.present(&mut passive);
                    passive.renders.last().unwrap().clone()
                }
                "MVVM" => {
                    let mut observe = |p: Property, s: &SettingsProjection| match p {
                        Property::Summary => bound_name.clone_from(&s.name),
                        Property::SaveEnabled => bound_enabled = s.can_save,
                    };
                    if step == 0 || step == 7 {
                        bindings.bind(Property::Summary, &flow, &mut observe);
                        bindings.bind(Property::SaveEnabled, &flow, &mut observe);
                    }
                    bindings.flush(&flow, &mut observe);
                    let mut projection = flow.projection().unwrap();
                    projection.name.clone_from(&bound_name);
                    projection.can_save = bound_enabled;
                    projection
                }
                _ => flow.projection().unwrap(),
            };
            let got = (
                observed.name.as_str(),
                observed.revision,
                observed.baseline.as_str(),
                observed.can_save,
                observed.busy,
                proposals,
                writes.len(),
            );
            assert_eq!(got, *want, "{mode} 步驟 {step}");
            assert_eq!(observed.mount == mount, step != 7);
            assert_eq!(observed.dirty, (2..=6).contains(&step));
            assert_eq!(observed.mode == ThemeMode::Dark, (4..=6).contains(&step));
            assert!(observed.error.is_none());
            eprintln!(
                "{mode},{step},{},{},{},{},{},{proposals},{}",
                observed.name,
                observed.revision,
                observed.baseline,
                observed.can_save,
                observed.busy,
                writes.len()
            );
        }
        assert_eq!(writes, ["乙"]);
    }
    Ok(())
}

/// <summary>ARCH-03 結果先呈現並關聯。卸載使延遲焦點失效，活躍期間只能消耗一次。</summary>
#[test]
fn passive_view_does_not_replay_focus() -> Result<(), BricksError> {
    for close in [false, true] {
        let mut ids = IdAllocator::new();
        let mut flow = SettingsFlow::mount(&mut ids, "甲")?;
        flow.update(Fill("乙"))?;
        let SettingsEffect::Validate(ticket) = flow.update(Save(ids.next_id()?))? else {
            return Err(BricksError::invalid("fixture.validate"));
        };
        flow.update(Validated(ticket, false))?;
        let mut view = Passive::default();
        let request = flow.present(&mut view).unwrap();
        assert_eq!(view.calls, ["render", "error", "describe"]);
        if close {
            flow.update(Close)?;
        }
        assert_eq!(flow.focus(request, &mut view), !close);
        assert!(!flow.focus(request, &mut view));
        assert_eq!(view.calls.len(), if close { 3 } else { 4 });
    }
    Ok(())
}

/// <summary>ARCH-04 同值程式回填和多次讀取不產生額外通知，解除後不再接收。</summary>
#[test]
fn bindings_notify_once_then_detach() -> Result<(), BricksError> {
    use Property::*;
    let mut ids = IdAllocator::new();
    let mut flow = SettingsFlow::mount(&mut ids, "甲")?;
    let mut vm = SettingsBindings::default();
    let mut updates = Vec::new();
    for key in [Summary, SaveEnabled] {
        vm.bind(key, &flow, |p, _| {
            updates.push(p);
        });
    }
    updates.clear();
    for value in ["乙", "乙"] {
        assert_eq!(flow.update(Fill(value))?, SettingsEffect::None);
        vm.flush(&flow, |p, _| {
            updates.push(p);
        });
    }
    assert_eq!(updates, [Summary, SaveEnabled]);
    for key in [Summary, SaveEnabled] {
        vm.unbind(key);
    }
    flow.update(Fill("甲"))?;
    vm.flush(&flow, |p, _| {
        updates.push(p);
    });
    assert_eq!(updates, [Summary, SaveEnabled]);
    Ok(())
}

/// <summary>ARCH-05 查詢回覆依最新選取套用。舊結果不能改動新查詢的進度或資料。</summary>
#[test]
fn records_out_of_order_responses_keep_current_selection() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut records = ListStore::<u32, 4>::new(ids.next_id()?);
    let rows = [(1, true), (2, true)];
    records.publish_collection(&rows)?;
    records.publish_order(&[1, 2])?;
    records.toggle_row(1, false);
    let a = records.begin_query(ids.next_id()?);
    records.toggle_row(1, false);
    records.toggle_row(2, false);
    let selected = records.selection_revision();
    let b = records.begin_query(ids.next_id()?);
    assert!(!records.accept_query_result(a, &[(1, true)], &[1])?);
    assert_eq!(records.current_query(), Some(b));
    assert!(records.accept_query_result(b, &rows, &[2, 1])?);
    let published = records.collection_revision();
    assert!(!records.accept_query_result(a, &[(1, true)], &[1])?);
    assert!(records.current_query().is_none());
    assert_eq!(records.collection_revision(), published);
    assert_eq!(records.selection_revision(), selected);
    assert!(records.is_selected(2) && !records.is_selected(1));
    Ok(())
}

/// <summary>ARCH-02、06 兩個視圖同輪讀取，重入命令下一輪依序生效，關閉後拒絕啟動。</summary>
#[test]
fn two_views_and_deferred_close_never_mix_rounds() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut flow = SettingsFlow::mount(&mut ids, "甲")?;
    let mut controller = SettingsController::new(&flow, 3)?;
    let summary = controller.read().unwrap().clone();
    let SettingsEffect::Proposal(stamp, _) = flow.update(Edit("乙"))? else {
        return Err(BricksError::invalid("fixture.proposal"));
    };
    assert_eq!(flow.update(Resolve(stamp, true))?, SettingsEffect::None);
    let input = controller.read().unwrap();
    assert_eq!(input, &summary);
    assert_eq!(input.name, "甲");
    controller.advance(&mut flow, |_, _| unreachable!());
    assert_eq!(controller.read().unwrap().name, "乙");
    let commands = [
        DeferredCommand::Theme(ThemeMode::Dark),
        DeferredCommand::Close,
        DeferredCommand::Save(ids.next_id()?),
    ];
    for command in commands {
        controller.defer(command)?;
    }
    assert!(controller.defer(DeferredCommand::Close).is_err());
    assert_eq!(flow.projection().unwrap().mode, ThemeMode::Light);
    assert_eq!(controller.read().unwrap().mode, ThemeMode::Light);
    let mut log = Vec::new();
    controller.advance(&mut flow, |command, result| {
        log.push((command, result));
    });
    assert_eq!(
        log,
        [
            (commands[0], Ok(SettingsEffect::None)),
            (commands[1], Ok(SettingsEffect::None)),
            (commands[2], Err(BricksError::stale("settings.closed")))
        ]
    );
    assert!(flow.projection().is_none() && controller.read().is_none());
    Ok(())
}
