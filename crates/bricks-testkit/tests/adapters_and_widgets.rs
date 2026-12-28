//! 十三庫擴展元件狀態機（Tree / Calendar / Navigation / Mobile Gestures / Fenwick 虛擬視口 / 欄位配置）
//! 與五類官方宿主適配器（egui / GTK4+Relm4 / iced / GPUI / Tauri §8 橋接）全量契約驗收。

#![forbid(unsafe_code)]

use bricks_adapters::{
    HostAdapter,
    egui::EguiAdapter,
    gpui::{GpuiAdapter, GpuiEntityToken, TextShapeRoute, UniformListGuard},
    gtk4::{Gtk4Adapter, Relm4ControllerGuard},
    iced::{ActivationSource, IcedAdapter},
    tauri::{
        BridgeMessageHeader, HandshakeRequest, MessageAccept, TAURI_PROTOCOL_MAJOR,
        TAURI_PROTOCOL_MINOR, TauriBridge, TauriBridgePhase,
    },
};
use bricks_behavior::{
    AccordionEngine, ActionSlot, CalendarEngine, CalendarMode, CalendarNavKey, CivilDate,
    InfiniteScrollEngine, InfiniteScrollPhase, MenuEngine, MenuItemSpec, NavKey, Orientation,
    PullRefreshEngine, PullRefreshPhase, SwipeCellEngine, SwipeSide, TabActivation, TabsEngine,
    ToastQueue, TreeCheckState, TreeEngine, TreeNavKey, days_in_month, is_leap_year,
};
use bricks_components::HostKind;
use bricks_list_data::{ColumnDef, ColumnLayoutEngine, ColumnPin, VariableVirtualViewport};
use bricks_resolve::{
    CatalogCoveragePolicy, CatalogVersion, ComponentVariant, Sha256, StyleQuery, ThemePublisher,
    ThemeSpec,
};
use bricks_tokens::{
    ActionId, CollectionRevision, EnvironmentRevision, ErrorKind, MountId, PublicationId,
    RequestId, ScopeId, SurfaceStyle, WindowId,
};

#[test]
fn tree_engine_cascade_disabled_lazy_load_and_rtl_keyboard() {
    let mut tree = TreeEngine::<16>::new(false);
    let root = tree.push_node(1, None, false, false).unwrap();
    let c1 = tree.push_node(2, Some(root), false, false).unwrap();
    let c2_disabled = tree.push_node(3, Some(root), true, false).unwrap();
    let lazy_branch = tree.push_node(4, None, false, true).unwrap();

    // 展開 root 並以連動核取：停用子節點 c2_disabled 必須保持未核取，c1 被核取，root 變 Checked
    assert!(!tree.set_expanded(root, true, None).unwrap());
    assert_eq!(tree.toggle_check(root).unwrap(), TreeCheckState::Checked);
    assert_eq!(tree.node(c1).unwrap().checked, TreeCheckState::Checked);
    assert_eq!(
        tree.node(c2_disabled).unwrap().checked,
        TreeCheckState::Unchecked
    );

    // 延遲分支展開需帶 RequestId，過期請求被拒絕，正確請求載入且不自動補選新節點（INV-34）
    let r1 = RequestId::from_raw(1).unwrap();
    let r_stale = RequestId::from_raw(99).unwrap();
    assert!(tree.set_expanded(lazy_branch, true, Some(r1)).unwrap());
    assert!(
        !tree
            .complete_lazy_load(lazy_branch, r_stale, &[10, 11])
            .unwrap()
    );
    assert!(tree.complete_lazy_load(lazy_branch, r1, &[10, 11]).unwrap());
    assert_eq!(tree.len(), 6);
    assert_eq!(tree.node(4).unwrap().checked, TreeCheckState::Unchecked);

    // 鍵盤導覽 + RTL 鏡射
    tree.set_rtl(true);
    assert_eq!(tree.handle_key(TreeNavKey::Home), Some(root));
    assert_eq!(tree.handle_key(TreeNavKey::Left), Some(c1)); // RTL: Left = 進入第一個子節點
    assert_eq!(tree.handle_key(TreeNavKey::Right), Some(root)); // RTL: Right = 回到父節點
}

#[test]
fn calendar_engine_proleptic_gregorian_range_bounds_and_42_grid() {
    assert!(is_leap_year(2000));
    assert!(is_leap_year(2024));
    assert!(!is_leap_year(1900));
    assert_eq!(days_in_month(2024, 2), 29);
    assert_eq!(days_in_month(2025, 2), 28);

    // 曆法來回轉換驗證
    let d0 = CivilDate::new(2026, 12, 25).unwrap();
    assert_eq!(CivilDate::from_epoch_days(d0.to_epoch_days()), d0);
    assert_eq!(d0.weekday_sun0(), 5); // 2026-12-25 為星期五

    let mut cal = CalendarEngine::new(CalendarMode::Range, d0);
    cal.min_date = Some(CivilDate::new(2026, 12, 1).unwrap());
    cal.max_date = Some(CivilDate::new(2026, 12, 31).unwrap());
    cal.disabled_weekday_mask = 1 << 0; // 停用星期日

    // 停用日期拒絕選取
    let sunday = CivilDate::new(2026, 12, 27).unwrap();
    assert_eq!(
        cal.select(sunday).unwrap_err().code,
        "calendar.date_disabled"
    );

    // 反向點擊區間自動正序為 [start, end]
    let d20 = CivilDate::new(2026, 12, 20).unwrap(); // 週日 -> 改用 12/21（週一）
    assert!(cal.is_disabled(d20));
    let d21 = CivilDate::new(2026, 12, 21).unwrap();
    let d15 = CivilDate::new(2026, 12, 15).unwrap();
    cal.select(d21).unwrap();
    cal.hover_date = Some(d15);
    let preview_grid = cal.build_month_grid();
    assert_eq!(preview_grid.len(), 42);
    assert!(preview_grid.iter().any(|c| c.date == d15 && c.range_start));
    assert!(preview_grid.iter().any(|c| c.date == d21 && c.range_end));

    cal.select(d15).unwrap();
    assert_eq!(cal.selected_start, Some(d15));
    assert_eq!(cal.selected_end, Some(d21));

    // 鍵盤 PageDown 超出 max_date 自動夾緊
    let after = cal.handle_key(CalendarNavKey::PageDown);
    assert_eq!(after, CivilDate::new(2026, 12, 31).unwrap());
}

#[test]
fn tabs_accordion_menu_and_toast_queue_contracts() {
    // 1. Tabs：手動啟動、跳過停用、RTL 鏡射、關閉作用分頁焦點移至最近可用鄰居
    let mut tabs = TabsEngine::<8>::new(Orientation::Horizontal, TabActivation::Manual);
    tabs.add_tab(1, false, false).unwrap();
    tabs.add_tab(2, true, false).unwrap();
    tabs.add_tab(3, false, true).unwrap();
    tabs.add_tab(4, false, true).unwrap();

    tabs.handle_key(NavKey::Next);
    assert_eq!(tabs.focused_index(), 2); // 跳過停用的索引 1
    assert_eq!(tabs.active_index(), 0); // Manual 模式尚未啟動
    tabs.handle_key(NavKey::Activate);
    assert_eq!(tabs.active_index(), 2);
    assert_eq!(tabs.close_tab(2).unwrap(), Some(3));
    assert_eq!(tabs.active_index(), 3);
    assert!(tabs.close_tab(0).is_err()); // 不可關閉分頁拒絕

    // 2. Accordion：單展且不可全收
    let mut acc = AccordionEngine::<4>::new(false, false);
    acc.add_item(true, false).unwrap();
    acc.add_item(false, false).unwrap();
    assert!(acc.toggle(0).unwrap()); // 不可全收，維持展開
    assert!(acc.toggle(1).unwrap()); // 展開 1 自動收合 0
    assert!(!acc.is_expanded(0));
    assert!(acc.is_expanded(1));

    // 3. Menu：分隔線／停用跳過、前綴搜尋與子選單
    let items = [
        MenuItemSpec {
            id: 1,
            label: "Copy",
            disabled: false,
            separator: false,
            has_submenu: false,
        },
        MenuItemSpec {
            id: 2,
            label: "---",
            disabled: false,
            separator: true,
            has_submenu: false,
        },
        MenuItemSpec {
            id: 3,
            label: "Delete",
            disabled: true,
            separator: false,
            has_submenu: false,
        },
        MenuItemSpec {
            id: 4,
            label: "Export",
            disabled: false,
            separator: false,
            has_submenu: true,
        },
    ];
    let mut menu = MenuEngine::new();
    assert_eq!(menu.move_next(&items), Some(0));
    assert_eq!(menu.move_next(&items), Some(3)); // 跳過分隔線與停用
    assert!(menu.open_submenu(&items));
    assert_eq!(menu.open_submenu_of, Some(3));
    assert_eq!(menu.typeahead(&items, 'c'), Some(0));

    // 4. ToastQueue：去重鍵、最大可見上限淘汰與懸停暫停計時
    let mut toasts = ToastQueue::<4>::new(2);
    let t1 = toasts.push(42, 3000).unwrap();
    let t1_dup = toasts.push(42, 4000).unwrap();
    assert_eq!(t1, t1_dup);
    let t2 = toasts.push(0, 2000).unwrap();
    assert_eq!(toasts.active_count(), 2);
    toasts.set_paused(t2, true);
    assert_eq!(toasts.tick(2500), 0); // t2 暫停、t1 剩 1500
    assert_eq!(toasts.tick(1500), 1); // t1 到期
    assert_eq!(toasts.active_count(), 1);
}

#[test]
fn mobile_gestures_pull_refresh_swipe_cell_and_infinite_scroll() {
    // 1. PullRefresh：非頂部讓出捲動、純整數阻尼、單一在途、過期 RequestId 拒絕
    let mut pr = PullRefreshEngine::new(40, 120);
    assert_eq!(pr.on_pull(100, false), PullRefreshPhase::Idle);
    assert_eq!(pr.on_pull(30, true), PullRefreshPhase::Pulling); // 30*120/150 = 24 < 40
    assert_eq!(pr.on_pull(120, true), PullRefreshPhase::CanRelease); // 120*120/240 = 60 >= 40
    let r1 = RequestId::from_raw(1).unwrap();
    let r_old = RequestId::from_raw(2).unwrap();
    assert!(pr.on_release(r1).unwrap());
    assert!(pr.on_release(r_old).is_err());
    assert!(!pr.complete(r_old));
    assert!(pr.complete(r1));
    assert_eq!(pr.phase, PullRefreshPhase::Complete);

    // 2. SwipeCell：展開 B 自動收合 A
    let mut sw = SwipeCellEngine::<4>::new(80, 36);
    sw.register_row(101).unwrap();
    sw.register_row(102).unwrap();
    assert_eq!(sw.finish_swipe(101, -50).unwrap(), SwipeSide::RightOpen);
    assert_eq!(sw.finish_swipe(102, 45).unwrap(), SwipeSide::LeftOpen);
    assert_eq!(sw.state_of(101).unwrap().side, SwipeSide::Closed);
    assert_eq!(sw.state_of(102).unwrap().offset_px, 80);

    // 3. InfiniteScroll：失敗態需明確重試且核對 CollectionRevision
    let mut inf = InfiniteScrollEngine::new();
    let rev1 = CollectionRevision::from_raw(1).unwrap();
    let rev2 = CollectionRevision::from_raw(2).unwrap();
    let req1 = RequestId::from_raw(1).unwrap();
    let req2 = RequestId::from_raw(2).unwrap();
    assert!(inf.on_reach_threshold(req1, rev1));
    assert!(!inf.on_reach_threshold(req2, rev1)); // 單一在途
    assert!(inf.complete_failure(req1, "net.timeout"));
    assert!(!inf.on_reach_threshold(req2, rev1)); // 失敗態捲動不自動重試
    assert!(inf.retry(req2, rev1));
    assert!(!inf.complete_success(req2, rev2, false)); // 集合版次過期零效果
    assert!(inf.complete_success(req2, rev1, false));
    assert_eq!(inf.phase, InfiniteScrollPhase::Exhausted);
}

#[test]
fn fenwick_variable_virtual_viewport_matches_bruteforce_oracle_and_column_layout() {
    let mut vp = VariableVirtualViewport::<512>::new();
    vp.reset_uniform(256, 40).unwrap();

    // 以暴力累積陣列作為數學 Oracle 比對 Fenwick Tree O(log N) 實作
    let mut oracle = [40u32; 256];
    let mut scroll_top = 800u64;
    for (i, slot) in oracle.iter_mut().enumerate() {
        if i % 5 == 0 {
            let new_h = 28 + ((i as u32 * 13) % 70);
            scroll_top = vp.set_row_height(i, new_h, scroll_top).unwrap();
            *slot = new_h;
        }
    }

    let mut running = 0u64;
    for (i, &h) in oracle.iter().enumerate() {
        assert_eq!(vp.row_offset_px(i), running);
        assert_eq!(vp.find_row_at_offset(running), i);
        assert_eq!(vp.find_row_at_offset(running + u64::from(h) - 1), i);
        running += u64::from(h);
    }
    assert_eq!(vp.total_height_px(), running);

    let r = vp.compute_range(1200, 480, 2);
    assert!(r.render_start <= r.first_visible);
    assert!(r.render_end_exclusive >= r.last_visible_exclusive);
    assert_eq!(
        r.top_spacer_px
            + (vp.row_offset_px(r.render_end_exclusive) - vp.row_offset_px(r.render_start))
            + r.bottom_spacer_px,
        r.total_height_px
    );

    // 視口上方列高增加 30px -> scroll_top 自動增加 30px 維持視覺錨點不跳動
    let before = 1000u64;
    let after = vp.set_row_height(0, oracle[0] + 30, before).unwrap();
    assert_eq!(after, before + 30);

    // 欄位固定與總寬不變拖曳
    let mut cols = ColumnLayoutEngine::<8>::new();
    cols.push_column(ColumnDef {
        id: 1,
        width_px: 120,
        min_width_px: 80,
        max_width_px: 200,
        pin: ColumnPin::Left,
        resizable: true,
    })
    .unwrap();
    cols.push_column(ColumnDef {
        id: 2,
        width_px: 160,
        min_width_px: 100,
        max_width_px: 300,
        pin: ColumnPin::Left,
        resizable: true,
    })
    .unwrap();
    cols.push_column(ColumnDef {
        id: 3,
        width_px: 240,
        min_width_px: 120,
        max_width_px: 400,
        pin: ColumnPin::None,
        resizable: true,
    })
    .unwrap();
    cols.push_column(ColumnDef {
        id: 4,
        width_px: 100,
        min_width_px: 80,
        max_width_px: 160,
        pin: ColumnPin::Right,
        resizable: false,
    })
    .unwrap();

    let total_before = cols.total_width_px();
    assert_eq!(cols.geometry_of(1).unwrap().sticky_offset_px, 120);
    assert_eq!(cols.geometry_of(3).unwrap().sticky_offset_px, 0);
    cols.resize_column(1, 50, true).unwrap();
    assert_eq!(cols.total_width_px(), total_before); // 總寬嚴格不變（TH-39）
}

#[test]
fn five_host_adapters_and_tauri_bridge_protocol_contracts() {
    let win1 = WindowId::from_raw(1).unwrap();
    let win2 = WindowId::from_raw(2).unwrap();
    let m1 = MountId::from_raw(1).unwrap();
    let sc1 = ScopeId::from_raw(1).unwrap();
    let act1 = ActionId::from_raw(1).unwrap();
    let req1 = RequestId::from_raw(1).unwrap();
    let req2 = RequestId::from_raw(2).unwrap();
    let pub1 = PublicationId::from_raw(1).unwrap();
    let pub2 = PublicationId::from_raw(2).unwrap();
    let env1 = EnvironmentRevision::from_raw(1).unwrap();

    // 1. egui: LIFO 作用域堆疊 + 毛玻璃降級為 Flat（E-04）
    let mut egui = EguiAdapter::<4>::new();
    assert_eq!(egui.host_kind(), HostKind::Egui);
    let publisher = ThemePublisher::new(&ThemeSpec {
        default_surface: SurfaceStyle::Glass,
        ..ThemeSpec::default()
    })
    .unwrap();
    egui.push_scope(sc1).unwrap();
    let proj = egui.project_button(
        publisher.current(),
        StyleQuery::button(ComponentVariant::Primary),
    );
    assert_eq!(proj.effective_surface, SurfaceStyle::Flat);
    egui.pop_scope(sc1).unwrap();
    assert_eq!(egui.scope_depth(), 0);

    // 2. GTK4 + Relm4: Provider 參考計數、成對 freeze/thaw、延後錯誤不覆蓋新發布、Relm4 世代守衛（G-01..G-05）
    let mut gtk = Gtk4Adapter::<4>::new();
    let p1_a = gtk.bind_window_publication(win1, pub1).unwrap();
    let p1_b = gtk.bind_window_publication(win2, pub1).unwrap();
    assert_eq!(p1_a, p1_b);
    assert_eq!(gtk.provider_ref_count(p1_a), 2);
    gtk.freeze_notify(win1).unwrap();
    assert!(gtk.close_window(win1).is_err()); // 尚未成對 thaw 不得關窗
    gtk.thaw_notify(win1).unwrap();
    // win1 切換至 pub2；舊 p1 發生延後錯誤只回復仍在用 p1 的 win2，不影響已進 pub2 的 win1（G-04）
    let p2 = gtk.bind_window_publication(win1, pub2).unwrap();
    assert_ne!(p2, p1_a);
    assert_eq!(gtk.handle_deferred_parse_error(p1_a, pub2).unwrap(), 1);
    assert_eq!(gtk.provider_ref_count(p1_a), 0);
    assert_eq!(gtk.provider_ref_count(p2), 2);
    let css = Gtk4Adapter::<4>::generate_scoped_css(publisher.current(), Some(sc1));
    assert!(css.contains(".bricks-scope-1"));

    let mut relm = Relm4ControllerGuard::new(1, m1);
    assert!(relm.accepts(1, m1));
    relm.shutdown_or_detach();
    assert!(!relm.accepts(1, m1));

    // 3. iced: 統一指標/鍵盤啟動守門點，區外放開與模態阻擋不交付（I-02）
    let mut iced = IcedAdapter::new(win1);
    let mut slot = ActionSlot::new(m1, act1);
    assert!(
        iced.arbitrate_button_activation(
            &mut slot,
            win1,
            req1,
            ActivationSource::PointerReleaseOutside,
            false,
            false
        )
        .unwrap()
        .is_none()
    );
    let env = iced
        .arbitrate_button_activation(
            &mut slot,
            win1,
            req1,
            ActivationSource::KeyboardEnterOrSpace,
            false,
            false,
        )
        .unwrap()
        .unwrap();
    assert_eq!(env.action, act1);
    slot.complete(req1);
    iced.close_window();
    assert!(
        iced.arbitrate_button_activation(
            &mut slot,
            win1,
            req2,
            ActivationSource::AssistivePress,
            false,
            false
        )
        .is_err()
    );

    // 4. GPUI: 多行文字防 panic 路由 + 弱實體過濾 + UniformList 失效偵測（P-02/03/05）
    assert_eq!(
        GpuiAdapter::route_text_shaping("hello", true).unwrap(),
        TextShapeRoute::SingleLine
    );
    assert_eq!(
        GpuiAdapter::route_text_shaping("a\nb", true).unwrap(),
        TextShapeRoute::MultiLine
    );
    assert_eq!(
        GpuiAdapter::route_text_shaping("a", false).unwrap(),
        TextShapeRoute::ApprovedFallback
    );
    let mut gpui = GpuiAdapter::new(win1);
    let tok = GpuiEntityToken {
        window: win1,
        mount: m1,
        entity_generation: 7,
    };
    assert!(gpui.accepts_entity_callback(tok, tok));
    gpui.release_window();
    assert!(!gpui.accepts_entity_callback(tok, tok));
    let uguard = UniformListGuard {
        row_height_px: 44,
        env_revision: env1,
        container_width_px: 640,
    };
    assert!(uguard.is_measurement_valid(env1, 640));
    assert!(!uguard.is_measurement_valid(env1, 800));

    // 5. Tauri §8 跨程序協議狀態機
    let mut tauri = TauriBridge::<8>::new(win1, CatalogCoveragePolicy::RequireFullCatalog);
    // 弱熵挑戰拒絕
    assert_eq!(
        tauri
            .begin_handshake(
                HandshakeRequest {
                    protocol_major: TAURI_PROTOCOL_MAJOR,
                    protocol_minor: TAURI_PROTOCOL_MINOR,
                    frontend_catalog: CatalogVersion::new(1, 0).unwrap(),
                    client_challenge: [0u8; 32],
                    frontend_has_uncovered_entries: false,
                },
                [7u8; 32],
            )
            .unwrap_err()
            .kind,
        ErrorKind::ProtocolMismatch
    );
    // RequireFullCatalog 下涵蓋不全直接進 Degraded
    assert_eq!(
        tauri
            .begin_handshake(
                HandshakeRequest {
                    protocol_major: TAURI_PROTOCOL_MAJOR,
                    protocol_minor: TAURI_PROTOCOL_MINOR,
                    frontend_catalog: CatalogVersion::new(1, 0).unwrap(),
                    client_challenge: [3u8; 32],
                    frontend_has_uncovered_entries: true,
                },
                [7u8; 32],
            )
            .unwrap_err()
            .kind,
        ErrorKind::CapabilityUnavailable
    );
    assert_eq!(tauri.phase(), TauriBridgePhase::Degraded);

    // 正常握手 -> Preparing -> Committing -> AppliedAck -> Stable
    let mut tauri_ok = TauriBridge::<8>::new(win1, CatalogCoveragePolicy::AllowAdditiveCatalog);
    let hs = tauri_ok
        .begin_handshake(
            HandshakeRequest {
                protocol_major: TAURI_PROTOCOL_MAJOR,
                protocol_minor: TAURI_PROTOCOL_MINOR,
                frontend_catalog: CatalogVersion::new(1, 1).unwrap(),
                client_challenge: [9u8; 32],
                frontend_has_uncovered_entries: true,
            },
            [11u8; 32],
        )
        .unwrap();
    tauri_ok.prepare_publish(pub1, env1).unwrap();
    tauri_ok.mark_committing().unwrap();
    assert_eq!(tauri_ok.phase(), TauriBridgePhase::Committing);
    tauri_ok
        .accept_applied_ack(hs.page_id, hs.page_token, pub1, env1)
        .unwrap();
    assert_eq!(tauri_ok.phase(), TauriBridgePhase::Stable);

    // sequence + SHA-256 冪等重送與竄改偵測
    let payload = br#"{"action":"save"}"#;
    let hdr = BridgeMessageHeader {
        page_id: hs.page_id,
        page_token: hs.page_token,
        window_id: win1,
        mount_id: m1,
        sequence: 1,
        payload_hash: Sha256::digest(payload),
    };
    assert_eq!(
        tauri_ok.verify_incoming_message(hdr, payload).unwrap(),
        MessageAccept::AcceptedNew
    );
    assert_eq!(
        tauri_ok.verify_incoming_message(hdr, payload).unwrap(),
        MessageAccept::IdempotentReplay
    );
    // 同序列但本文不同 -> 立即偵測竄改拒絕
    let tampered_payload = br#"{"action":"delete"}"#;
    let tampered_hdr = BridgeMessageHeader {
        payload_hash: Sha256::digest(tampered_payload),
        ..hdr
    };
    assert_eq!(
        tauri_ok
            .verify_incoming_message(tampered_hdr, tampered_payload)
            .unwrap_err()
            .code,
        "tauri.sequence_tamper"
    );

    // on_page_load 立即使舊 PageId 失效並進入 Recovering
    tauri_ok.on_page_load();
    assert_eq!(tauri_ok.phase(), TauriBridgePhase::Recovering);
    assert!(tauri_ok.verify_incoming_message(hdr, payload).is_err());

    let manifest = TauriBridge::<8>::build_css_var_manifest(publisher.current());
    assert!(manifest.contains("--bricks-accent:"));
}

/// <summary>LC-22、INV-22。重載期間只安裝原穩定基準。失敗停在降級，另頁重試後才可再發布。</summary>
#[test]
fn recovery_rejects_substituted_baselines() -> Result<(), bricks_tokens::BricksError> {
    use bricks_adapters::tauri::{HandshakeRequest, TauriBridge, TauriBridgePhase as Phase};
    use bricks_resolve::{CatalogCoveragePolicy, CatalogVersion};
    use bricks_tokens::{EnvironmentRevision, PublicationId, WindowId};
    let mut b = TauriBridge::<2>::new(
        WindowId::try_from(1)?,
        CatalogCoveragePolicy::RequireFullCatalog,
    );
    let hello = |n: u8| HandshakeRequest {
        protocol_major: 1,
        protocol_minor: 0,
        frontend_catalog: CatalogVersion { major: 1, minor: 0 },
        client_challenge: [n; 32],
        frontend_has_uncovered_entries: false,
    };
    let first = b.begin_handshake(hello(1), [2; 32])?;
    let p = PublicationId::try_from(3)?;
    let next = PublicationId::try_from(4)?;
    let env = EnvironmentRevision::try_from(5)?;
    b.prepare_publish(p, env)?;
    b.mark_committing()?;
    b.accept_applied_ack(first.page_id, first.page_token, p, env)?;
    b.prepare_publish(next, env)?;
    b.mark_committing()?;
    b.on_page_load();
    let second = b.begin_handshake(hello(3), [4; 32])?;
    assert!(b.prepare_publish(next, env).is_err());
    assert!(
        b.prepare_publish(p, EnvironmentRevision::try_from(6)?)
            .is_err()
    );
    assert_eq!(b.pending_installation(second.page_id), None);
    b.prepare_publish(p, env)?;
    assert!(
        b.accept_applied_ack(second.page_id, second.page_token, p, env)
            .is_err()
    );
    b.mark_committing()?;
    assert!(b.mark_committing().is_err());
    assert_eq!(b.phase(), Phase::Recovering);
    assert!(!b.fail_page(first.page_id));
    assert_eq!(b.pending_installation(second.page_id), Some((p, env)));
    assert!(b.fail_page(second.page_id));
    assert_eq!(b.phase(), Phase::Degraded);
    assert!(
        b.accept_applied_ack(second.page_id, second.page_token, p, env)
            .is_err()
    );
    let third = b.begin_handshake(hello(5), [6; 32])?;
    assert_eq!(b.phase(), Phase::Recovering);
    b.prepare_publish(p, env)?;
    b.mark_committing()?;
    assert!(
        b.accept_applied_ack(second.page_id, second.page_token, p, env)
            .is_err()
    );
    b.accept_applied_ack(third.page_id, third.page_token, p, env)?;
    assert_eq!(b.phase(), Phase::Stable);
    assert_eq!(b.stable_pub(), Some((p, env)));
    assert_eq!(b.pending_installation(third.page_id), None);
    Ok(())
}
