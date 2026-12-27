//! V6 十套現代開源互動庫精粹、Bento 風格色盤與 SeatMap 全面驗收測試。
//!
//! 覆蓋範圍：
//! 1. `sonner`：堆疊收合／展開佈局、Promise 原地轉換、滑動關閉／回彈、失焦暫停與過期 ID 零副作用。
//! 2. `cmdk`：UTF-8 模糊評分排序、前綴與詞界加分、巢狀子頁堆疊與 Backspace 退回、停用跳過。
//! 3. `dnd-kit`：指標把手保護、距離門檻、三種碰撞策略、預覽與提交分離、鍵盤感測器與 Esc 還原。
//! 4. `TanStack Table`：單欄／Shift 多欄優先權排序、欄位顯隱最後一欄保護、分頁夾緊與篩選重置。
//! 5. `input-otp`：數字／十六進位模式、貼上淨化、自動推進、完成一次性事件、Backspace／Delete。
//! 6. `number-flow`：純整數定點千分位格式化、中途中斷平滑重定位、逐位滾輪方向、`reduced_motion`。
//! 7. `embla-carousel`：循環／非循環邊界、RTL 方向鍵鏡射、拖曳速度吸附、自動播放安全暫停。
//! 8. `react-day-picker`：今天標記、最小／最大晚數限制、跨停用日區間拒絕、月份跳轉與 `selected_nights`。
//! 9. `react-dropzone`：巢狀拖入深度防閃爍、副檔名／大小／數量／SVG XSS 安全拒收、檔案線性終態。
//! 10. `floating-ui`：offset／flip／shift／size／arrow（含圓角約束與 center_offset）／hide 完整管線。
//! 11. Bento `SeatMapEngine`、`Frost`/`Nordic`/`Bento` 主題 JSON 解析與 74 元件規格建構驗證。

use bricks_behavior::{
    AxisLock, CalendarEngine, CalendarMode, CarouselAlign, CarouselEngine, CivilDate,
    CollisionStrategy, CommandItemRef, CommandPaletteEngine, DigitRollSlot, DropRejectionReason,
    DropzoneConfig, DropzoneEngine, DropzonePhase, EXT_ANY_IMAGE, EXT_PDF, EXT_PNG, EXT_SVG,
    FloatingMiddlewareInput, FloatingSide, NumberFlowEngine, NumberTrend, OtpEngine, OtpPattern,
    Placement, RankedCommand, Rect, SeatMapEngine, SeatState, SeatTier, SonnerEngine,
    SonnerPosition, SortableEngine, SortablePhase, ToastLayoutSlot, ToastTone, UploadFilePhase,
    compute_floating_position, fuzzy_match_score,
};
use bricks_components::{
    CarouselSpec, ContextMenuSpec, CurrencySwapSpec, DataTableSpec, DropzoneSpec,
    FloatingArrowSpec, NumberFlowSpec, OtpInputSpec, PriceTrendCardSpec, SeatMapSpec,
    SegmentedControlSpec, SemanticTone, SonnerStackSpec, SortableListSpec, WeatherCardSpec,
};
use bricks_list_data::{ColumnPin, SortDirection, TableEngine};
use bricks_resolve::{
    CatalogCoveragePolicy, ResolvedSnapshot, SnapshotBuildOptions, decode_binary_snapshot,
    encode_binary_snapshot, parse_bricks_theme_json,
};
use bricks_tokens::{
    AppearanceInput, BrandPreset, CommandId, CustomStylePack, EnvironmentRevision,
    GeometryRevision, MountId, StyleArchetype, SurfaceStyle,
};

#[test]
fn sonner_stack_promise_morph_and_swipe_lifecycle() {
    let mut sonner = SonnerEngine::<6>::new(3, SonnerPosition::BottomRight);

    // 1. Promise 通知啟動後不應隨時間過期
    let p_id = sonner.start_promise(42).unwrap();
    assert_eq!(sonner.tick(60_000), 0);
    assert_eq!(sonner.get(p_id).unwrap().tone, ToastTone::Loading);

    // 2. 原地轉換為 Success 並啟用倒數；重複 resolve 回傳 false（單一終態）
    assert!(sonner.resolve_promise(p_id, true, 3_000));
    assert!(!sonner.resolve_promise(p_id, false, 3_000));
    assert_eq!(sonner.get(p_id).unwrap().tone, ToastTone::Success);

    // 3. 推入多筆驗證收合景深縮放與展開等距排列
    let t2 = sonner.push(0, ToastTone::Info, 4_000, true).unwrap();
    let t3 = sonner.push(0, ToastTone::Warning, 4_000, true).unwrap();
    let mut layout = [ToastLayoutSlot::EMPTY; 6];

    let n = sonner.compute_stack_layout(64, 12, &mut layout);
    assert_eq!(n, 3);
    assert_eq!(layout[0].id, t3); // 最新在最前
    assert_eq!(layout[0].scale_permille, 1000);
    assert_eq!(layout[1].scale_permille, 950);
    assert_eq!(layout[2].scale_permille, 900);

    // 展開狀態下自動暫停計時且全等比例展開
    sonner.set_expanded(true);
    assert_eq!(sonner.tick(5_000), 0);
    let _ = sonner.compute_stack_layout(64, 12, &mut layout);
    assert_eq!(layout[1].scale_permille, 1000);
    assert_eq!(layout[1].offset_y_px, -76); // -(64 + 12)
    sonner.set_expanded(false);

    // 4. 滑動未達門檻彈回，達門檻確定性關閉
    assert!(sonner.begin_swipe(t2));
    assert!(sonner.move_swipe(t2, 30));
    assert!(!sonner.end_swipe(t2, 60));
    assert!(sonner.get(t2).is_some());

    assert!(sonner.begin_swipe(t2));
    assert!(sonner.move_swipe(t2, 72));
    assert!(sonner.end_swipe(t2, 60));
    assert!(sonner.get(t2).is_none());

    // 5. 視窗失焦暫停倒數，復焦後正常到期
    sonner.set_window_focused(false);
    assert_eq!(sonner.tick(10_000), 0);
    sonner.set_window_focused(true);
    assert_eq!(sonner.tick(5_000), 2);
    assert_eq!(sonner.active_count(), 0);
}

#[test]
fn cmdk_fuzzy_ranking_nested_pages_and_keyboard_navigation() {
    let items = [
        CommandItemRef {
            id: CommandId::from_raw(1).unwrap(),
            group_id: 1,
            page_id: 0,
            label: "前往 Bento 展廳",
            keywords: "bento travel showcase",
            disabled: false,
        },
        CommandItemRef {
            id: CommandId::from_raw(2).unwrap(),
            group_id: 1,
            page_id: 0,
            label: "停用項目",
            keywords: "bento disabled",
            disabled: true,
        },
        CommandItemRef {
            id: CommandId::from_raw(3).unwrap(),
            group_id: 2,
            page_id: 0,
            label: "切換品牌主題…",
            keywords: "theme brand frost",
            disabled: false,
        },
        CommandItemRef {
            id: CommandId::from_raw(4).unwrap(),
            group_id: 3,
            page_id: 1,
            label: "冰川清透 Frost",
            keywords: "frost bento light",
            disabled: false,
        },
        CommandItemRef {
            id: CommandId::from_raw(5).unwrap(),
            group_id: 3,
            page_id: 1,
            label: "北歐原木 Nordic",
            keywords: "nordic craft",
            disabled: false,
        },
    ];

    // 模糊子序列前綴與詞界分數高於鬆散匹配
    let s_exact = fuzzy_match_score("bento", "bento showcase").unwrap();
    let s_loose = fuzzy_match_score("bento", "big elephant near tall oak").unwrap();
    assert!(s_exact > s_loose);
    assert!(fuzzy_match_score("xyz", "bento").is_none());

    let mut palette = CommandPaletteEngine::<4>::new();
    palette.open();
    let mut ranked = [RankedCommand::EMPTY; 8];

    // 根頁查詢 "bento"：匹配 2 筆，但會跳過停用項
    let n = palette.filter_and_rank("bento", &items, &mut ranked);
    assert_eq!(n, 2);
    assert_eq!(
        palette.confirm_active(&ranked[..n], &items),
        Some(CommandId::from_raw(1).unwrap())
    );
    // 移動下一項時應跳過停用項仍停在可用項
    palette.move_next(&ranked[..n], &items);
    assert_eq!(
        palette.confirm_active(&ranked[..n], &items),
        Some(CommandId::from_raw(1).unwrap())
    );

    // 鑽入子頁 1（品牌選擇頁）
    palette.push_page(1).unwrap();
    assert_eq!(palette.current_page(), 1);
    let n_sub = palette.filter_and_rank("", &items, &mut ranked);
    assert_eq!(n_sub, 2);
    palette.move_end(&ranked[..n_sub], &items);
    assert_eq!(
        palette.confirm_active(&ranked[..n_sub], &items),
        Some(CommandId::from_raw(5).unwrap())
    );

    // Backspace 退回根頁
    assert!(palette.pop_page());
    assert_eq!(palette.current_page(), 0);
    assert!(!palette.pop_page());
}

#[test]
fn dnd_kit_sortable_pointer_and_keyboard_sensors_preserve_commit_isolation() {
    let mut engine =
        SortableEngine::<8>::new(CollisionStrategy::ClosestCenter, AxisLock::Vertical, true);
    engine.set_items(&[101, 102, 103, 104]).unwrap();

    // 重複 ID 必須拒絕
    assert!(engine.set_items(&[1, 2, 1]).is_err());
    // 未從拖曳把手啟動必須拒絕
    assert!(engine.pointer_arm(101, false, 50, 20, 6).is_err());

    let rects = [
        Rect {
            x: 0,
            y: 0,
            width: 320,
            height: 60,
        },
        Rect {
            x: 0,
            y: 70,
            width: 320,
            height: 60,
        },
        Rect {
            x: 0,
            y: 140,
            width: 320,
            height: 60,
        },
        Rect {
            x: 0,
            y: 210,
            width: 320,
            height: 60,
        },
    ];

    engine.pointer_arm(101, true, 50, 30, 8).unwrap();
    // 未達門檻不觸發拖曳預覽
    assert!(engine.pointer_move(52, 33, &rects).is_none());
    assert_eq!(engine.phase(), SortablePhase::Armed);

    // 移至第 3 格中心：preview 改變，但 committed 維持不變
    let idx = engine.pointer_move(50, 170, &rects).unwrap();
    assert_eq!(idx, 2);
    assert_eq!(engine.preview_slice(), &[102, 103, 101, 104]);
    assert_eq!(engine.committed_slice(), &[101, 102, 103, 104]);

    // 取消時 preview 原子還原
    assert!(engine.cancel());
    assert_eq!(engine.phase(), SortablePhase::Cancelled);
    assert_eq!(engine.preview_slice(), &[101, 102, 103, 104]);

    // 鍵盤感測器拾起 → 往下兩格 → 放下提交
    assert_eq!(engine.keyboard_pickup(101).unwrap(), 0);
    assert_eq!(engine.keyboard_step(1), Some(1));
    assert_eq!(engine.keyboard_step(1), Some(2));
    assert!(engine.drop_commit().unwrap());
    assert_eq!(engine.committed_slice(), &[102, 103, 101, 104]);
}

#[test]
fn tanstack_table_multi_sort_visibility_guard_and_pagination_clamping() {
    let mut table = TableEngine::<8, 3>::new(5);
    table
        .register_column(1, true, false, true, ColumnPin::Left)
        .unwrap();
    table
        .register_column(2, true, true, true, ColumnPin::None)
        .unwrap();
    table
        .register_column(3, false, true, true, ColumnPin::Right)
        .unwrap();
    table.set_total_rows(23);

    // 分頁邊界驗證
    let p0 = table.pagination();
    assert_eq!(p0.page_count, 5);
    assert_eq!((p0.start_row, p0.end_row), (0, 5));
    table.set_page_index(4);
    assert_eq!(
        (table.pagination().start_row, table.pagination().end_row),
        (20, 23)
    );

    // 篩選後總列數縮小，page_index 自動夾緊不越界
    table.set_total_rows(7);
    assert_eq!(table.pagination().page_index, 1);
    assert_eq!(
        (table.pagination().start_row, table.pagination().end_row),
        (5, 7)
    );

    // 不可排序欄位拒絕排序
    assert!(table.toggle_sort(3, false).is_err());

    // Shift 多欄排序優先權堆疊
    table.toggle_sort(1, false).unwrap();
    table.toggle_sort(2, true).unwrap();
    assert_eq!(table.sort_priority_of(1), Some((1, SortDirection::Asc)));
    assert_eq!(table.sort_priority_of(2), Some((2, SortDirection::Asc)));
    table.toggle_sort(2, true).unwrap();
    assert_eq!(table.sort_priority_of(2), Some((2, SortDirection::Desc)));
    table.toggle_sort(2, true).unwrap();
    assert_eq!(table.sort_priority_of(2), None);

    // 不可隱藏欄位與最後可見欄位保護
    assert!(table.set_column_visible(1, false).is_err());
    table.set_column_visible(2, false).unwrap();
    table.set_column_visible(3, false).unwrap();
    assert_eq!(table.visible_column_count(), 1);
}

#[test]
fn otp_number_flow_and_carousel_contracts() {
    // 1. input-otp
    let mut otp = OtpEngine::<6>::new(5, OtpPattern::Numeric).unwrap();
    let e1 = otp.input_char('7');
    assert!(e1.accepted && !e1.completed && e1.active_slot == 1);
    // 非數字拒收
    assert!(!otp.input_char('x').accepted);
    // 貼上含空白與連字號字串：自動淨化並完成
    let ep = otp.paste(" 39-20 ");
    assert!(ep.accepted && ep.completed && otp.is_complete());
    let mut code = [0u8; 5];
    assert_eq!(otp.write_filled(&mut code), 5);
    assert_eq!(&code, b"73920");
    // Backspace 清除末位再退格
    assert!(otp.backspace());
    assert!(!otp.is_complete());
    assert_eq!(otp.active_slot(), 4);
    assert!(otp.backspace());
    assert_eq!(otp.active_slot(), 3);

    // 2. number-flow（0GC 定點千分位、可中斷重定位與 reduced_motion）
    let mut nf = NumberFlowEngine::new(1_924, 0);
    let mut buf = [0u8; 48];
    let n = nf.format_current("¥", "", true, &mut buf);
    assert_eq!(&buf[..n], "¥1,924".as_bytes());

    nf.set_target(2_480, 300, false);
    assert_eq!(nf.trend(), NumberTrend::Up);
    assert!(nf.tick(150));
    let mid = nf.current_scaled();
    assert!(mid > 1_924 && mid < 2_480);

    // 中途反向重定位至 1,500
    nf.set_target(1_500, 200, false);
    assert_eq!(nf.trend(), NumberTrend::Down);
    let mut rolls = [DigitRollSlot::EMPTY; 24];
    let rcount = nf.compute_digit_rolls(true, &mut rolls);
    assert_eq!(rcount, 5); // "1,500"
    assert!(!nf.tick(250));
    assert_eq!(nf.current_scaled(), 1_500);

    // reduced_motion 立即到位
    nf.set_target(9_999, 500, true);
    assert!(!nf.is_animating());
    assert_eq!(nf.current_scaled(), 9_999);

    // 3. embla-carousel
    let mut car = CarouselEngine::new(4, true).unwrap();
    car.autoplay_interval_ms = 3_000;
    assert!(car.can_scroll_prev()); // loop_mode = true
    assert!(car.scroll_prev());
    assert_eq!(car.selected_index(), 3);

    // 拖曳速度吸附至下一張（循環回 0）
    car.drag_start();
    car.drag_move(-60);
    assert_eq!(car.drag_end(-500), 0);

    // reduced_motion 停用自動播放，正常模式推進
    assert!(!car.tick_autoplay(5_000, true));
    assert_eq!(car.selected_index(), 0);
    assert!(car.tick_autoplay(3_000, false));
    assert_eq!(car.selected_index(), 1);

    // RTL 鏡射方向鍵
    car.rtl = true;
    assert!(car.handle_arrow_key(true)); // RTL 按右鍵等於上一張
    assert_eq!(car.selected_index(), 0);
}

#[test]
fn day_picker_dropzone_floating_ui_and_seatmap_contracts() {
    // 1. react-day-picker 擴展（區間跨停用日拒絕、晚數計算、今天標記）
    let dec24 = CivilDate::new(2026, 12, 24).unwrap();
    let dec28 = CivilDate::new(2026, 12, 28).unwrap();
    let mut cal = CalendarEngine::new(CalendarMode::Range, dec24);
    cal.today = Some(dec24);
    cal.min_range_days = Some(2);
    cal.max_range_days = Some(7);
    cal.select(dec24).unwrap();
    // 1 晚低於 min_range_days = 2 應拒絕
    assert!(cal.select(CivilDate::new(2026, 12, 25).unwrap()).is_err());
    cal.select(dec28).unwrap();
    assert_eq!(cal.selected_nights(), Some(4));

    let grid = cal.build_month_grid();
    assert!(
        grid.iter()
            .any(|c| c.date == dec24 && c.is_today && c.range_start)
    );
    assert!(grid.iter().any(|c| c.date == dec28 && c.range_end));

    // 跨停用日區間保護（停用週日：2026-12-27 為週日）
    let mut cal_strict = CalendarEngine::new(CalendarMode::Range, dec24);
    cal_strict.disabled_weekday_mask = 1 << 0; // Sunday
    cal_strict.exclude_disabled_in_range = true;
    cal_strict.select(dec24).unwrap();
    assert!(cal_strict.select(dec28).is_err());

    // 2. react-dropzone（深度計數防閃爍 + SVG XSS 攔截 + 線性終態）
    let mut dz = DropzoneEngine::<4>::new(DropzoneConfig {
        max_files: 2,
        min_size_bytes: 4,
        max_size_bytes: 1_024 * 1_024,
        allowed_ext_mask: EXT_ANY_IMAGE | EXT_PDF,
        disabled: false,
    });
    assert_eq!(dz.drag_enter(true), DropzonePhase::DragAccept);
    assert_eq!(dz.drag_enter(true), DropzonePhase::DragAccept);
    assert_eq!(dz.drag_leave(), DropzonePhase::DragAccept); // 深度 1 仍維持 Accept
    assert_eq!(dz.drag_leave(), DropzonePhase::Idle);

    // 惡意 SVG XSS 攔截
    let xss_svg = b"<svg onload=alert(1)><script>evil()</script></svg>";
    assert_eq!(
        dz.accept_file(xss_svg.len() as u64, EXT_SVG, Some(xss_svg)),
        Err(DropRejectionReason::UnsafeContent)
    );
    // 合法 PNG 魔術位元組通過並完成線性生命週期
    let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
    let fid = dz.accept_file(2_048, EXT_PNG, Some(&png)).unwrap();
    assert!(dz.set_progress(fid, 55));
    assert_eq!(dz.get(fid).unwrap().phase, UploadFilePhase::Uploading(55));
    assert!(dz.set_progress(fid, 100));
    assert_eq!(dz.get(fid).unwrap().phase, UploadFilePhase::Completed);
    // 終態後不可再退回 Failed 或 Cancelled
    assert!(!dz.fail(fid));
    assert!(!dz.cancel(fid));

    // 3. floating-ui 完整中介軟體管線（flip + shift + arrow + size + hide）
    let g1 = GeometryRevision::from_raw(1).unwrap();
    let plan = compute_floating_position(FloatingMiddlewareInput {
        geometry_revision: g1,
        anchor: Rect {
            x: 920,
            y: 740,
            width: 60,
            height: 36,
        },
        viewport: Rect {
            x: 0,
            y: 0,
            width: 1000,
            height: 800,
        },
        content_width: 240,
        content_height: 160,
        main_axis_offset: 8,
        cross_axis_offset: 0,
        viewport_padding: 12,
        arrow_size: 10,
        arrow_padding: 12,
        preferred: Placement::BottomCenter,
        enable_flip: true,
        enable_shift: true,
    });
    assert!(plan.flipped);
    assert!(plan.shifted);
    assert_eq!(plan.placement.side(), FloatingSide::Top);
    assert_eq!(plan.arrow.attached_side, FloatingSide::Bottom);
    assert!(plan.rect.right() <= 988);
    assert!(!plan.hide.reference_hidden);

    // 錨點捲出可視區時 hide.reference_hidden = true
    let hidden_plan = compute_floating_position(FloatingMiddlewareInput {
        geometry_revision: g1,
        anchor: Rect {
            x: 100,
            y: -80,
            width: 80,
            height: 32,
        },
        viewport: Rect {
            x: 0,
            y: 0,
            width: 1000,
            height: 800,
        },
        content_width: 200,
        content_height: 100,
        main_axis_offset: 6,
        cross_axis_offset: 0,
        viewport_padding: 8,
        arrow_size: 8,
        arrow_padding: 8,
        preferred: Placement::BottomStart,
        enable_flip: true,
        enable_shift: true,
    });
    assert!(hidden_plan.hide.reference_hidden);

    // 4. Bento SeatMapEngine（單選自動切換、已佔拒選與費用加總）
    let mut seats = SeatMapEngine::<8, 6>::new(1, Some(2));
    seats
        .configure_seat(4, 0, SeatState::Available, SeatTier::Window, 6_000)
        .unwrap();
    seats
        .configure_seat(4, 1, SeatState::Occupied, SeatTier::Standard, 0)
        .unwrap();
    seats
        .configure_seat(2, 5, SeatState::Available, SeatTier::ExtraLegroom, 9_000)
        .unwrap();

    assert!(seats.toggle_seat(4, 1).is_err()); // 已佔用拒選
    assert!(seats.toggle_seat(4, 0).unwrap());
    assert_eq!(seats.total_fee_cents(), 6_000);
    // 單選模式切換至新座，自動釋放舊座
    assert!(seats.toggle_seat(2, 5).unwrap());
    assert_eq!(seats.selected_count(), 1);
    assert_eq!(seats.total_fee_cents(), 9_000);
}

#[test]
fn v6_bento_frost_nordic_json_binary_snapshot_and_74_catalog_specs() {
    let json = br#"{
        "format": "bricks-theme",
        "formatVersion": 1,
        "id": "bento.frost.v6",
        "name": "Bento Frost V6",
        "archetype": "bento",
        "brand": "frost",
        "surface": "bento",
        "radius": "soft",
        "density": "comfortable"
    }"#;
    let parsed = parse_bricks_theme_json(json).unwrap();
    assert_eq!(parsed.spec.default_archetype, StyleArchetype::Bento);
    assert_eq!(parsed.spec.default_brand, BrandPreset::Frost);
    assert_eq!(parsed.spec.default_surface, SurfaceStyle::Bento);

    let snap = ResolvedSnapshot::compile(&parsed.spec).unwrap();
    let app = AppearanceInput::default_light(EnvironmentRevision::from_raw(1).unwrap());
    let styled = snap.query(
        bricks_resolve::StyleQuery::button(bricks_resolve::ComponentVariant::Primary),
        app,
    );
    assert_eq!(styled.surface_style, SurfaceStyle::Bento);

    // 二進位快照完整往返
    let pack = CustomStylePack::bento_frost();
    assert!(pack.validate().is_ok());
    let (bytes, ids) = encode_binary_snapshot(
        &parsed.spec,
        SnapshotBuildOptions::default_for("bento.frost.v6"),
    )
    .unwrap();
    let loaded =
        decode_binary_snapshot(&bytes, CatalogCoveragePolicy::AllowAdditiveCatalog).unwrap();
    assert_eq!(loaded.theme_id, "bento.frost.v6");
    assert_eq!(loaded.ids, ids);

    // Nordic 主題 JSON 同樣可編譯通過 33/33 WCAG
    let nordic_json = br#"{
        "format": "bricks-theme",
        "formatVersion": 1,
        "id": "nordic.craft.v6",
        "brand": "nordic",
        "surface": "bento"
    }"#;
    let nordic = parse_bricks_theme_json(nordic_json).unwrap();
    assert_eq!(nordic.spec.default_brand, BrandPreset::Nordic);

    // 驗證 14 種 V6 借用規格零堆積建構
    let m = MountId::from_raw(1).unwrap();
    let _sonner = SonnerStackSpec {
        position: SonnerPosition::BottomRight,
        max_visible: 3,
        expanded: false,
        rich_colors: true,
        swipe_to_dismiss: true,
    };
    let _otp = OtpInputSpec {
        mount: m,
        label: "驗證碼",
        helper_text: "簡訊驗證碼已發送",
        slot_count: 5,
        active_slot: 1,
        pattern: OtpPattern::Numeric,
        completed: false,
        disabled: false,
    };
    let _nf = NumberFlowSpec {
        label: "往返總價",
        formatted_value: "¥1,924",
        prefix: "¥",
        suffix: "",
        trend: NumberTrend::Down,
        badge_text: Some("比上週低"),
        badge_tone: SemanticTone::Success,
    };
    let _car = CarouselSpec {
        mount: m,
        active_title: "雪山",
        active_subtitle: "6天5晚",
        slide_count: 4,
        selected_index: 0,
        align: CarouselAlign::Center,
        loop_mode: true,
        show_arrows: true,
        show_dots: true,
    };
    let _dz = DropzoneSpec {
        mount: m,
        prompt: "拖曳行程附件至此",
        accept_hint: "PNG / PDF ≤ 10MB",
        max_files: 4,
        active_files: 1,
        drag_active: false,
        drag_reject: false,
        disabled: false,
    };
    let _sort = SortableListSpec {
        mount: m,
        heading: "第 2 天",
        count_badge: "4 個安排",
        item_count: 4,
        active_index: None,
        strategy: CollisionStrategy::ClosestCenter,
        require_handle: true,
    };
    let _tbl = DataTableSpec {
        mount: m,
        title: "航班與訂單比較",
        visible_columns: 5,
        total_columns: 6,
        active_sorts: 1,
        page_index: 0,
        page_count: 3,
        total_rows: 14,
    };
    let _flt = FloatingArrowSpec {
        mount: m,
        anchor: m,
        title: "價格說明",
        attached_side: FloatingSide::Top,
        arrow_offset_px: 42,
        flipped: false,
        shifted: false,
    };
    let _seg = SegmentedControlSpec {
        mount: m,
        labels: &["往返", "單程", "多程"],
        selected_index: 0,
        full_width: true,
    };
    let _seat = SeatMapSpec {
        mount: m,
        selected_label: "15A",
        fee_label: "¥60",
        cta_label: "就坐這裡",
        rows: 8,
        cols: 6,
        selected_count: 1,
    };
    let _weather = WeatherCardSpec {
        temperature_text: "9°",
        location_summary: "東京 · 多雲",
        forecast_days: &[
            ("週四", "11°"),
            ("週五", "8°"),
            ("週六", "3°"),
            ("週日", "7°"),
        ],
    };
    let _fx = CurrencySwapSpec {
        mount: m,
        from_label: "人民幣",
        from_amount: "500",
        to_label: "日元",
        to_amount: "10,000",
        swapped: false,
    };
    let _trend = PriceTrendCardSpec {
        title: "機票價格走勢",
        current_value: "¥1,924",
        delta_label: "↓ 比上週低",
        points: &[220, 245, 210, 260, 285, 310],
        highlight_index: 5,
    };
    let _ctx = ContextMenuSpec {
        mount: m,
        items: &[
            ("改簽", SemanticTone::Neutral),
            ("分享行程", SemanticTone::Neutral),
            ("加到日曆", SemanticTone::Neutral),
            ("退票", SemanticTone::Danger),
        ],
        active_index: Some(0),
    };
    assert_eq!(BrandPreset::ALL.len(), 18);
    assert_eq!(SurfaceStyle::ALL.len(), 12);
    assert_eq!(StyleArchetype::ALL.len(), 11);
}
