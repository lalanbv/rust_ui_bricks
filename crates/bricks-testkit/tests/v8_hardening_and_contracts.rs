//! Rust UI Bricks V8 全鏈路安全加固、邊界回歸與新引擎契約驗收測試。
//!
//! 覆蓋本次深度稽核發現並修補之全部高風險漏洞、邊界溢位、生命週期洩漏與 V8 新增基礎契約：
//! 1. `bricks-tokens`：sRGB LUT、Color 跨引擎轉換、SVG XSS/XXE/SSRF 防護、PNG IHDR 防炸彈、極端表面自訂色收斂、41 組 WCAG 對比。
//! 2. `bricks-resolve`：線性 JSON 效能與 `\u+041` 拒絕、分模式 `lightAccent`/`darkAccent` 與 `.bricks.json` 序列化往復、TH-05 父層覆寫繼承、DTCG 嚴格檢查、二進位快照多分支循環 DFS 與 `address_str==0` 拒絕、兩階段發布器。
//! 3. `bricks-behavior`：Combobox 縮表不 panic 與失焦解組字鎖、Tree 前序延遲載入、Form 驗證票防重放與動態卸除、cmdk/Layout Top-K 不截斷、Runtime 視窗槽位回收、Overlay 模態屏障與捲動策略、FocusManager、ShortcutRouter、ResponsivePlan、UndoRedoStack。
//! 4. `bricks-list-data`：墓碑表滿載 INV-31 下界保護、分離選取自動清理、虛擬視口邊界精準度與動態插刪列、TableEngine ↔ ColumnLayoutEngine 同步。
//! 5. `bricks-components` & `bricks-adapters`：89 種零孤兒註冊表、A11yNodeSnapshot、能力矩陣無矛盾、SettingsPresenter/RecordsModel 修正、GTK4 滿表恢復、Tauri 恢復期基準 Ack 與竄改降級、iced 跨掛載獨立序號、GPUI Unicode 換行攔截。

use bricks_adapters::{
    EcosystemBridge,
    egui::EguiAdapter,
    gpui::{GpuiAdapter, GpuiEntityToken, TextShapeRoute},
    gtk4::Gtk4Adapter,
    iced::{ActivationSource, IcedAdapter},
    plan_component_for_host, project_a11y_node,
    tauri::{
        BridgeMessageHeader, HandshakeRequest, TAURI_PROTOCOL_MAJOR, TAURI_PROTOCOL_MINOR,
        TauriBridge, TauriBridgePhase,
    },
};
use bricks_behavior::{
    ActionSlot, BlockKind, Breakpoint, CalendarEngine, CalendarMode, CivilDate, ComboboxDecision,
    ComboboxEngine, ComboboxOption, CommandItemRef, CommandPaletteEngine, DismissPolicy,
    DismissReason, DropRejectionReason, DropzoneConfig, DropzoneEngine, EXT_PNG, EXT_SVG,
    FieldOwnership, FieldValidationState, FocusManager, FocusModality, FocusScope, FormEngine,
    InfiniteScrollEngine, KeyModifiers, LayerClass, LayoutInput, LayoutPreset, ManipulationEngine,
    ManipulationKind, ManipulationTerminal, Modality, MotionTimeline, NumberFlowEngine,
    OpenOverlayRequest, OtpEngine, OtpPattern, OverlayArbiter, OverlayKind, PullRefreshEngine,
    RangeSliderEngine, RankedCommand, RateEngine, Runtime, RuntimeBudget, ScrollPolicy,
    ScrollbarModel, SeatMapEngine, SeatState, SeatTier, SegmentedEngine, ShortcutContext,
    ShortcutKey, ShortcutRouter, ShortcutScope, SonnerEngine, SplitConstraints, StepperEngine,
    SwipeCellEngine, TagInputEngine, TimePickerEngine, ToastQueue, ToastTone, TransferEngine,
    TransferPane, TreeCheckState, TreeEngine, TreeNavKey, UndoRedoStack, ZoneLayoutEngine,
    ZoneSlot, snap_slider_value, solve_responsive_layout, solve_split_pane,
};
use bricks_components::{
    A11yRole, A11yStateFlags, CapabilityRecord, ComponentKind, EcosystemHost, FallbackStrategy,
    HostKind, HostSupportLevel, InfiniteScrollSpec, LivePoliteness,
    apps::{FIELD_STATION, RECORD_FIXTURES, RecordsModel, SettingsPresenter},
    descriptor_of, evaluate_host_support,
};
use bricks_list_data::{
    ColumnDef, ColumnLayoutEngine, ColumnPin, ListNavKey, ListStore, TableEngine,
    VariableVirtualViewport, compensate_scroll_on_remove, compute_virtual_range,
};
use bricks_resolve::{
    CatalogCoveragePolicy, CatalogVersion, ComponentVariant, Decimal, OverrideOp, PublishHealth,
    ResolvedSnapshot, ScopeNode, ScopeOverrides, Sha256, StyleQuery, ThemePublisher, ThemeSpec,
    import_dtcg_2025_10, parse_and_compile_bricks_theme_json, parse_bricks_theme_json,
    serialize_bricks_theme_json,
};
use bricks_tokens::{
    ActionId, BrandPreset, CollectionId, CollectionRevision, Color, CommandId, ContrastThreshold,
    CustomColorSeed, Direction, EnvironmentRevision, ErrorKind, FieldKey, GeometryRevision,
    IconSize, IdAllocator, ImageFormat, MotionPreset, MountId, OverlayId, PublicationId, RequestId,
    ScopeId, SemanticIcon, SemanticPalette, SurfaceStyle, TextRoleSpec, ThemeMode, TypographyRole,
    WindowId, derive_custom_palette, validate_image_asset,
};

#[test]
fn tokens_lut_svg_hardening_png_bomb_and_extreme_custom_surface_convergence() {
    // 1. 驗證全部 36 色盤通過擴充後的 41 組 WCAG 2.2 對比（1,476 對）
    for brand in BrandPreset::ALL {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let pal = SemanticPalette::preset(brand, mode);
            pal.validate_contrast()
                .unwrap_or_else(|e| panic!("failed {brand:?}/{mode:?}: {e}"));
        }
    }

    // 2. Color 0GC 跨引擎轉換與雙層合成驗算
    let c = Color::rgba(0x31, 0x54, 0xB8, 0xCC);
    let (buf, len) = c.to_hex_buf();
    assert_eq!(&buf[..len], b"#3154B8CC");
    assert_eq!(c.to_rgba_u8(), [0x31, 0x54, 0xB8, 0xCC]);
    assert!(c.to_linear_f32()[2] > c.to_linear_f32()[0]);
    assert_eq!(
        Color::WHITE.meets_contrast_over_layers(
            Color::rgba(16, 24, 40, 230),
            Color::WHITE,
            ContrastThreshold::Text,
        ),
        Some(true)
    );

    // 3. SVG XSS / XXE / SSRF 全變體攔截
    let attacks: [&[u8]; 8] = [
        br#"<svg onload = "alert(1)"></svg>"#,
        br#"<svg onfocus="alert(1)"></svg>"#,
        br#"<svg><animate attributeName="href" to="javascript:alert(1)"/></svg>"#,
        br#"<svg><a href="&#106;avascript:alert(1)"></a></svg>"#,
        br#"<!DOCTYPE svg [<!ENTITY xxe SYSTEM "file:///etc/passwd">]><svg>&xxe;</svg>"#,
        br#"<svg><image href="https://evil.example/track.png"/></svg>"#,
        br#"<svg><style>body{background:url(https://evil.example)}</style></svg>"#,
        br#"<svgfoo></svgfoo>"#,
    ];
    for payload in attacks {
        assert!(
            validate_image_asset(payload, 8192).is_err(),
            "attack must be rejected: {:?}",
            core::str::from_utf8(payload)
        );
    }
    // 合法含 xmlns 與本機 #id 片段引用必須放行
    let safe_svg = br##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg"><defs><g id="i"/></defs><use href="#i"/></svg>"##;
    assert_eq!(
        validate_image_asset(safe_svg, 4096),
        Ok(ImageFormat::SafeSvg)
    );

    // 4. PNG IHDR 超大尺寸解壓炸彈攔截
    let mut bomb_png = [0u8; 24];
    bomb_png[0..8].copy_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    bomb_png[12..16].copy_from_slice(b"IHDR");
    bomb_png[16..20].copy_from_slice(&20_000u32.to_be_bytes());
    bomb_png[20..24].copy_from_slice(&20_000u32.to_be_bytes());
    assert_eq!(
        validate_image_asset(&bomb_png, 4096).unwrap_err().kind,
        ErrorKind::LimitExceeded
    );

    // 5. 極端反相自訂紙面／表面（Light 傳深黑卡面、Dark 傳純白卡面）在 auto_adjust: true 下全合格
    let dark_in_light = CustomColorSeed {
        accent: Color::hex(0xFF00FF),
        secondary: Some(Color::hex(0x00FFFF)),
        paper: Some(Color::hex(0x080A10)),
        surface: Some(Color::hex(0x101420)),
        auto_adjust: true,
    };
    assert!(derive_custom_palette(dark_in_light, ThemeMode::Light).is_ok());
    let light_in_dark = CustomColorSeed {
        accent: Color::hex(0xFFFF00),
        secondary: None,
        paper: Some(Color::hex(0xF8FAFC)),
        surface: Some(Color::WHITE),
        auto_adjust: true,
    };
    assert!(derive_custom_palette(light_in_dark, ThemeMode::Dark).is_ok());

    // 6. Visual tokens：字體縮放、圖示 RTL 鏡射與動效 reduced_motion
    let scaled_body = TextRoleSpec::for_role(TypographyRole::Body).scaled(150);
    assert_eq!(scaled_body.base.size_px, 21);
    assert!(SemanticIcon::ArrowForward.should_mirror(Direction::Rtl));
    assert!(!SemanticIcon::Check.should_mirror(Direction::Rtl));
    assert_eq!(IconSize::Md.scaled_px(150), 30);
    assert_eq!(
        bricks_tokens::MotionSpec::for_preset(MotionPreset::Standard).effective_duration_ms(true),
        0
    );

    // 7. IdAllocator::next_id 泛型介面
    let mut alloc = IdAllocator::new();
    let w: WindowId = alloc.next_id().unwrap();
    assert_eq!(w.raw(), 1);
}

#[test]
fn resolve_json_mode_accents_th05_dtcg_and_two_phase_publisher() {
    // 1. 拒絕 \u+041 與重複背景別名；修復 image 預設 opacity=100/focalY=50
    let bad_escape = br#"{"format":"bricks-theme","formatVersion":1,"id":"\u+041bc"}"#;
    assert!(parse_bricks_theme_json(bad_escape).is_err());

    let img_json = br##"{
        "format": "bricks-theme",
        "formatVersion": 1,
        "id": "v8.image-defaults",
        "lightAccent": "#1E3A8A",
        "darkAccent": "#93C5FD",
        "background": { "kind": "image", "assetId": 42 }
    }"##;
    let (hdr, snap) = parse_and_compile_bricks_theme_json(img_json).unwrap();
    assert_eq!(snap.root.light.accent, Color::hex(0x1E3A8A));
    assert_eq!(snap.root.dark.accent, Color::hex(0x93C5FD));
    match hdr.spec.default_background {
        Some(bricks_tokens::BackgroundSpec::Image(img)) => {
            assert_eq!(img.opacity_pct, 100);
            assert_eq!(img.focal_y_pct, 50);
        }
        other => panic!("unexpected bg: {other:?}"),
    }

    // 序列化往復一致性
    let re_json = serialize_bricks_theme_json(&hdr.id, &hdr.spec).unwrap();
    let re_parsed = parse_bricks_theme_json(re_json.as_bytes()).unwrap();
    assert_eq!(re_parsed.id, "v8.image-defaults");

    // 2. TH-05：子層換品牌但保留 accent Inherit 時，不得抹除父層明確 Set 的強調色
    let parent_sc = ScopeId::from_raw(10).unwrap();
    let child_sc = ScopeId::from_raw(11).unwrap();
    let th05_spec = ThemeSpec {
        scopes: vec![
            ScopeNode {
                id: parent_sc,
                parent: None,
                overrides: ScopeOverrides {
                    light_accent_bg: OverrideOp::Set(Color::hex(0x1E3A8A)),
                    dark_accent_bg: OverrideOp::Set(Color::hex(0x93C5FD)),
                    ..ScopeOverrides::default()
                },
            },
            ScopeNode {
                id: child_sc,
                parent: Some(parent_sc),
                overrides: ScopeOverrides {
                    brand: OverrideOp::Set(BrandPreset::Sage),
                    ..ScopeOverrides::default()
                },
            },
        ],
        ..ThemeSpec::default()
    };
    let th05_snap = ResolvedSnapshot::compile(&th05_spec).unwrap();
    assert_eq!(
        th05_snap.try_scope(child_sc).unwrap().light.accent,
        Color::hex(0x1E3A8A)
    );
    assert_eq!(
        th05_snap.try_scope(child_sc).unwrap().dark.accent,
        Color::hex(0x93C5FD)
    );
    assert!(
        th05_snap
            .try_scope(ScopeId::from_raw(999).unwrap())
            .is_none()
    );

    // 3. Decimal 嚴格拒空白與數值排序、DTCG 拒絕 "12 px" 與非字串 $description
    assert!(Decimal::parse_decimal_str("12 ").is_err());
    assert!(
        Decimal::parse_decimal_str("1.5").unwrap() > Decimal::parse_decimal_str("1.25").unwrap()
    );
    let bad_dtcg_ws = br#"{"spacing":{"$type":"dimension","sm":{"$value":"12 px"}}}"#;
    assert!(import_dtcg_2025_10(bad_dtcg_ws).is_err());
    let bad_dtcg_desc = br##"{"c":{"$type":"color","$description":123,"a":{"$value":"#112233"}}}"##;
    assert!(import_dtcg_2025_10(bad_dtcg_desc).is_err());

    // 4. ThemePublisher 兩階段準備／提交、視覺變更 publish_appearance 與 forced_colors 邊框保證
    let mut pub_ctrl = ThemePublisher::new(&ThemeSpec::default()).unwrap();
    let prep = pub_ctrl
        .prepare_spec(&ThemeSpec {
            default_brand: BrandPreset::Frost,
            default_surface: SurfaceStyle::Bento,
            ..ThemeSpec::default()
        })
        .unwrap();
    assert!(pub_ctrl.has_pending_preparation());
    let p2 = pub_ctrl.commit_prepared(prep).unwrap();
    assert!(!pub_ctrl.has_pending_preparation());

    let mut forced = pub_ctrl.current().appearance;
    forced.forced_colors = true;
    forced.reduced_motion = true;
    let (p3, _) = pub_ctrl.publish_appearance(forced).unwrap();
    assert!(p3 > p2);
    assert_eq!(pub_ctrl.health(), PublishHealth::Healthy);
    let btn = pub_ctrl
        .current()
        .query_button(StyleQuery::button(ComponentVariant::Primary));
    assert!(btn.border.is_some()); // 強制色下 Primary 按鈕必具顯式邊框
    assert_eq!(
        pub_ctrl
            .current()
            .query_motion(MotionPreset::Overlay)
            .duration_ms,
        0
    );

    // Sha256::to_hex_bytes 0GC 驗證
    let digest = Sha256::digest(b"abc");
    let hex_bytes = Sha256::to_hex_bytes(&digest);
    assert_eq!(&hex_bytes[..8], b"ba7816bf");
}

#[test]
fn behavior_hardening_fixes_and_four_new_v8_engines() {
    // 1. Combobox 候選清單縮減不 panic + blur 解除 IME 組字鎖
    let mut cb = ComboboxEngine::new(1);
    let opts3 = [
        ComboboxOption {
            id: 1,
            label: "A",
            secondary: "",
            enabled: true,
        },
        ComboboxOption {
            id: 2,
            label: "B",
            secondary: "",
            enabled: true,
        },
        ComboboxOption {
            id: 3,
            label: "C",
            secondary: "",
            enabled: true,
        },
    ];
    assert_eq!(
        cb.move_active(&opts3, false),
        ComboboxDecision::MovedActive(2)
    );
    // 候選縮為 1 項後按 Up 不得越界 panic
    assert_eq!(
        cb.move_active(&opts3[..1], false),
        ComboboxDecision::MovedActive(0)
    );
    cb.set_composing(true);
    let _ = cb.blur();
    assert_eq!(cb.on_edit(), ComboboxDecision::Opened); // 已解除組字鎖

    // 2. TreeEngine 非末位父節點延遲載入維持嚴格前序 + 父節點重算三態 + 失敗可恢復
    let mut tree = TreeEngine::<16>::new(false);
    let root = tree.push_node(1, None, false, false).unwrap();
    let lazy_first = tree.push_node(2, Some(root), false, true).unwrap();
    let sibling_after = tree.push_node(3, Some(root), false, false).unwrap();
    let _ = tree.set_expanded(root, true, None).unwrap();
    let _ = tree.toggle_check(lazy_first).unwrap();
    assert_eq!(
        tree.node(lazy_first).unwrap().checked,
        TreeCheckState::Checked
    );
    let r1 = RequestId::from_raw(1).unwrap();
    let r2 = RequestId::from_raw(2).unwrap();
    assert!(tree.set_expanded(lazy_first, true, Some(r1)).unwrap());
    assert!(tree.fail_lazy_load(lazy_first, r1));
    assert!(tree.set_expanded(lazy_first, true, Some(r2)).unwrap());
    assert!(tree.complete_lazy_load(lazy_first, r2, &[20, 21]).unwrap());
    // 新子節點插入於 lazy_first 與 sibling_after 之間，維持前序佈局
    assert_eq!(tree.node(lazy_first + 1).unwrap().id, 20);
    assert_eq!(tree.node(lazy_first + 2).unwrap().id, 21);
    assert_eq!(tree.node(lazy_first + 3).unwrap().id, 3);
    // 原本 Checked 的 lazy_first 在載入 Unchecked 子項後重算為 Unchecked
    assert_eq!(
        tree.node(lazy_first).unwrap().checked,
        TreeCheckState::Unchecked
    );
    assert_eq!(tree.handle_key(TreeNavKey::End), Some(sibling_after + 2));

    // 3. FormEngine 驗證票單次消耗防重放、bump_rules 清 Validating、動態卸除欄位
    let m_form = MountId::from_raw(1).unwrap();
    let m_f1 = MountId::from_raw(2).unwrap();
    let f1 = FieldKey::from_raw(1).unwrap();
    let mut form = FormEngine::<4>::new(m_form);
    form.register_field(f1, m_f1, FieldOwnership::Local, true)
        .unwrap();
    let t = form.begin_field_validation(f1, r1).unwrap();
    assert!(
        form.begin_submission(ActionId::from_raw(1).unwrap(), r1)
            .is_err()
    ); // Validating 阻擋提交
    assert!(form.apply_validation(t, FieldValidationState::Valid));
    // 重放同一票據必須拒絕
    assert!(!form.apply_validation(
        t,
        FieldValidationState::Error {
            code: "replay",
            external: false
        }
    ));
    let _ = form.begin_field_validation(f1, r2).unwrap();
    form.bump_rules();
    assert!(!form.has_validating_fields());
    assert!(form.unregister_field(f1));
    assert_eq!(form.field_count(), 0);

    // 4. CommandPaletteEngine Top-K 不因緩衝滿而丟失後方精確高分項
    let mut cmdk = CommandPaletteEngine::<4>::new();
    cmdk.open();
    let items = [
        CommandItemRef {
            id: CommandId::from_raw(1).unwrap(),
            group_id: 1,
            page_id: 0,
            label: "a_long_prefix_save_file_zzz",
            keywords: "",
            disabled: false,
        },
        CommandItemRef {
            id: CommandId::from_raw(2).unwrap(),
            group_id: 1,
            page_id: 0,
            label: "another_item_save_something",
            keywords: "",
            disabled: false,
        },
        CommandItemRef {
            id: CommandId::from_raw(3).unwrap(),
            group_id: 1,
            page_id: 0,
            label: "save",
            keywords: "",
            disabled: false,
        },
    ];
    let mut top1 = [RankedCommand::EMPTY; 1];
    assert_eq!(cmdk.filter_and_rank("save", &items, &mut top1), 1);
    assert_eq!(top1[0].id, CommandId::from_raw(3).unwrap()); // 精確匹配位於尾部仍穩居第 1

    // 5. Runtime 視窗槽位回收（反覆開閉不洩漏配額）
    let mut rt = Runtime::new(RuntimeBudget {
        max_windows: 2,
        ..RuntimeBudget::default()
    })
    .unwrap();
    let w1 = rt.create_window().unwrap();
    let w2 = rt.create_window().unwrap();
    assert!(rt.create_window().is_err());
    rt.window_mut(w1).unwrap().finish_close();
    let w3 = rt.create_window().unwrap();
    assert!(w3 > w2); // 新 WindowId 永不重用舊 ID，但底層槽位零配置回收
    rt.finish_shutdown(None);

    // 6. OverlayArbiter 模態屏障與捲動自動關閉
    let mut arb = OverlayArbiter::<4>::new();
    let g1 = GeometryRevision::from_raw(1).unwrap();
    let t_pop = arb
        .open(OpenOverlayRequest {
            overlay_id: OverlayId::from_raw(1).unwrap(),
            kind: OverlayKind::Popover,
            source_scope: None,
            trigger_mount: None,
            modality: Modality::NonModal,
            focus_scope: FocusScope::RestoreOnly,
            dismiss: DismissPolicy {
                escape: true,
                outside_pointer: true,
                interceptable: false,
            },
            scroll: ScrollPolicy::CloseOnScroll,
            layer: LayerClass::Popover,
            opening_input: None,
            geometry_revision: g1,
        })
        .unwrap();
    let _t_modal = arb
        .open(OpenOverlayRequest {
            overlay_id: OverlayId::from_raw(2).unwrap(),
            kind: OverlayKind::Dialog,
            source_scope: None,
            trigger_mount: None,
            modality: Modality::Modal,
            focus_scope: FocusScope::Trap,
            dismiss: DismissPolicy {
                escape: true,
                outside_pointer: true,
                interceptable: false,
            },
            scroll: ScrollPolicy::BlockBackground,
            layer: LayerClass::Dialog,
            opening_input: None,
            geometry_revision: g1,
        })
        .unwrap();
    // 上方存在 Modal 時，不得透過 Escape 關閉底層 Popover
    assert!(
        !arb.request_dismiss(t_pop, DismissReason::Escape, None, None, g1, false)
            .unwrap()
    );
    assert_eq!(arb.on_scroll(), (1, 0)); // CloseOnScroll 自動清理 Popover

    // 7. ZoneLayoutEngine pinned 區塊保護與原子 preset
    let mut layout = ZoneLayoutEngine::<4, 8>::new();
    let z1 = layout.add_zone(ZoneSlot::Main, 2, 100, None).unwrap();
    let b1 = layout
        .add_block(z1, BlockKind::MetricKpi, 1, 1, None, None)
        .unwrap();
    layout.set_block_pinned(b1, true).unwrap();
    assert!(layout.remove_zone(z1, None).is_err()); // 含置頂區塊禁止無遷移刪除
    let mut small_layout = ZoneLayoutEngine::<2, 2>::new();
    let sz = small_layout.add_zone(ZoneSlot::Main, 1, 100, None).unwrap();
    assert!(small_layout.apply_preset(LayoutPreset::Workspace).is_err());
    assert!(small_layout.zone(sz).is_some()); // 失敗不破壞既有狀態

    // 8. 補測其餘修補：Calendar O(1)、NumberFlow 右對齊、OTP 全貼、Dropzone 防偽造、SeatMap O(1)、Controls、Manipulation
    let mut cal = CalendarEngine::new(CalendarMode::Single, CivilDate::new(2026, 6, 10).unwrap());
    cal.select(CivilDate::new(2026, 6, 10).unwrap()).unwrap();
    assert_eq!(cal.selected_nights(), None);

    let mut nf = NumberFlowEngine::new(1000, 0);
    nf.set_target(99, 300, false);
    let mut rolls = [bricks_behavior::DigitRollSlot::EMPTY; 24];
    let rc = nf.compute_digit_rolls(false, &mut rolls);
    assert_eq!(rc, 2);
    assert_eq!((rolls[0].from_char, rolls[0].to_char), (b'0', b'9'));
    assert_eq!((rolls[1].from_char, rolls[1].to_char), (b'0', b'9'));

    let mut otp = OtpEngine::<6>::new(6, OtpPattern::Numeric).unwrap();
    otp.focus_slot(3);
    assert!(otp.paste("123-456").completed);
    let mut masked = [0u8; 6];
    otp.write_masked(b'_', &mut masked);
    assert_eq!(&masked, b"123456");

    let mut dz = DropzoneEngine::<4>::new(DropzoneConfig {
        allowed_ext_mask: EXT_PNG | EXT_SVG,
        ..DropzoneConfig::default()
    });
    let png_hdr = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
    // PNG 位元組假冒 SVG 副檔名必須被拒絕
    assert_eq!(
        dz.accept_file(100, EXT_SVG, Some(&png_hdr)),
        Err(DropRejectionReason::InvalidType)
    );
    assert!(dz.accept_file(100, EXT_PNG, Some(&png_hdr)).is_ok());

    let mut sm = SeatMapEngine::<2, 2>::new(1, None);
    sm.configure_seat(0, 0, SeatState::Selected, SeatTier::Window, 500)
        .unwrap();
    assert_eq!(sm.selected_count(), 1);
    assert_eq!(sm.total_fee_cents(), 500);
    assert!(
        sm.configure_seat(0, 1, SeatState::Selected, SeatTier::Window, 500)
            .is_err()
    );

    let mut seg = SegmentedEngine::<3>::new(3, 0).unwrap();
    seg.set_disabled(0, true).unwrap();
    assert_eq!(seg.selected(), 1);

    let mut stp = StepperEngine::new(3, true).unwrap();
    stp.set_disabled(0, true).unwrap();
    assert_eq!(stp.active_step(), 1);

    let mut rate = RateEngine::new(5, false, false).unwrap();
    assert_eq!(rate.select_tenths(30), 30);
    assert_eq!(rate.select_tenths(0), 30); // allow_clear=false 不清回 0

    let mut tp = TimePickerEngine::new(10, 0, 58, true).unwrap();
    tp.step_second(3);
    assert_eq!(tp.second(), 1);

    let rs = RangeSliderEngine::new(-1_000_000_000, 1_500_000_000, 100, 100, 0, 1000).unwrap();
    assert_eq!(rs.range(), (0, 1000));
    assert_eq!(
        snap_slider_value(-1_000_000_000, 1_500_000_000, 100, 50),
        100
    );
    assert_eq!(
        solve_split_pane(
            SplitConstraints {
                total: 100,
                min_first: 20,
                max_first: 80,
                min_second: 20,
                max_second: -50
            },
            50
        ),
        (80, 20)
    );

    let mut tr = TransferEngine::<4>::new();
    tr.add_item(10, TransferPane::Source, false).unwrap();
    let mut ids = [0u64; 4];
    assert_eq!(tr.collect_pane_ids(TransferPane::Source, &mut ids), 1);
    assert!(tr.remove_item(10));

    let mut tags = TagInputEngine::<4>::new(false);
    tags.add_tag("ZeroGC").unwrap();
    assert!(tags.contains_tag("zerogc"));

    let mut sonner = SonnerEngine::<4>::new(3, bricks_behavior::SonnerPosition::BottomRight);
    let sid = sonner.push(0, ToastTone::Info, 3000, true).unwrap();
    sonner.set_expanded(true);
    assert!(sonner.dismiss(sid));
    assert!(!sonner.is_expanded()); // 清空最後通知自動收合

    let mut tq = ToastQueue::<4>::new(2);
    let _ = tq.push(1, 2000).unwrap();
    let mut tq_out = [bricks_behavior::ToastItem {
        id: bricks_tokens::NotificationId::from_raw(1).unwrap(),
        dedupe_key: 0,
        remaining_ms: 0,
        paused: false,
        alive: false,
    }; 4];
    assert_eq!(tq.collect_active(&mut tq_out), 1);

    let pr = PullRefreshEngine::new(80, 80); // max <= threshold 自動校正為 81
    assert!(pr.max_pull_px > pr.threshold_px);
    let mut sw = SwipeCellEngine::<4>::new(80, 30);
    sw.register_row(1).unwrap();
    assert!(sw.unregister_row(1));
    let mut inf = InfiniteScrollEngine::new();
    let rev1 = CollectionRevision::from_raw(1).unwrap();
    assert!(inf.on_reach_threshold(r1, rev1));
    inf.invalidate_revision();
    assert!(inf.on_reach_threshold(r2, rev1));

    let mut mt = MotionTimeline::new(f32::NAN);
    assert!(mt.start(1.0, 100, false).is_ok());

    let mut manip = ManipulationEngine::new();
    let mid = manip
        .arm(
            ManipulationKind::Slider,
            1,
            bricks_tokens::InputId::from_raw(1).unwrap(),
            bricks_tokens::PointerSerial::from_raw(1).unwrap(),
            0,
            0,
            5,
            g1,
        )
        .unwrap();
    assert!(manip.pointer_move(mid, 10, 0));
    assert_eq!(manip.abandon(), Some(ManipulationTerminal::Abandoned));

    // 9. V8 新增四大核心行為引擎（FocusManager / ShortcutRouter / solve_responsive_layout / UndoRedoStack）
    let mut fm = FocusManager::<8, 4>::new();
    let m1 = MountId::from_raw(1).unwrap();
    let m2 = MountId::from_raw(2).unwrap();
    let m_ov = MountId::from_raw(3).unwrap();
    let ov = OverlayId::from_raw(1).unwrap();
    fm.register(m1, None, None, 0, false).unwrap();
    fm.register(m2, None, None, 0, false).unwrap();
    fm.register(m_ov, None, Some(ov), 0, false).unwrap();
    assert!(fm.focus(m2, FocusModality::Keyboard));
    assert!(fm.is_focus_visible(m2));
    assert_eq!(fm.push_trap(ov, None).unwrap(), Some(m_ov));
    assert!(fm.is_inert(m1));
    assert_eq!(fm.step_tab(true), Some(m_ov)); // 嚴格鎖在陷阱內循環
    assert_eq!(fm.pop_trap(ov), Some(m2)); // 關閉陷阱精準還原至觸發掛載 m2

    let mut sr = ShortcutRouter::<8>::new();
    let a_cmdk = ActionId::from_raw(10).unwrap();
    let a_vim = ActionId::from_raw(11).unwrap();
    let a_ov = ActionId::from_raw(12).unwrap();
    sr.register(
        a_cmdk,
        KeyModifiers::META,
        ShortcutKey::Char('k'),
        ShortcutScope::Global,
        true,
        5,
    )
    .unwrap();
    sr.register(
        a_vim,
        KeyModifiers::NONE,
        ShortcutKey::Char('j'),
        ShortcutScope::Global,
        false,
        5,
    )
    .unwrap();
    sr.register(
        a_ov,
        KeyModifiers::NONE,
        ShortcutKey::Escape,
        ShortcutScope::Overlay(ov),
        true,
        10,
    )
    .unwrap();
    // IME 組字期間全部讓出
    assert_eq!(
        sr.resolve(
            KeyModifiers::META,
            ShortcutKey::Char('k'),
            ShortcutContext {
                composing: true,
                ..ShortcutContext::default()
            }
        ),
        None
    );
    // 輸入框內：允許 Cmd+K，抑制單鍵 j
    assert_eq!(
        sr.resolve(
            KeyModifiers::META,
            ShortcutKey::Char('K'),
            ShortcutContext {
                in_editable_input: true,
                ..ShortcutContext::default()
            }
        ),
        Some(a_cmdk)
    );
    assert_eq!(
        sr.resolve(
            KeyModifiers::NONE,
            ShortcutKey::Char('j'),
            ShortcutContext {
                in_editable_input: true,
                ..ShortcutContext::default()
            }
        ),
        None
    );
    // 模態屏障生效：只放行 active_overlay 綁定
    let modal_ctx = ShortcutContext {
        active_overlay: Some(ov),
        modal_barrier: true,
        ..ShortcutContext::default()
    };
    assert_eq!(
        sr.resolve(KeyModifiers::META, ShortcutKey::Char('k'), modal_ctx),
        None
    );
    assert_eq!(
        sr.resolve(KeyModifiers::NONE, ShortcutKey::Escape, modal_ctx),
        Some(a_ov)
    );

    let resp_mobile = solve_responsive_layout(
        LayoutInput {
            viewport_width_px: 420,
            viewport_height_px: 844,
            scale_percent: 100,
            scrollbar_model: ScrollbarModel::Classic,
            classic_scrollbar_width_px: 15,
            has_vertical_overflow: true,
            direction: Direction::Rtl,
        },
        280,
        16,
        4,
    );
    assert_eq!(resp_mobile.breakpoint, Breakpoint::Xs);
    assert_eq!(resp_mobile.content_width_px, 405);
    assert_eq!(resp_mobile.columns, 1);
    assert!(resp_mobile.single_column_degraded);
    assert!(resp_mobile.prefer_bottom_sheet);
    assert!(resp_mobile.rtl);

    let mut hist = UndoRedoStack::<i32, 4>::new(0);
    hist.push(10, 7);
    hist.push(11, 7); // 同 coalesce_key 合併
    hist.push(20, 0);
    assert_eq!(hist.undo_depth(), 2);
    assert_eq!(hist.undo(), Some(11));
    assert_eq!(hist.undo(), Some(0));
    assert_eq!(hist.redo(), Some(11));
    hist.push(99, 0); // 分岔截斷舊 redo 未來
    assert!(!hist.can_redo());
    assert_eq!(hist.current(), Some(99));
}

#[test]
fn list_data_tombstone_floor_viewport_boundaries_and_table_sync() {
    // 1. ListStore 墓碑表超出 MAX_ROWS 後仍嚴格遵守 INV-31（重加同鍵世代嚴格遞增）
    let mut store = ListStore::<u32, 4>::new(CollectionId::from_raw(1).unwrap());
    store
        .publish_collection(&[(1, true), (2, true), (3, true), (4, true)])
        .unwrap();
    assert!(store.toggle_row(1, false));
    // 反覆移除 6 個不同鍵超過 MAX_ROWS=4 墓碑容量
    store
        .publish_collection(&[(5, true), (6, true), (7, true), (8, true)])
        .unwrap();
    store.publish_collection(&[(9, true), (10, true)]).unwrap();
    // 重加最初被選過的鍵 1：其新世代必 > 1，絕不復活舊選取！
    store.publish_collection(&[(1, true), (9, true)]).unwrap();
    assert!(!store.is_selected(1));
    // 尚有空位時新選取不會驅逐分離項。滿載須由應用明確清除後再重試。
    store.publish_order(&[1, 9]).unwrap();
    assert_eq!(store.handle_key(ListNavKey::Home), Some(1));
    assert_eq!(store.handle_key(ListNavKey::Down), Some(9));
    assert_eq!(store.handle_key(ListNavKey::ToggleCurrent), Some(9));
    assert!(store.is_selected(9));
    assert_eq!(store.prepare_action_ticket(&[9]).excluded_detached_count, 1);

    // 2. compute_virtual_range 超過底端絕不反轉；compensate_scroll_on_remove 精準補償
    let vr_past = compute_virtual_range(10, 40, 9_999, 400, 2);
    assert!(vr_past.start_index <= vr_past.end_index_exclusive);
    let vr_zero = compute_virtual_range(10, 40, 0, 0, 2);
    assert_eq!(vr_zero.end_index_exclusive, 0);
    assert_eq!(compensate_scroll_on_remove(200, 40, 1, 2), 120);

    // 3. VariableVirtualViewport 邊界精準度（不把 0px 可見列多算入）與動態插刪列保留實測列高
    let mut vp = VariableVirtualViewport::<16>::new();
    vp.reset_uniform(4, 10).unwrap();
    let rng = vp.compute_range(0, 10, 0);
    assert_eq!((rng.first_visible, rng.last_visible_exclusive), (0, 1)); // 正好貼齊 [0,10) 僅含第 0 列
    let s1 = vp.set_row_height(1, 50, 0).unwrap();
    assert_eq!(s1, 0);
    let _ = vp.insert_row(0, 30, 40).unwrap();
    assert_eq!(vp.len(), 5);
    assert_eq!(vp.row_offset_px(2), 40); // 原第 1 列（高 50）已移至索引 2，頂部 = 30 + 10 = 40
    let _ = vp.remove_row(0, 40).unwrap();
    assert_eq!(vp.len(), 4);
    assert_eq!(vp.total_height_px(), 80); // 10 + 50 + 10 + 10

    // 4. ColumnLayoutEngine 拒絕重複 ID + TableEngine 凍結同步
    let mut cols = ColumnLayoutEngine::<4>::new();
    cols.push_column(ColumnDef {
        id: 1,
        width_px: 100,
        min_width_px: 60,
        max_width_px: 200,
        pin: ColumnPin::None,
        resizable: true,
    })
    .unwrap();
    assert!(
        cols.push_column(ColumnDef {
            id: 1,
            width_px: 100,
            min_width_px: 60,
            max_width_px: 200,
            pin: ColumnPin::None,
            resizable: true
        })
        .is_err()
    );
    let mut tbl = TableEngine::<4, 2>::new(10);
    tbl.register_column(1, true, false, true, ColumnPin::Left)
        .unwrap();
    tbl.sync_pins_to_layout(&mut cols);
    assert_eq!(cols.geometry_of(0).unwrap().pin, ColumnPin::Left);
}

#[test]
fn components_a11y_apps_and_five_adapters_v8_hardening() {
    // 1. 89 種零孤兒註冊表（含 InfiniteScroll）與無矛盾宿主能力矩陣
    let inf_desc = descriptor_of(ComponentKind::InfiniteScroll);
    assert_eq!(inf_desc.id, "bricks.infinite_scroll");
    assert_eq!(inf_desc.engine, Some("InfiniteScrollEngine"));
    let _spec = InfiniteScrollSpec {
        mount: MountId::from_raw(1).unwrap(),
        loading: false,
        has_more: true,
        failed: false,
        loading_label: "載入中",
        exhausted_label: "已無更多",
        retry_label: "重試",
    };

    // 驗證所有 12 組內建宿主檔案在 DataTable 上 support 與 use_paged_fallback 100% 數學一致
    let all_caps = [
        CapabilityRecord::baseline(HostKind::Egui),
        CapabilityRecord::baseline(HostKind::Gtk4),
        CapabilityRecord::baseline(HostKind::Iced),
        CapabilityRecord::baseline(HostKind::Gpui),
        CapabilityRecord::baseline(HostKind::Tauri),
        CapabilityRecord::baseline(HostKind::HeadlessReference),
        CapabilityRecord::baseline(HostKind::CustomNative),
        CapabilityRecord::for_ecosystem(EcosystemHost::Slint),
        CapabilityRecord::for_ecosystem(EcosystemHost::DioxusDesktop),
        CapabilityRecord::for_ecosystem(EcosystemHost::Makepad),
        CapabilityRecord::for_ecosystem(EcosystemHost::Xilem),
        CapabilityRecord::for_ecosystem(EcosystemHost::CustomWgpu),
    ];
    for caps in all_caps {
        let plan =
            plan_component_for_host(ComponentKind::DataTable, caps, SurfaceStyle::Glass, false);
        match plan.support {
            HostSupportLevel::NativeFull => assert!(!plan.use_paged_fallback),
            HostSupportLevel::DegradedSupported(FallbackStrategy::PagedFallback) => {
                assert!(plan.use_paged_fallback)
            }
            _ => panic!("unexpected support: {:?}", plan.support),
        }
    }
    assert_eq!(
        evaluate_host_support(
            ComponentKind::TextField,
            CapabilityRecord::baseline(HostKind::Iced)
        ),
        HostSupportLevel::DegradedSupported(FallbackStrategy::ImeCompositionFallback)
    );

    // 2. 0GC A11yNodeSnapshot 投影
    let m1 = MountId::from_raw(1).unwrap();
    let a11y_alert = project_a11y_node(
        m1,
        ComponentKind::AlertDialog,
        A11yStateFlags::NONE.with(A11yStateFlags::FOCUSED),
        Direction::Rtl,
    );
    assert_eq!(a11y_alert.role, A11yRole::AlertDialog);
    assert_eq!(a11y_alert.live, LivePoliteness::Assertive);
    assert!(a11y_alert.flags.has(A11yStateFlags::MODAL));
    assert_eq!(a11y_alert.direction, Direction::Rtl);

    let eco = EcosystemBridge::for_ecosystem(EcosystemHost::DioxusDesktop);
    let a11y_slider = eco
        .project_a11y(
            m1,
            ComponentKind::Slider,
            A11yStateFlags::NONE,
            Direction::Ltr,
        )
        .with_range(50, 0, 100);
    assert_eq!(a11y_slider.role, A11yRole::Slider);
    assert_eq!(a11y_slider.value_now, Some(50));

    // 3. SettingsPresenter 儲存失敗不洩漏 save_slot Busy；RecordsModel 反向排序顯示與鍵嚴格對齊且 page_size 超界不 panic
    let mut sp = SettingsPresenter::new(
        MountId::from_raw(1).unwrap(),
        MountId::from_raw(2).unwrap(),
        MountId::from_raw(3).unwrap(),
        MountId::from_raw(4).unwrap(),
        ActionId::from_raw(1).unwrap(),
    )
    .unwrap();
    sp.edit_name("新工作室").unwrap();
    sp.form
        .set_external_error(FIELD_STATION, "station.closed")
        .unwrap();
    assert!(sp.begin_save(RequestId::from_raw(1).unwrap()).is_err());
    assert!(!sp.save_slot.is_busy()); // 不得因 begin_submission 失敗而永久卡在 Busy！
    sp.preview_mode(ThemeMode::Dark).unwrap();
    assert_eq!(sp.publisher.current().appearance.mode, ThemeMode::Dark);
    sp.discard_changes().unwrap();
    assert_eq!(sp.publisher.current().appearance.mode, ThemeMode::Light);

    let mut rec_model = RecordsModel::new(CollectionId::from_raw(1).unwrap()).unwrap();
    rec_model.toggle_sort().unwrap();
    let mut page_recs = [RECORD_FIXTURES[0]; 6];
    let cnt = rec_model.current_page_records(&mut page_recs);
    let keys = rec_model.current_page_keys();
    assert_eq!(cnt, 6);
    assert_eq!(page_recs[0].id, keys[0]); // 排序反轉後顯示與選取鍵 100% 同步
    rec_model.page_size = 999; // 故意設極端值，絕不 panic
    let _ = rec_model.header_state();

    // 4. GTK4 滿表單獨占槽切換不死鎖 + 延後錯誤拒絕同 faulty provider
    let mut gtk = Gtk4Adapter::<2>::new();
    let w1 = WindowId::from_raw(1).unwrap();
    let w2 = WindowId::from_raw(2).unwrap();
    let p1 = PublicationId::from_raw(1).unwrap();
    let p2 = PublicationId::from_raw(2).unwrap();
    let p3 = PublicationId::from_raw(3).unwrap();
    let prov1 = gtk.bind_window_publication(w1, p1).unwrap();
    let _prov2 = gtk.bind_window_publication(w2, p2).unwrap();
    // Provider 表已滿（2/2），但 w1 獨占 prov1 -> 切換至 p3 必成功不死鎖
    let prov3 = gtk.bind_window_publication(w1, p3).unwrap();
    assert_ne!(prov3, prov1);
    assert!(gtk.handle_deferred_parse_error(prov3, p3).is_err()); // 禁止回復至同一故障 Provider

    // 5. iced 跨掛載獨立請求序號（不互相誤拒為 stale_request）
    let mut iced = IcedAdapter::try_new(w1).unwrap();
    let mut slot_a = ActionSlot::new(
        MountId::from_raw(10).unwrap(),
        ActionId::from_raw(1).unwrap(),
    );
    let mut slot_b = ActionSlot::new(
        MountId::from_raw(11).unwrap(),
        ActionId::from_raw(2).unwrap(),
    );
    let _ = iced
        .arbitrate_button_activation(
            &mut slot_a,
            w1,
            RequestId::from_raw(5).unwrap(),
            ActivationSource::KeyboardEnterOrSpace,
            false,
            false,
        )
        .unwrap()
        .unwrap();
    // 掛載 B 以較小序號 2 發起合法請求不被掛載 A 的 5 誤傷
    let env_b = iced
        .arbitrate_button_activation(
            &mut slot_b,
            w1,
            RequestId::from_raw(2).unwrap(),
            ActivationSource::AssistivePress,
            false,
            false,
        )
        .unwrap();
    assert!(env_b.is_some());

    // 6. GPUI Unicode 換行攔截 + 禁止 0 世代回呼
    assert_eq!(
        GpuiAdapter::route_text_shaping("line1\u{2028}line2", true).unwrap(),
        TextShapeRoute::MultiLine
    );
    let gpui = GpuiAdapter::try_new(w1).unwrap();
    let bad_tok = GpuiEntityToken {
        window: w1,
        mount: m1,
        entity_generation: 0,
    };
    assert!(!gpui.accepts_entity_callback(bad_tok, bad_tok));

    // 7. TauriBridge §8.5 重載恢復須待基準 Ack 才回 Stable + 竄改自動降級 Degraded + Committing 禁止覆寫
    let mut tauri = TauriBridge::<4>::new(w1, CatalogCoveragePolicy::AllowAdditiveCatalog);
    let env1 = EnvironmentRevision::from_raw(1).unwrap();
    let hs1 = tauri
        .begin_handshake(
            HandshakeRequest {
                protocol_major: TAURI_PROTOCOL_MAJOR,
                protocol_minor: TAURI_PROTOCOL_MINOR,
                frontend_catalog: CatalogVersion::new(1, 0).unwrap(),
                client_challenge: [1u8; 32],
                frontend_has_uncovered_entries: false,
            },
            [2u8; 32],
        )
        .unwrap();
    tauri.prepare_publish(p1, env1).unwrap();
    tauri.mark_committing().unwrap();
    assert!(tauri.prepare_publish(p2, env1).is_err()); // Committing 禁止中途覆蓋
    tauri
        .accept_applied_ack(hs1.page_id, hs1.page_token, p1, env1)
        .unwrap();
    assert_eq!(tauri.stable_pub(), Some((p1, env1)));

    // 頁面重載進入 Recovering -> 重新握手後維持 Recovering 直到基準發布 Ack
    tauri.on_page_load();
    let hs2 = tauri
        .begin_handshake(
            HandshakeRequest {
                protocol_major: TAURI_PROTOCOL_MAJOR,
                protocol_minor: TAURI_PROTOCOL_MINOR,
                frontend_catalog: CatalogVersion::new(1, 0).unwrap(),
                client_challenge: [3u8; 32],
                frontend_has_uncovered_entries: false,
            },
            [4u8; 32],
        )
        .unwrap();
    assert_eq!(tauri.phase(), TauriBridgePhase::Recovering);
    tauri.prepare_publish(p1, env1).unwrap();
    tauri.mark_committing().unwrap();
    tauri
        .accept_applied_ack(hs2.page_id, hs2.page_token, p1, env1)
        .unwrap();
    assert_eq!(tauri.phase(), TauriBridgePhase::Stable);

    // 序列竄改立即降級為 Degraded 並封鎖後續訊息
    let msg1 = br#"{"op":"a"}"#;
    let msg2 = br#"{"op":"b"}"#;
    let hdr1 = BridgeMessageHeader {
        page_id: hs2.page_id,
        page_token: hs2.page_token,
        window_id: w1,
        mount_id: m1,
        sequence: 1,
        payload_hash: Sha256::digest(msg1),
    };
    assert!(tauri.verify_incoming_message(hdr1, msg1).is_ok());
    let hdr_tamper = BridgeMessageHeader {
        payload_hash: Sha256::digest(msg2),
        ..hdr1
    };
    assert!(tauri.verify_incoming_message(hdr_tamper, msg2).is_err());
    assert_eq!(tauri.phase(), TauriBridgePhase::Degraded);
    assert!(tauri.verify_incoming_message(hdr1, msg1).is_err());

    // 8. EguiAdapter 關窗終態拒收過期回呼
    let mut egui = EguiAdapter::<4>::new();
    assert!(egui.accepts_callback(m1));
    egui.close_window();
    assert!(!egui.accepts_callback(m1));
}
