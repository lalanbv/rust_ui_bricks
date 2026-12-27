//! V7 全組件統一註冊表（89 元件 × 10 領域 × 4 分級）、8 組補齊 0GC 狀態機、
//! 多表面統一樣式查詢與跨宿主／生態系統一投影全面驗收測試。

use bricks_adapters::{
    EcosystemBridge, egui::EguiAdapter, gpui::GpuiAdapter, gtk4::Gtk4Adapter, iced::IcedAdapter,
    plan_component_for_host, tauri::TauriBridge,
};
use bricks_behavior::{
    Orientation, PageSlot, PaginationEngine, RangeSliderEngine, RangeThumb, RateEngine,
    SegmentedEngine, SegmentedKey, StepStatus, StepperEngine, TagInputEngine, TimePickerEngine,
    TransferEngine, TransferPane,
};
use bricks_components::{
    AlertDialogSpec, BadgeSpec, ButtonGroupSpec, COMPONENT_REGISTRY, CapabilityRecord, CardSpec,
    ComponentCategory, ComponentKind, ComponentTier, CopyButtonSpec, DividerSpec, EcosystemHost,
    FallbackStrategy, HostKind, HostSupportLevel, HoverCardSpec, KbdSpec, LinkSpec,
    RangeSliderSpec, ScrollAreaSpec, SelectSpec, TagInputSpec, TagSpec, collect_by_category,
    count_in_category, count_in_tier, descriptor_of, evaluate_host_support, find_by_id,
};
use bricks_resolve::{ComponentVariant, ResolvedSnapshot, StyleQuery, ThemePublisher, ThemeSpec};
use bricks_tokens::{
    AppearanceInput, BrandPreset, ContrastThreshold, EnvironmentRevision, MountId, ScopeId,
    SemanticTone, SurfaceStyle, ThemeMode, WindowId,
};

#[test]
fn registry_covers_all_89_components_with_zero_duplicates_and_strict_taxonomy() {
    assert_eq!(COMPONENT_REGISTRY.len(), 89);

    // 1. 驗證所有 ComponentKind 與 id 字串嚴格唯一、命名皆以 "bricks." 開頭且 ARIA 角色非空
    for (i, a) in COMPONENT_REGISTRY.iter().enumerate() {
        assert!(a.id.starts_with("bricks."), "invalid id: {}", a.id);
        assert!(!a.display_name.is_empty());
        assert!(!a.aria_role.is_empty());
        assert!(a.zero_gc_hot_path);
        // 所有 StatefulEngine 皆須標明真實 Rust 狀態機名稱，零孤兒
        if a.tier == ComponentTier::StatefulEngine {
            assert!(
                a.engine.is_some(),
                "StatefulEngine {} missing engine binding",
                a.id
            );
        }
        assert_eq!(descriptor_of(a.kind).id, a.id);
        assert_eq!(find_by_id(a.id).unwrap().kind, a.kind);
        for b in &COMPONENT_REGISTRY[(i + 1)..] {
            assert_ne!(a.kind, b.kind, "duplicate kind: {:?}", a.kind);
            assert_ne!(a.id, b.id, "duplicate id: {}", a.id);
        }
    }

    // 2. 驗證 10 大互斥分類總和精確等於 89（零孤兒引擎）
    let cat_sum: usize = ComponentCategory::ALL
        .iter()
        .map(|&c| count_in_category(c))
        .sum();
    assert_eq!(cat_sum, 89);
    assert_eq!(count_in_category(ComponentCategory::Actions), 7);
    assert_eq!(count_in_category(ComponentCategory::Forms), 16);
    assert_eq!(count_in_category(ComponentCategory::Navigation), 10);
    assert_eq!(count_in_category(ComponentCategory::DataDisplay), 14);
    assert_eq!(count_in_category(ComponentCategory::Overlays), 8);
    assert_eq!(count_in_category(ComponentCategory::Feedback), 4);
    assert_eq!(count_in_category(ComponentCategory::DirectManipulation), 8);
    assert_eq!(count_in_category(ComponentCategory::DateTime), 3);
    assert_eq!(count_in_category(ComponentCategory::LayoutTheme), 8);
    assert_eq!(count_in_category(ComponentCategory::StylizedGame), 11);

    // 3. 驗證 4 層架構分級總和精確等於 89，且逐級精準核對
    assert_eq!(count_in_tier(ComponentTier::CorePrimitive), 20);
    assert_eq!(count_in_tier(ComponentTier::StatefulEngine), 41);
    assert_eq!(count_in_tier(ComponentTier::CompositePattern), 14);
    assert_eq!(count_in_tier(ComponentTier::DomainShowcase), 14);
    let tier_sum = count_in_tier(ComponentTier::CorePrimitive)
        + count_in_tier(ComponentTier::StatefulEngine)
        + count_in_tier(ComponentTier::CompositePattern)
        + count_in_tier(ComponentTier::DomainShowcase);
    assert_eq!(tier_sum, 89);

    // 4. 驗證 0GC 分類收集器
    let mut forms_buf = [ComponentKind::Button; 20];
    let n_forms = collect_by_category(ComponentCategory::Forms, &mut forms_buf);
    assert_eq!(n_forms, 16);
    assert!(forms_buf[..n_forms].contains(&ComponentKind::Select));
    assert!(forms_buf[..n_forms].contains(&ComponentKind::Combobox));
    assert!(forms_buf[..n_forms].contains(&ComponentKind::RangeSlider));

    // 5. 驗證 14 種 V7 新增基礎規格零堆積建構
    let m = MountId::from_raw(1).unwrap();
    let _s1 = SelectSpec {
        mount: m,
        label: "艙等",
        selected_label: Some("經濟艙"),
        placeholder: "請選擇",
        open: false,
        disabled: false,
    };
    let _s2 = RangeSliderSpec {
        mount: m,
        label: "價格區間",
        min: 0,
        max: 10000,
        step: 100,
        start: 1500,
        end: 5000,
        disabled: false,
    };
    let _s3 = TagInputSpec {
        mount: m,
        label: "目的地標籤",
        tags: &["東京", "京都"],
        max_tags: 8,
        placeholder: "新增標籤",
        disabled: false,
    };
    let _s4 = ButtonGroupSpec {
        labels: &["左", "中", "右"],
        active_index: Some(0),
        orientation: Orientation::Horizontal,
        attached: true,
    };
    let _s5 = CopyButtonSpec {
        mount: m,
        label: "複製編號",
        copied_label: "已複製",
        copied: false,
        disabled: false,
    };
    let _s6 = LinkSpec {
        label: "檢視規範",
        external: true,
        underline_always: false,
        disabled: false,
    };
    let _s7 = BadgeSpec {
        label: "直飛",
        tone: SemanticTone::Success,
        count: Some(4),
        dot_only: false,
    };
    let _s8 = TagSpec {
        label: "可退改",
        tone: SemanticTone::Info,
        closable: true,
        disabled: false,
    };
    let _s9 = DividerSpec {
        orientation: Orientation::Horizontal,
        label: Some("或"),
        dashed: false,
    };
    let _s10 = CardSpec {
        title: Some("行程摘要"),
        subtitle: None,
        scope: None,
        surface_override: Some(SurfaceStyle::Bento),
        interactive: false,
    };
    let _s11 = ScrollAreaSpec {
        mount: m,
        horizontal: false,
        vertical: true,
        reserve_gutter: true,
    };
    let _s12 = HoverCardSpec {
        mount: m,
        anchor: m,
        title: "航司資訊",
        open: false,
        open_delay_ms: 200,
        close_delay_ms: 150,
    };
    let _s13 = AlertDialogSpec {
        mount: m,
        scope: None,
        title: "確認退票？",
        description: "退票後座位將釋放",
        cancel_label: "保留",
        confirm_label: "確認退票",
        destructive: true,
    };
    let _s14 = KbdSpec {
        keys: &["⌘", "K"]
    };
}

#[test]
fn eight_v7_control_engines_enforce_bounds_rtl_and_linear_rules() {
    // 1. SegmentedEngine（停用跳過＋RTL 鏡射）
    let mut seg = SegmentedEngine::<4>::new(3, 0).unwrap();
    seg.set_disabled(1, true).unwrap();
    assert!(seg.select(1).is_err());
    assert_eq!(seg.handle_key(SegmentedKey::Next), 2);
    seg.rtl = true;
    assert_eq!(seg.handle_key(SegmentedKey::Next), 0); // RTL Next = Prev 並跳過 1

    // 2. StepperEngine（線性前置檢查＋錯誤阻斷）
    let mut stp = StepperEngine::new(4, true).unwrap();
    assert!(stp.goto(2).is_err()); // 不可跳過未完成之步驟 0/1
    stp.set_error(0, true).unwrap();
    assert_eq!(stp.status_of(0), StepStatus::Error);
    assert!(stp.complete_and_next().is_err());
    stp.set_error(0, false).unwrap();
    assert_eq!(stp.complete_and_next().unwrap(), 1);
    assert_eq!(stp.status_of(0), StepStatus::Completed);
    assert_eq!(stp.completed_count(), 1);

    // 3. PaginationEngine（0GC 省略號視窗與總頁數縮小時自動夾緊）
    let mut pg = PaginationEngine::new(20);
    pg.goto(10);
    let mut slots = [PageSlot::Ellipsis; 11];
    let n = pg.build_slots(&mut slots);
    assert!(n >= 7);
    assert_eq!(slots[0], PageSlot::Page(1));
    assert_eq!(slots[1], PageSlot::Ellipsis);
    assert_eq!(slots[n - 1], PageSlot::Page(20));
    pg.set_total_pages(4);
    assert_eq!(pg.current_page(), 4);

    // 4. RateEngine（半星＋重按清空＋唯讀）
    let mut rate = RateEngine::new(5, true, true).unwrap();
    assert_eq!(rate.select_tenths(35), 35);
    assert_eq!(rate.select_tenths(35), 0); // allow_clear
    assert_eq!(rate.step_key(true), 5);
    rate.readonly = true;
    assert_eq!(rate.step_key(true), 5);

    // 5. TimePickerEngine（12/24 小時制與 0GC 格式化）
    let mut tp = TimePickerEngine::new(14, 30, 5, false).unwrap();
    tp.minute_step = 15;
    tp.step_minute(1);
    let mut tbuf = [0u8; 11];
    let tlen = tp.format_into(&mut tbuf);
    assert_eq!(&tbuf[..tlen], b"02:45 PM");
    tp.toggle_ampm();
    let tlen2 = tp.format_into(&mut tbuf);
    assert_eq!(&tbuf[..tlen2], b"02:45 AM");

    // 6. RangeSliderEngine（雙滑塊非交錯＋最小間距）
    let mut rs = RangeSliderEngine::new(0, 10_000, 100, 500, 2_000, 5_000).unwrap();
    assert_eq!(rs.set_thumb(RangeThumb::Start, 4_900), (4_500, 5_000));
    assert_eq!(rs.set_thumb(RangeThumb::End, 3_000), (4_500, 5_000));
    assert_eq!(rs.step_active(3), (4_500, 5_300));

    // 7. TransferEngine（批次移轉＋停用跳過）
    let mut tr = TransferEngine::<8>::new();
    tr.add_item(1, TransferPane::Source, false).unwrap();
    tr.add_item(2, TransferPane::Source, true).unwrap();
    tr.add_item(3, TransferPane::Target, false).unwrap();
    assert!(tr.toggle_check(2).is_err());
    tr.select_all_in(TransferPane::Source, true);
    assert_eq!(
        tr.move_checked(TransferPane::Source, TransferPane::Target),
        1
    );
    assert_eq!(tr.count_in(TransferPane::Source), 1);
    assert_eq!(tr.count_in(TransferPane::Target), 2);

    // 8. TagInputEngine（去重＋空白退格刪除）
    let mut tags = TagInputEngine::<4>::new(false);
    tags.add_tag("Rust").unwrap();
    assert!(tags.add_tag("rust").is_err()); // 大小寫去重
    tags.add_tag("0GC").unwrap();
    assert_eq!(tags.len(), 2);
    assert!(tags.backspace_on_empty());
    assert_eq!(tags.len(), 1);
}

#[test]
fn multi_surface_queries_guarantee_216_badge_wcag_pairs_and_unified_host_projections() {
    // 1. 驗證全部 18 品牌 × 2 明暗 × 6 語義色調（216 組）徽章樣式全數 ≥ 4.5:1
    let mut badge_checked = 0usize;
    for brand in BrandPreset::ALL {
        let spec = ThemeSpec {
            default_brand: brand,
            default_surface: SurfaceStyle::Bento,
            ..ThemeSpec::default()
        };
        let snap = ResolvedSnapshot::compile(&spec).unwrap();
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let app = AppearanceInput {
                mode,
                ..AppearanceInput::default_light(EnvironmentRevision::from_raw(1).unwrap())
            };
            let surf = snap.query_surface(None, app);
            assert_eq!(surf.surface_style, SurfaceStyle::Bento);
            for tone in SemanticTone::ALL {
                let badge = snap.query_badge(None, tone, app);
                assert_eq!(
                    badge
                        .foreground
                        .meets_contrast_on(badge.background, ContrastThreshold::Text),
                    Some(true),
                    "badge contrast failed for {brand:?}/{mode:?}/{tone:?}"
                );
                badge_checked += 1;
            }
        }
    }
    assert_eq!(badge_checked, 216);

    // 2. 驗證五類官方宿主與生態系橋接統一產生 UniversalFrameTokens 與降級計畫
    let glass_spec = ThemeSpec {
        default_brand: BrandPreset::Frost,
        default_surface: SurfaceStyle::Glass,
        ..ThemeSpec::default()
    };
    let pub_ctrl = ThemePublisher::new(&glass_spec).unwrap();
    let published = pub_ctrl.current();
    let q = StyleQuery::button(ComponentVariant::Primary);

    // egui 不支援 Glass → 自動降級 Flat；GPUI 支援 Glass → 保留 Glass
    let egui = EguiAdapter::<4>::new();
    let egui_tok = egui.project_universal(published, q);
    assert_eq!(egui_tok.host, HostKind::Egui);
    assert_eq!(egui_tok.effective_surface, SurfaceStyle::Flat);

    let win = WindowId::from_raw(1).unwrap();
    let gpui = GpuiAdapter::new(win);
    let gpui_tok = gpui.project_universal(published, None, q);
    assert_eq!(gpui_tok.host, HostKind::Gpui);
    assert_eq!(gpui_tok.effective_surface, SurfaceStyle::Glass);

    let iced = IcedAdapter::new(win);
    assert_eq!(
        iced.project_universal(published, None, q).effective_surface,
        SurfaceStyle::Flat
    );

    let gtk = Gtk4Adapter::<4>::new();
    assert_eq!(
        gtk.project_universal(published, None, q).effective_surface,
        SurfaceStyle::Flat
    );
    let gtk_css =
        Gtk4Adapter::<4>::generate_scoped_css(published, Some(ScopeId::from_raw(2).unwrap()));
    assert!(gtk_css.contains(".bricks-surface") && gtk_css.contains(".bricks-btn-primary"));

    let tauri_css = TauriBridge::<4>::build_css_var_manifest(published);
    assert!(tauri_css.contains("--bricks-surface:") && tauri_css.contains("--bricks-danger:"));

    // 3. 驗證第三方 Rust UI 生態系橋接（Slint / Dioxus / Makepad / Xilem / CustomWgpu）
    let dioxus = EcosystemBridge::for_ecosystem(EcosystemHost::DioxusDesktop);
    assert_eq!(
        dioxus.project(published, None, q).effective_surface,
        SurfaceStyle::Glass
    );
    let slint = EcosystemBridge::for_ecosystem(EcosystemHost::Slint);
    assert_eq!(
        slint.project(published, None, q).effective_surface,
        SurfaceStyle::Flat
    );

    let egui_table_plan = plan_component_for_host(
        ComponentKind::DataTable,
        CapabilityRecord::baseline(HostKind::Egui),
        SurfaceStyle::Glass,
        false,
    );
    assert_eq!(
        egui_table_plan.support,
        HostSupportLevel::DegradedSupported(FallbackStrategy::PagedFallback)
    );
    assert!(egui_table_plan.use_paged_fallback);
    assert_eq!(egui_table_plan.effective_surface, SurfaceStyle::Flat);

    let gtk_dialog_support = evaluate_host_support(
        ComponentKind::Dialog,
        CapabilityRecord::baseline(HostKind::Gtk4),
    );
    assert_eq!(gtk_dialog_support, HostSupportLevel::NativeFull);
}
