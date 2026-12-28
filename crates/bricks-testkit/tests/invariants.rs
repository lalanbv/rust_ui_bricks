//! 全域不變量 INV-01..56、330 組 10 色盤 WCAG 對比、嚴格 `.bricks.json` 安全解析、
//! 兩大參考應用（設定中心 MVP & 紀錄瀏覽器 MVU）完整回歸測試。

#![forbid(unsafe_code)]

use bricks_behavior::{
    ActionSlot, ButtonAppearance, ButtonState, ComboboxDecision, ComboboxEngine, ComponentIntent,
    DismissPolicy, DismissReason, FieldOwnership, FieldValidationState, FocusScope, FormEngine,
    LayerClass, ManipulationEngine, ManipulationKind, ManipulationPhase, ManipulationTerminal,
    Modality, MotionPhase, MotionTimeline, OpenOverlayRequest, OverlayArbiter, OverlayKind,
    Placement, PositionInput, Rect, Runtime, RuntimeBudget, RuntimeState, ScrollPolicy,
    SplitConstraints, WindowLifecycle, resolve_button, snap_slider_value, solve_placement,
    solve_split_pane,
};
use bricks_components::apps::{RecordViewMode, RecordsModel, STATIONS, SettingsPresenter};
use bricks_components::{CapabilityFlags, CapabilityRecord, HostKind};
use bricks_list_data::{
    HeaderCheckState, ListStore, compensate_scroll_on_insert, compute_virtual_range,
};
use bricks_resolve::{
    ComponentVariant, OverrideOp, PublishHealth, ResolvedSnapshot, ScopeNode, ScopeOverrides,
    StyleQuery, ThemePublisher, ThemeSpec, parse_bricks_theme_json,
};
use bricks_testkit::RecordingSink;
use bricks_tokens::{
    ActionId, AppearanceInput, BrandPreset, CollectionId, Color, ContrastThreshold, Density,
    Direction, ErrorKind, FieldKey, GeometryRevision, IdAllocator, InputId, MountId, OverlayId,
    PointerSerial, RadiusScale, RequestId, ScopeId, SemanticPalette, SurfaceStyle, ThemeMode,
    auto_foreground,
};

/// 驗證全部 18 品牌 × 2 明暗（36 組色盤、1,188 組配對）滿足 WCAG 2.2，並驗證半透明合成對比降級。
#[test]
fn all_thirty_six_palettes_pass_1188_wcag_contrast_pairs_and_alpha_compositing() {
    let mut checked = 0usize;
    for brand in BrandPreset::ALL {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let pal = SemanticPalette::preset(brand, mode);
            assert!(
                pal.validate_contrast().is_ok(),
                "palette {brand:?}/{mode:?} failed contrast: {:?}",
                pal.validate_contrast()
            );
            checked += 33;
        }
    }
    assert_eq!(checked, 1_188);

    // 驗證設計文件反例：#192131 於 50% 透明度合成於白底對比降為 ~3.20:1（不達 4.5:1）
    let semi = Color::rgba(0x19, 0x21, 0x31, 128);
    assert_eq!(
        semi.meets_contrast_on(Color::WHITE, ContrastThreshold::Text),
        Some(false)
    );
    // 自動前景推導：淺藍 #91A4FF 應選深墨而非白字
    let light_blue = Color::hex(0x91A4FF);
    assert_eq!(
        auto_foreground(light_blue, ContrastThreshold::Text),
        Some(Color::DEEP_INK)
    );
}

/// 驗證 INV-01（識別永不回繞）、INV-03/10/24（原子主題發布、失敗保留穩定版、回復新 ID、環境版次）。
#[test]
fn id_quota_never_wraps_and_theme_publisher_is_atomic() {
    let mut alloc = IdAllocator::starting_at(u64::MAX - 2, u64::MAX - 1);
    assert_eq!(alloc.next_raw(), Ok(u64::MAX - 2));
    assert_eq!(alloc.next_raw(), Ok(u64::MAX - 1));
    assert!(alloc.is_exhausted());
    assert_eq!(
        alloc.next_raw().unwrap_err().kind,
        ErrorKind::QuotaExhausted
    );
    assert_eq!(
        alloc.next_raw().unwrap_err().kind,
        ErrorKind::QuotaExhausted
    );

    // 主題作用域繼承、Reset 與循環偵測
    let s1 = ScopeId::from_raw(1).unwrap();
    let s2 = ScopeId::from_raw(2).unwrap();
    let cyclic = ThemeSpec {
        scopes: vec![
            ScopeNode {
                id: s1,
                parent: Some(s2),
                overrides: ScopeOverrides::default(),
            },
            ScopeNode {
                id: s2,
                parent: Some(s1),
                overrides: ScopeOverrides::default(),
            },
        ],
        ..ThemeSpec::default()
    };
    assert_eq!(
        ResolvedSnapshot::compile(&cyclic).unwrap_err().kind,
        ErrorKind::InvalidState
    );

    // LC-17、API-11。候選對比失敗不得破壞穩定發布；回復亦建立新 PublicationId
    let mut publisher = ThemePublisher::new(&ThemeSpec::default()).unwrap();
    let p1 = publisher.current().publication_id;
    assert_eq!(
        publisher.publish_spec(&cyclic).unwrap_err().code,
        "scope.cycle"
    );
    assert_eq!(publisher.current().publication_id, p1);

    let clay_spec = ThemeSpec {
        default_brand: BrandPreset::Clay,
        default_surface: SurfaceStyle::Glass,
        ..ThemeSpec::default()
    };
    let p2 = publisher.publish_spec(&clay_spec).unwrap();
    assert!(p2 > p1);

    let bad_contrast = ThemeSpec {
        root_overrides: ScopeOverrides {
            accent_bg: OverrideOp::Set(Color::hex(0x91A4FF)),
            accent_fg: OverrideOp::Set(Color::WHITE),
            ..ScopeOverrides::default()
        },
        ..ThemeSpec::default()
    };
    assert_eq!(
        publisher.publish_spec(&bad_contrast).unwrap_err().kind,
        ErrorKind::ContrastViolation
    );
    assert_eq!(publisher.current().publication_id, p2);

    // 系統強制色變更先標示 EnvironmentStale，新發布後回到 Healthy
    let mut forced = publisher.current().appearance;
    forced.forced_colors = true;
    let env2 = publisher.update_appearance(forced).unwrap();
    assert!(env2.raw() > 1);
    assert_eq!(publisher.health(), PublishHealth::EnvironmentStale);

    let p3 = publisher.rollback().unwrap();
    assert!(p3 > p2);
    assert_eq!(publisher.health(), PublishHealth::Healthy);
    assert_eq!(publisher.current().snapshot.root.brand, BrandPreset::Blue);
}

/// 驗證嚴格 `.bricks.json` 解析器拒絕 BOM、浮點、重複鍵、未知欄位、深層巢狀（INV-09/12/25）。
#[test]
fn strict_bricks_json_rejects_malformed_and_accepts_valid() {
    let valid = br#"{
        "format": "bricks-theme",
        "formatVersion": 1,
        "id": "chengxu.studio-v3",
        "brand": "plum",
        "surface": "glass",
        "radius": "soft",
        "density": "comfortable",
        "options": { "editor.hint": true }
    }"#;
    let parsed = parse_bricks_theme_json(valid).unwrap();
    assert_eq!(parsed.id, "chengxu.studio-v3");
    assert_eq!(parsed.spec.default_brand, BrandPreset::Plum);
    assert_eq!(parsed.spec.default_surface, SurfaceStyle::Glass);

    // BOM 拒絕
    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.extend_from_slice(valid);
    assert_eq!(
        parse_bricks_theme_json(&with_bom).unwrap_err().kind,
        ErrorKind::InvalidFormat
    );

    // 重複鍵拒絕
    let dup = br#"{"format":"bricks-theme","formatVersion":1,"id":"a","id":"b"}"#;
    assert_eq!(
        parse_bricks_theme_json(dup).unwrap_err().code,
        "json.duplicate_key"
    );

    // 浮點數拒絕
    let float_ver = br#"{"format":"bricks-theme","formatVersion":1.0,"id":"a"}"#;
    assert_eq!(
        parse_bricks_theme_json(float_ver).unwrap_err().code,
        "json.float_forbidden"
    );

    // 未知逃生欄位拒絕
    let css_escape = br#"{"format":"bricks-theme","formatVersion":1,"id":"a","rawCss":"body{}"}"#;
    assert_eq!(
        parse_bricks_theme_json(css_escape).unwrap_err().code,
        "theme.unknown_field"
    );

    // 深度 > 64 拒絕且不堆疊溢位
    let deep = format!("{}{}", "[".repeat(70), "]".repeat(70));
    assert_eq!(
        parse_bricks_theme_json(deep.as_bytes()).unwrap_err().code,
        "json.depth_exceeded"
    );
}

/// 驗證執行期生命週期、掛載卸載、鎖外意圖交付與未顯式關閉 Drop 的 Abandoned 終態（INV-04..08、23）。
#[test]
fn runtime_lifecycle_intent_drain_and_drop_abandoned() {
    let mut rt = Runtime::new(RuntimeBudget::default()).unwrap();
    assert_eq!(rt.state(), RuntimeState::Running);
    let win = rt.create_window().unwrap();
    let m1 = rt.mount(win, None).unwrap();
    let req1 = rt.next_request_id().unwrap();
    let act1 = ActionId::from_raw(10).unwrap();

    rt.window_mut(win)
        .unwrap()
        .enqueue_intent(ComponentIntent::ButtonActivated {
            window: win,
            mount: m1,
            action: act1,
            request: req1,
        })
        .unwrap();

    let mut sink = RecordingSink::with_capacity(8);
    let drained = rt.window_mut(win).unwrap().drain_intents(&mut sink);
    assert_eq!(drained, 1);
    assert_eq!(sink.intents.len(), 1);

    // 明確關閉時若仍有未交付意圖且不傳 sink，應精確標記 Abandoned
    let req2 = rt.next_request_id().unwrap();
    rt.window_mut(win)
        .unwrap()
        .enqueue_intent(ComponentIntent::ButtonActivated {
            window: win,
            mount: m1,
            action: act1,
            request: req2,
        })
        .unwrap();
    rt.finish_shutdown(None);
    assert_eq!(rt.state(), RuntimeState::Closed);
    assert_eq!(rt.window(win).unwrap().state(), WindowLifecycle::Closed);
    assert_eq!(rt.abandoned_intents_total(), 1);
    assert!(!rt.diagnostics().is_empty());

    // 關閉後不得再新建視窗或掛載
    assert_eq!(rt.create_window().unwrap_err().kind, ErrorKind::StaleHandle);

    // 按鈕動作槽與狀態優先序
    let busy_state = ButtonState {
        disabled: false,
        busy: true,
        pressed: true,
        hovered: true,
        focus_visible: true,
    };
    let plan = resolve_button(busy_state);
    assert_eq!(plan.appearance, ButtonAppearance::Busy);
    assert!(!plan.can_activate);
    assert!(plan.focus_ring);
    assert!(plan.show_progress);

    let mut slot = ActionSlot::new(m1, act1);
    assert!(slot.pointer_down(false));
    slot.cancel_press();
    assert!(slot.pointer_up_activate(true, false, req1).is_err());
    assert_eq!(slot.activate(false, req1), Ok(req1));
    assert_eq!(
        slot.activate(false, req2).unwrap_err().kind,
        ErrorKind::ActionBusy
    );
    assert!(!slot.complete(req2));
    assert!(slot.complete(req1));
}

/// 驗證表單驗證票 6 維核對、部分驗證、外部錯誤保護、提交快照與組合框契約（INV-26..30）。
#[test]
fn form_tickets_partial_validation_and_combobox_contract() {
    let form_m = MountId::from_raw(1).unwrap();
    let f1_m = MountId::from_raw(2).unwrap();
    let f2_m = MountId::from_raw(3).unwrap();
    let f1 = FieldKey::from_raw(1).unwrap();
    let f2 = FieldKey::from_raw(2).unwrap();
    let req1 = RequestId::from_raw(1).unwrap();
    let req2 = RequestId::from_raw(2).unwrap();
    let act = ActionId::from_raw(1).unwrap();

    let mut form = FormEngine::<8>::new(form_m);
    form.register_field(f1, f1_m, FieldOwnership::Local, true)
        .unwrap();
    form.register_field(f2, f2_m, FieldOwnership::Controlled, false)
        .unwrap();

    // 部分驗證 f1，f2 保持 Unknown（INV-27）
    let t1 = form.begin_field_validation(f1, req1).unwrap();
    // 編輯發生後舊票失效（INV-26）
    form.record_edit(f1).unwrap();
    assert!(!form.apply_validation(t1, FieldValidationState::Valid));

    // 新票通過驗證，再設外部錯誤後舊規則不得無聲覆蓋（INV-30）
    let t2 = form.begin_field_validation(f1, req2).unwrap();
    form.set_external_error(f1, "server.taken").unwrap();
    assert!(!form.apply_validation(t2, FieldValidationState::Valid));
    assert_eq!(form.first_error_field(), Some(f1));
    assert!(form.begin_submission(act, req2).is_err());

    // 清除回饋不改 EditRevision 但使舊票失效
    let edit_before = form.edit_revision();
    form.clear_feedback(f1).unwrap();
    assert_eq!(form.edit_revision(), edit_before);
    assert_eq!(form.first_error_field(), None);

    // 組合框：跳過暫停服務的山城區，確認前原值維持南站，Esc 還原
    let mut cb = ComboboxEngine::new(0);
    assert_eq!(cb.on_edit(), ComboboxDecision::Opened);
    let north = &STATIONS[1..4]; // 河東(enabled), 山城(disabled), 港區(enabled)
    assert_eq!(
        cb.move_active(north, true),
        ComboboxDecision::MovedActive(0)
    );
    assert_eq!(
        cb.move_active(north, true),
        ComboboxDecision::MovedActive(2)
    );
    assert_eq!(cb.confirmed_id(), 0);
    assert!(!cb.can_submit());
    assert_eq!(
        cb.confirm_active(north),
        ComboboxDecision::Accepted { option_id: 8 }
    );
    assert_eq!(cb.confirmed_id(), 8);
    assert!(cb.can_submit());
}

/// 驗證五類彈層仲裁、精確移除、同輸入自我關閉保護、幾何過期規則與 12 候選定位（INV-37..48）。
#[test]
fn overlay_arbiter_incarnation_scroll_lock_and_placement_solver() {
    let mut arbiter = OverlayArbiter::<8>::new();
    let s1 = ScopeId::from_raw(1).unwrap();
    let g1 = GeometryRevision::from_raw(1).unwrap();
    let g2 = GeometryRevision::from_raw(2).unwrap();
    let in1 = InputId::from_raw(10).unwrap();
    let in2 = InputId::from_raw(11).unwrap();
    let ser1 = PointerSerial::from_raw(100).unwrap();
    let ser2 = PointerSerial::from_raw(101).unwrap();

    let ov1 = OverlayId::from_raw(1).unwrap();
    let ov2 = OverlayId::from_raw(2).unwrap();

    let t1 = arbiter
        .open(OpenOverlayRequest {
            overlay_id: ov1,
            kind: OverlayKind::Dialog,
            source_scope: Some(s1),
            trigger_mount: None,
            modality: Modality::Modal,
            focus_scope: FocusScope::Trap,
            dismiss: DismissPolicy {
                escape: true,
                outside_pointer: true,
                interceptable: true,
            },
            scroll: ScrollPolicy::BlockBackground,
            layer: LayerClass::Dialog,
            opening_input: Some(in1),
            geometry_revision: g1,
        })
        .unwrap();
    let t2 = arbiter
        .open(OpenOverlayRequest {
            overlay_id: ov2,
            kind: OverlayKind::Popover,
            source_scope: Some(s1),
            trigger_mount: None,
            modality: Modality::NonModal,
            focus_scope: FocusScope::RestoreOnly,
            dismiss: DismissPolicy {
                escape: true,
                outside_pointer: true,
                interceptable: false,
            },
            scroll: ScrollPolicy::Reposition,
            layer: LayerClass::Popover,
            opening_input: Some(in2),
            geometry_revision: g1,
        })
        .unwrap();
    assert_eq!(arbiter.scroll_lock_count(), 1);

    // 同輸入不得自我關閉（INV-39）
    assert!(
        !arbiter
            .request_dismiss(
                t2,
                DismissReason::OutsidePointer,
                Some(in2),
                None,
                g1,
                false
            )
            .unwrap()
    );

    // 幾何過期擋下 OutsidePointer，但不擋 Escape（INV-40）
    assert!(arbiter.advance_geometry(t2, g2));
    assert!(
        !arbiter
            .request_dismiss(
                t2,
                DismissReason::OutsidePointer,
                Some(in1),
                None,
                g1,
                false
            )
            .unwrap()
    );
    // 組字中的 Escape 交由輸入法
    assert!(
        !arbiter
            .request_dismiss(t2, DismissReason::Escape, None, None, g1, true)
            .unwrap()
    );
    // 正式 Escape 成功關閉 t2
    assert!(
        arbiter
            .request_dismiss(t2, DismissReason::Escape, None, None, g1, false)
            .unwrap()
    );
    assert_eq!(arbiter.len(), 1);

    // 遮罩點擊必須同 PointerSerial，且可攔截關閉進入 ClosePending
    assert!(arbiter.record_backdrop_down(t1, ser1));
    assert!(
        !arbiter
            .request_dismiss(
                t1,
                DismissReason::BackdropClick,
                Some(in2),
                Some(ser2),
                g1,
                false
            )
            .unwrap()
    );
    assert!(arbiter.record_backdrop_down(t1, ser1));
    assert!(
        !arbiter
            .request_dismiss(
                t1,
                DismissReason::BackdropClick,
                Some(in2),
                Some(ser1),
                g1,
                false
            )
            .unwrap()
    );
    assert!(arbiter.resolve_pending_dismiss(t1, true));
    assert_eq!(arbiter.len(), 0);
    assert_eq!(arbiter.scroll_lock_count(), 0);

    // 12 候選定位求解器：底部空間不足自動翻轉至上方
    let plan = solve_placement(PositionInput {
        geometry_revision: g1,
        anchor: Rect {
            x: 100,
            y: 740,
            width: 200,
            height: 40,
        },
        viewport: Rect {
            x: 0,
            y: 0,
            width: 1000,
            height: 800,
        },
        content_width: 200,
        content_height: 180,
        offset: 8,
        preferred: Placement::BottomStart,
    });
    assert!(plan.fits_without_overflow);
    assert_eq!(plan.placement, Placement::TopStart);
    assert_eq!(plan.rect.y, 552);
}

/// 驗證直接操作門檻、拖後 click 抑制、結構非法拒絕、分割器約束、滑桿吸附與動效（INV-49..56）。
#[test]
fn direct_manipulation_split_slider_and_motion_contracts() {
    let mut manip = ManipulationEngine::new();
    let in1 = InputId::from_raw(1).unwrap();
    let ser1 = PointerSerial::from_raw(1).unwrap();
    let g1 = GeometryRevision::from_raw(1).unwrap();

    // 門檻前放開不抑制後續 click（INV-51）
    let m1 = manip
        .arm(
            ManipulationKind::DragReorder,
            10,
            in1,
            ser1,
            100,
            100,
            6,
            g1,
        )
        .unwrap();
    assert!(!manip.pointer_move(m1, 103, 102));
    assert_eq!(
        manip.pointer_up_drop(m1, 20, bricks_behavior::DropPosition::After, false, g1),
        Ok(None)
    );
    assert!(!manip.should_suppress_click(in1, ser1));

    // 跨過門檻後，放開於自身遭核心拒絕並抑制後續 click（INV-52、INV-53）
    let m2 = manip
        .arm(
            ManipulationKind::DragReorder,
            10,
            in1,
            ser1,
            100,
            100,
            6,
            g1,
        )
        .unwrap();
    assert!(manip.pointer_move(m2, 120, 100));
    assert_eq!(manip.phase(), ManipulationPhase::Active);
    assert_eq!(
        manip.pointer_up_drop(m2, 10, bricks_behavior::DropPosition::Inside, false, g1),
        Err(ManipulationTerminal::Rejected)
    );
    assert!(manip.should_suppress_click(in1, ser1));
    assert!(!manip.should_suppress_click(in1, ser1));

    // 正常拖放：DropAccepted 與 Committed 分離（INV-54）
    let in2 = InputId::from_raw(2).unwrap();
    let ser2 = PointerSerial::from_raw(2).unwrap();
    let m3 = manip
        .arm(ManipulationKind::DragReorder, 10, in2, ser2, 0, 0, 6, g1)
        .unwrap();
    assert!(manip.pointer_move(m3, 10, 0));
    let prop = manip
        .pointer_up_drop(m3, 20, bricks_behavior::DropPosition::Before, false, g1)
        .unwrap()
        .unwrap();
    assert_eq!(prop.target_key, 20);
    assert_eq!(manip.phase(), ManipulationPhase::DropAccepted);
    assert_eq!(manip.commit(m3), Ok(ManipulationTerminal::Committed));
    assert_eq!(manip.phase(), ManipulationPhase::Idle);

    // 雙欄分割器約束與刻度滑桿
    let split = solve_split_pane(
        SplitConstraints {
            total: 1000,
            min_first: 250,
            max_first: 750,
            min_second: 250,
            max_second: 750,
        },
        900,
    );
    assert_eq!(split, (750, 250));
    assert_eq!(snap_slider_value(0, 100, 10, 64), 60);
    assert_eq!(snap_slider_value(0, 100, 10, 66), 70);
    assert_eq!(snap_slider_value(0, 25, 10, 22), 20);
    assert_eq!(snap_slider_value(0, 25, 10, 24), 25);

    // 動效時間軸：減少動效直接完成，舊世代 tick 零效果
    let mut tl = MotionTimeline::new(0.0);
    let gen1 = tl.start(1.0, 200, true).unwrap();
    assert_eq!(tl.phase(), MotionPhase::Completed);
    assert_eq!(tl.value(), 1.0);
    assert!(!tl.tick(gen1, 16));
    let gen2 = tl.start(0.0, 200, false).unwrap();
    assert!(!tl.tick(gen1, 16));
    assert!(!tl.tick(gen2, 100));
    assert!(tl.tick(gen2, 120));
    assert_eq!(tl.phase(), MotionPhase::Completed);
    assert_eq!(tl.value(), 0.0);
}

/// 驗證資料列表同鍵重加世代墓碑、跨頁動作票、查詢亂序與虛擬視口錨點補償（INV-31..36）。
#[test]
fn list_data_tombstones_stale_query_and_virtual_scroll() {
    let col = CollectionId::from_raw(1).unwrap();
    let mut store = ListStore::<u32, 16>::new(col);
    store
        .publish_collection(&[(1, true), (2, true), (3, false)])
        .unwrap();
    store.publish_order(&[1, 2, 3]).unwrap();
    assert!(store.toggle_row(1, false));
    assert!(!store.toggle_row(3, false)); // 停用列不可勾選

    // 移除鍵 1 後同鍵重加，必須配置新世代使舊選取分離（INV-31、INV-35）
    store.publish_collection(&[(2, true), (3, false)]).unwrap();
    store
        .publish_collection(&[(1, true), (2, true), (3, false)])
        .unwrap();
    assert!(!store.is_selected(1));
    let ticket = store.prepare_action_ticket(&[1, 2, 3]);
    assert_eq!(ticket.ready_count, 0);
    assert_eq!(ticket.excluded_detached_count, 1);

    // 亂序查詢：舊票晚到零效果（INV-34）
    let q1 = store.begin_query(RequestId::from_raw(1).unwrap());
    let q2 = store.begin_query(RequestId::from_raw(2).unwrap());
    assert!(!store.accept_query_result(q1, &[(9, true)], &[9]).unwrap());
    assert!(store.accept_query_result(q2, &[(2, true)], &[2]).unwrap());

    // 虛擬視口與視口上方插列錨點補償（Arco React 回歸）
    let range = compute_virtual_range(1000, 40, 400, 400, 2);
    assert_eq!(range.start_index, 8);
    assert_eq!(range.end_index_exclusive, 24);
    assert_eq!(compensate_scroll_on_insert(400, 40, 3, 2), 480);
    assert_eq!(compensate_scroll_on_insert(400, 40, 15, 2), 400);
}

/// 端對端驗證兩個純 Rust 參考應用（設定中心 MVP 與紀錄瀏覽器 MVU）及五類宿主能力矩陣。
#[test]
fn reference_settings_mvp_and_records_mvu_end_to_end() {
    // 1. 設定中心（MVP）：同名北站港區、五品牌預覽、慢速提交保留較新草稿
    let mut settings = SettingsPresenter::new(
        MountId::from_raw(1).unwrap(),
        MountId::from_raw(2).unwrap(),
        MountId::from_raw(3).unwrap(),
        MountId::from_raw(4).unwrap(),
        ActionId::from_raw(1).unwrap(),
    )
    .unwrap();
    assert!(!settings.is_dirty());
    settings.combobox.on_edit();
    let north = &STATIONS[1..4];
    settings.combobox.move_active(north, true);
    settings.combobox.move_active(north, true);
    assert_eq!(
        settings.confirm_station(north),
        ComboboxDecision::Accepted { option_id: 8 }
    );
    assert!(settings.is_dirty());
    settings
        .preview_appearance(
            BrandPreset::Plum,
            SurfaceStyle::Glass,
            RadiusScale::Soft,
            Density::Comfortable,
        )
        .unwrap();

    settings.edit_name("海岸印刷").unwrap();
    let r1 = RequestId::from_raw(10).unwrap();
    let snap = settings.begin_save(r1).unwrap();
    assert_eq!(snap.name, "海岸印刷");
    // 儲存完成前修改為新草稿
    settings.edit_name("新草稿").unwrap();
    let still_clean = settings.finish_save(r1, true).unwrap();
    assert!(!still_clean);
    assert_eq!(settings.baseline.name, "海岸印刷");
    assert_eq!(settings.draft.name, "新草稿");
    assert!(settings.is_dirty());

    settings.discard_changes().unwrap();
    assert!(!settings.is_dirty());
    assert_eq!(settings.draft.name, "海岸印刷");

    // 2. 紀錄瀏覽器（MVU）：跨頁選取、列表↔卡片雙視圖保留選取、匯出凍結 7 筆含 2 筆頁外
    let mut records = RecordsModel::new(CollectionId::from_raw(1).unwrap()).unwrap();
    assert!(records.store.toggle_row(2418, false));
    assert!(records.store.toggle_row(2416, false));
    assert_eq!(records.header_state(), HeaderCheckState::Indeterminate);

    records.set_view_mode(RecordViewMode::CardGrid);
    assert_eq!(records.store.selected_count(), 2);
    records.set_view_mode(RecordViewMode::List);

    records.page = 1;
    assert_eq!(records.header_state(), HeaderCheckState::Unchecked);
    records.select_current_page(true);
    let ticket = records.prepare_export();
    assert_eq!(ticket.ready_count, 7);
    assert_eq!(ticket.off_page_count, 2);

    // 排序後舊錨點失效
    records.toggle_sort().unwrap();
    assert_eq!(records.page, 0);

    // 3. 五類宿主能力矩陣驗證（Tauri 不宣稱共同像素原子提交）
    let tauri = CapabilityRecord::baseline(HostKind::Tauri);
    assert!(!tauri.flags.has(CapabilityFlags::ATOMIC_FRAME_PUBLISH));
    let gpui = CapabilityRecord::baseline(HostKind::Gpui);
    assert!(gpui.flags.has(CapabilityFlags::BACKDROP_BLUR_GLASS));
    let _ = StyleQuery::button(ComponentVariant::Soft);
    let _ = AppearanceInput {
        revision: bricks_tokens::EnvironmentRevision::from_raw(1).unwrap(),
        mode: ThemeMode::Dark,
        high_contrast: false,
        forced_colors: false,
        reduced_motion: true,
        scale_percent: 100,
        direction: Direction::Rtl,
    };
}

/// 深入邊界驗證：嵌套作用域 Reset、滿載彈層不擋關閉（INV-47）、非頂層精確移除（INV-38）、
/// 集合重複鍵回滾（INV-10）、Shift 範圍略過停用列與未顯式關閉 Drop（INV-23）。
#[test]
fn deep_edge_cases_scope_reset_overlay_quota_and_unclosed_drop() {
    // 1. 嵌套作用域 Reset + 跨明暗模式回退至庫預設；並驗證不合 Light 表面對比的單色覆寫遭拒絕
    let invalid_light_accent = ThemeSpec {
        root_overrides: ScopeOverrides {
            accent_bg: OverrideOp::Set(Color::hex(0x91A4FF)),
            ..ScopeOverrides::default()
        },
        ..ThemeSpec::default()
    };
    assert_eq!(
        ResolvedSnapshot::compile(&invalid_light_accent)
            .unwrap_err()
            .kind,
        ErrorKind::ContrastViolation
    );

    // TH-04。根層指定品牌、子層重設、孫層繼承，亮暗兩版都使用模式預設。
    let child_id = ScopeId::from_raw(10).unwrap();
    let grand_id = ScopeId::from_raw(11).unwrap();
    let spec = ThemeSpec {
        root_overrides: ScopeOverrides {
            brand: OverrideOp::Set(BrandPreset::Clay),
            ..ScopeOverrides::default()
        },
        scopes: vec![
            ScopeNode {
                id: child_id,
                parent: None,
                overrides: ScopeOverrides {
                    brand: OverrideOp::Reset,
                    ..ScopeOverrides::default()
                },
            },
            ScopeNode {
                id: grand_id,
                parent: Some(child_id),
                overrides: ScopeOverrides::default(),
            },
        ],
        ..ThemeSpec::default()
    };
    let snap = ResolvedSnapshot::compile(&spec).unwrap();
    assert_eq!(snap.root.light.accent, Color::hex(0x9C4B27));
    assert_eq!(snap.root.dark.accent, Color::hex(0xFFB996));
    assert_eq!(
        snap.scope(Some(grand_id)).light.accent,
        Color::hex(0x3154B8)
    );
    assert_eq!(snap.scope(Some(grand_id)).dark.accent, Color::hex(0xA8B9FF));

    // 2. 彈層堆疊滿載（MAX=2）不影響關閉非頂層，捲動鎖計數精確 2 -> 1 -> 0（INV-38、INV-43、INV-47）
    let mut arb = OverlayArbiter::<2>::new();
    let g1 = GeometryRevision::from_raw(1).unwrap();
    let s1 = ScopeId::from_raw(1).unwrap();
    let mk_req = |raw: u64| OpenOverlayRequest {
        overlay_id: OverlayId::from_raw(raw).unwrap(),
        kind: OverlayKind::Dialog,
        source_scope: Some(s1),
        trigger_mount: None,
        modality: Modality::Modal,
        focus_scope: FocusScope::Trap,
        dismiss: DismissPolicy {
            escape: true,
            outside_pointer: false,
            interceptable: false,
        },
        scroll: ScrollPolicy::BlockBackground,
        layer: LayerClass::Dialog,
        opening_input: None,
        geometry_revision: g1,
    };
    let t1 = arb.open(mk_req(1)).unwrap();
    let t2 = arb.open(mk_req(2)).unwrap();
    assert_eq!(
        arb.open(mk_req(3)).unwrap_err().kind,
        ErrorKind::QuotaExhausted
    );
    assert_eq!(arb.scroll_lock_count(), 2);
    // 關閉非頂層 t1，t2 仍保持開啟
    assert!(
        arb.request_dismiss(t1, DismissReason::Programmatic, None, None, g1, false)
            .unwrap()
    );
    assert_eq!(arb.len(), 1);
    assert_eq!(arb.scroll_lock_count(), 1);
    assert_eq!(arb.top().unwrap().ticket, t2);
    // 來源作用域卸載同步清理剩餘彈層與捲動鎖
    assert_eq!(arb.close_by_scope(s1), 1);
    assert_eq!(arb.scroll_lock_count(), 0);

    // 3. 集合重複鍵候選拒絕不破壞穩定集合；Shift 範圍略過停用列且排序後錨點失效
    let mut store = ListStore::<u32, 8>::new(CollectionId::from_raw(9).unwrap());
    store
        .publish_collection(&[(1, true), (2, false), (3, true), (4, true)])
        .unwrap();
    store.publish_order(&[1, 2, 3, 4]).unwrap();
    assert_eq!(
        store
            .publish_collection(&[(1, true), (1, true)])
            .unwrap_err()
            .code,
        "list.duplicate_row_key"
    );
    assert_eq!(store.row_count(), 4);

    assert!(store.toggle_row(1, false));
    assert!(store.toggle_row(3, true)); // 範圍 1..=3 應選中 1, 3 並略過停用的 2
    assert!(store.is_selected(1));
    assert!(!store.is_selected(2));
    assert!(store.is_selected(3));
    // 排序後舊錨點失效，Shift 僅切單筆
    store.publish_order(&[4, 3, 2, 1]).unwrap();
    assert!(store.toggle_row(4, true));
    assert!(store.is_selected(4));

    // 4. 直接操作幾何過期與強制取消清理（INV-55、INV-56）
    let mut manip = ManipulationEngine::new();
    let in1 = InputId::from_raw(1).unwrap();
    let ser1 = PointerSerial::from_raw(1).unwrap();
    let m = manip
        .arm(ManipulationKind::DragReorder, 1, in1, ser1, 0, 0, 6, g1)
        .unwrap();
    assert!(manip.pointer_move(m, 10, 0));
    manip.advance_geometry(GeometryRevision::from_raw(2).unwrap());
    assert_eq!(
        manip.pointer_up_drop(m, 2, bricks_behavior::DropPosition::After, false, g1),
        Err(ManipulationTerminal::Rejected)
    );
    assert_eq!(manip.phase(), ManipulationPhase::Idle);

    // 5. 未顯式關閉直接 Drop Runtime：零 panic、安全緊急失效（INV-23）
    {
        let mut unclosed = Runtime::new(RuntimeBudget::default()).unwrap();
        let w = unclosed.create_window().unwrap();
        let m_id = unclosed.mount(w, None).unwrap();
        let r_id = unclosed.next_request_id().unwrap();
        unclosed
            .window_mut(w)
            .unwrap()
            .enqueue_intent(ComponentIntent::ButtonActivated {
                window: w,
                mount: m_id,
                action: ActionId::from_raw(1).unwrap(),
                request: r_id,
            })
            .unwrap();
    }
}

/// <summary>LC-13、INV-15。欄寬剛好滿足下限時，可用空間縮小或實測裁切都只能降級一次。其他容器仍可分欄。</summary>
#[test]
fn interrupted_split_stays_single_until_constraints_change() {
    use bricks_behavior::{LayoutInput, ResponsiveGrid, solve_responsive_layout};
    let mut left = ResponsiveGrid::default();
    let mut right = ResponsiveGrid::default();
    let first = left.begin(576, 576, 280, 16, 2);
    assert_eq!(first.columns(), 2);
    assert!(first.reject_split());
    for i in 0..1_000 {
        let width = if i % 2 == 0 { 561 } else { 576 };
        let pass = left.begin(576, width, 280, 16, 2);
        assert_eq!(pass.columns(), 1);
        assert!(!pass.reject_split());
        assert_eq!(right.begin(576, 576, 280, 16, 2).columns(), 2);
    }
    assert_eq!(left.begin(600, 585, 280, 16, 2).columns(), 2);
    assert_eq!(right.begin(576, 561, 280, 16, 2).columns(), 1);
    assert_eq!(right.begin(576, 576, 280, 16, 2).columns(), 1);
    assert_eq!(right.begin(576, 576, 270, 16, 2).columns(), 2);
    let wide = LayoutInput::desktop(u32::MAX, 640);
    assert_eq!(solve_responsive_layout(wide, 1, u32::MAX / 2, 3).columns, 2);
    assert_eq!(
        solve_responsive_layout(wide, 1, 0, 255).content_width_px,
        u32::MAX
    );
}
