//! 熱路徑 0GC（零堆積配置與零堆積釋放）數學計數證明與 P99 延遲稽核。
//!
//! 透過自訂 `#[global_allocator]` 計數器直接觀測 `alloc` / `realloc` / `dealloc` 次數，
//! 證明預熱後之核心樣式查詢、按鈕啟動、表單驗證、組合框導覽、彈層定位、直接操作、
//! 列表選取與虛擬視口計算皆嚴格滿足 **0 堆積配置、0 堆積釋放**，且 P99 延遲遠低於 2 ms 預算。

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use bricks_adapters::{
    EcosystemBridge,
    egui::EguiAdapter,
    gpui::{GpuiAdapter, GpuiEntityToken},
    gtk4::Gtk4Adapter,
    iced::{ActivationSource, IcedAdapter},
    plan_component_for_host, project_a11y_node,
    tauri::TauriBridge,
};
use bricks_behavior::{
    AccordionEngine, ActionSlot, AxisLock, BlockKind, BlockRecord, ButtonState, CalendarEngine,
    CalendarMode, CalendarNavKey, CarouselEngine, CivilDate, CollisionStrategy, ComboboxEngine,
    CommandItemRef, CommandPaletteEngine, ComponentIntent, DigitRollSlot, DismissPolicy,
    DismissReason, DropzoneConfig, DropzoneEngine, EXT_PDF, FieldOwnership, FieldValidationState,
    FloatingMiddlewareInput, FocusManager, FocusModality, FocusScope, FormEngine,
    InfiniteScrollEngine, KeyModifiers, LayerClass, LayoutInput, ManipulationEngine,
    ManipulationKind, MenuEngine, MenuItemSpec, Modality, MotionTimeline, NavKey, NumberFlowEngine,
    OpenOverlayRequest, Orientation, OtpEngine, OtpPattern, OverlayArbiter, OverlayKind, PageSlot,
    PaginationEngine, Placement, PositionInput, PullRefreshEngine, RangeSliderEngine, RangeThumb,
    RankedCommand, RateEngine, Rect, Runtime, RuntimeBudget, ScrollPolicy, ScrollbarModel,
    SeatMapEngine, SeatState, SeatTier, SegmentedEngine, SegmentedKey, ShortcutContext,
    ShortcutKey, ShortcutRouter, ShortcutScope, SonnerEngine, SonnerPosition, SortableEngine,
    SplitConstraints, StepperEngine, SwipeCellEngine, TabActivation, TabsEngine, TagInputEngine,
    TimePickerEngine, ToastLayoutSlot, ToastQueue, TransferEngine, TransferPane, TreeEngine,
    TreeNavKey, UndoRedoStack, ZoneLayoutEngine, ZoneSlot, compute_floating_position,
    resolve_button, snap_slider_value, solve_placement, solve_responsive_layout, solve_split_pane,
};
use bricks_components::{
    A11yStateFlags, CapabilityRecord, ComponentCategory, ComponentKind, EcosystemHost, HostKind,
    apps::STATIONS, collect_by_category, descriptor_of, find_by_id,
};
use bricks_list_data::{
    ColumnDef, ColumnLayoutEngine, ColumnPin, ListStore, SelectionScope, TableEngine,
    VariableVirtualViewport, compute_virtual_range,
};
use bricks_resolve::{
    CatalogCoveragePolicy, ComponentVariant, ResolvedSnapshot, StyleQuery, ThemePublisher,
    ThemeSpec,
};
use bricks_testkit::RecordingSink;
use bricks_tokens::{
    ActionId, AppearanceInput, BrandPreset, CollectionId, CollectionRevision, Color, CommandId,
    ContrastThreshold, CustomColorSeed, Direction, EnvironmentRevision, FieldKey, GeometryRevision,
    InputId, MotionPreset, MountId, OverlayId, PointerSerial, PublicationId, RequestId, ScopeId,
    SemanticTone, SurfaceStyle, ThemeMode, TypographyRole, WindowId, derive_custom_palette,
};

struct CountingAlloc;

static MEASURING: AtomicBool = AtomicBool::new(false);
static TRACKING: AtomicBool = AtomicBool::new(false);
// 配置、重配、釋放及各自的位元組。重配分列原大小和要求的新大小，不能只記淨差。
static COUNTS: [AtomicUsize; 7] = [const { AtomicUsize::new(0) }; 7];

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

// 安全性沿用 System 的配置契約，計數只存取靜態原子，不呼叫格式化或任何可能重入配置器的函式。
unsafe impl GlobalAlloc for CountingAlloc {
    /// <summary>計入每筆配置要求及對應的完整大小。</summary>
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if TRACKING.load(Ordering::Relaxed) {
            COUNTS[0].fetch_add(1, Ordering::Relaxed);
            COUNTS[3].fetch_add(layout.size(), Ordering::Relaxed);
        }
        unsafe { System.alloc(layout) }
    }

    /// <summary>記錄原始配置大小並將同一指標歸還系統。</summary>
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if TRACKING.load(Ordering::Relaxed) {
            COUNTS[2].fetch_add(1, Ordering::Relaxed);
            COUNTS[6].fetch_add(layout.size(), Ordering::Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) }
    }

    /// <summary>即使原地擴容或縮小也記為一次重配。</summary>
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if TRACKING.load(Ordering::Relaxed) {
            COUNTS[1].fetch_add(1, Ordering::Relaxed);
            COUNTS[4].fetch_add(layout.size(), Ordering::Relaxed);
            COUNTS[5].fetch_add(new_size, Ordering::Relaxed);
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

struct TrackingGuard;
impl Drop for TrackingGuard {
    /// <summary>即使受測回呼提前失敗也停止計數，避免污染後續診斷。</summary>
    fn drop(&mut self) {
        TRACKING.store(false, Ordering::SeqCst);
        MEASURING.store(false, Ordering::Release);
    }
}

/// <summary>隔離程序內一次只能量測一個區段。計數區間不含時鐘和報表。</summary>
fn count(f: impl FnOnce()) -> [usize; 7] {
    try_count(f).expect("獨立量測區段不可互相重疊")
}

/// <summary>重入時拒絕開啟子區段，不得重設外層計數。停止追蹤後先複製七項數字，再交還唯一量測權。</summary>
fn try_count(f: impl FnOnce()) -> Option<[usize; 7]> {
    if MEASURING
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        return None;
    }
    for counter in &COUNTS {
        counter.store(0, Ordering::SeqCst);
    }
    let guard = TrackingGuard;
    TRACKING.store(true, Ordering::SeqCst);
    f();
    TRACKING.store(false, Ordering::SeqCst);
    let counts = COUNTS
        .each_ref()
        .map(|counter| counter.load(Ordering::SeqCst));
    drop(guard);
    Some(counts)
}

/// <summary>正對照刻意產生一次 64 到 128 位元組的重配，空操作必須完全無干擾。</summary>
fn verify_counts() {
    let positive = count(|| {
        let mut data = vec![0u8; 64];
        core::hint::black_box(&data);
        data.reserve_exact(64);
        core::hint::black_box(&data);
        drop(data);
    });
    let negative = count(|| {
        core::hint::black_box(());
    });
    assert_eq!(positive, [1, 1, 1, 64, 64, 128, 128]);
    assert_eq!(negative, [0; 7]);
    // LC-24。宿主與核心在同一程序內只報總量。巢狀嘗試不執行，也不能清空或關閉外層的計數器。
    let mut runtime = Runtime::new(RuntimeBudget::default()).unwrap();
    let w = runtime.create_window().unwrap();
    let nested = count(|| {
        runtime
            .run_host_callback(w, || {
                let data = vec![0u8; 48];
                core::hint::black_box(&data);
                assert!(try_count(|| panic!("不可進入第二次量測")).is_none());
                drop(data);
                Ok(())
            })
            .unwrap();
    });
    assert_eq!(nested, [1, 0, 1, 48, 0, 0, 48]);
    runtime.finish_shutdown(None);
    eprintln!("[CONTROL] nested_rejected=true host_total={nested:?}");
    eprintln!(
        "[CONTROL] alloc,realloc,dealloc,allocated_bytes,old_bytes,new_bytes,freed_bytes positive={positive:?} empty={negative:?}"
    );
}

/// <summary>先從第一次呼叫起計數，再以同一路徑獨立計時。預熱只用於延遲統計。</summary>
fn measure_zero_gc<F: FnMut()>(label: &str, iterations: usize, mut f: F) {
    let iterations = iterations.max(10_000);
    let totals = count(|| {
        for _ in 0..iterations {
            core::hint::black_box(&mut f)();
        }
    });
    assert_eq!(totals, [0; 7], "0GC 違反 [{label}]");
    // 計時前額外預熱 10 輪，計數階段已包含第一次受測操作。
    for _ in 0..10 {
        f();
    }
    let mut latencies_ns = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let t0 = Instant::now();
        core::hint::black_box(&mut f)();
        let elapsed = t0.elapsed().as_nanos() as u64;
        // 預先配置足夠容量的 Vec，此 push 不會觸發重配置
        latencies_ns.push(elapsed);
    }

    latencies_ns.sort_unstable();
    let rank = |p: usize| latencies_ns[(iterations * p).div_ceil(100) - 1];
    let [allocs, reallocs, deallocs, allocated, old, new, freed] = totals;
    let p99_ns = rank(99);
    eprintln!(
        "[0GC PROOF] {label:<34} iters={iterations} allocs={allocs} reallocs={reallocs} deallocs={deallocs} bytes={allocated}/{old}/{new}/{freed} p50={}ns p95={}ns p99={p99_ns}ns max={}ns",
        rank(50),
        rank(95),
        rank(100)
    );
    // 核心互動 P99 預算 <= 2 ms (2_000_000 ns)
    assert!(
        p99_ns <= 2_000_000,
        "P99 延遲超標 [{label}]: {p99_ns} ns > 2_000_000 ns"
    );
}

/// <summary>在量測外建立會話和固定文字。每輪填入五類工作，驗證整輪處理包含釋放清理位置均無堆積操作。</summary>
fn measure_mixed_turn() {
    use bricks_behavior::{
        CleanupKind, CompletionPool, Runtime, RuntimeBudget, Terminal, TextField, TextQueue,
        runtime::{TurnBudget, WorkClass, WorkCounts},
    };
    let (mut rt, inbox) = Runtime::with_host(
        RuntimeBudget {
            max_windows: 1,
            max_mounts_per_window: 1,
            max_intents_per_window: 32,
            max_diagnostics: 0,
        },
        32,
    )
    .unwrap();
    let id = rt.create_window().unwrap();
    let mount = rt.mount(id, None).unwrap();
    let mut pool = CompletionPool::<16>::new().unwrap();
    let mut q = TextQueue::<32>::default();
    let mut field = TextField::new(mount, FieldOwnership::Local, "").unwrap();
    let words = ["甲".repeat(85) + "A", "乙".repeat(85) + "B"];
    let budget = TurnBudget::default();
    let ready = WorkCounts {
        control: 8,
        completion: 16,
        input: 32,
        dispatch: 32,
        cleanup: 32,
    };
    let mut slot = RecordingSink::with_capacity(1);
    measure_zero_gc("mixed_turn_full", 10_000, || {
        let jobs: [_; 16] = std::array::from_fn(|_| {
            let request = rt.next_request_id().unwrap();
            pool.reserve(request).unwrap()
        });
        let session = rt.window_mut(id).unwrap();
        let releases: [_; 32] = std::array::from_fn(|i| {
            assert!(field.edit(field.stamp(), &words[i % 2], &mut q).unwrap());
            session
                .enqueue_intent(ComponentIntent::ValueProposed {
                    window: id,
                    mount,
                    value_raw: i as i64,
                })
                .unwrap();
            session.track_cleanup(CleanupKind::Resource).unwrap()
        });
        let mut i = WorkCounts::default();
        let done = budget.run(ready, |kind| {
            match kind {
                WorkClass::Control => {
                    assert!(pool.settle(jobs[2 * i.control], Terminal::Cancelled));
                    i.control += 1;
                }
                WorkClass::Completion => {
                    let job = jobs[i.completion];
                    assert_eq!(pool.settle(job, Terminal::Completed), i.completion % 2 == 1);
                    assert!(pool.worker_exited(job));
                    i.completion += 1;
                }
                WorkClass::Input => {
                    assert_eq!(q.pop().unwrap().text(), words[i.input % 2]);
                    i.input += 1;
                }
                WorkClass::Dispatch => {
                    // 每輪只允許接收一筆，已滿時的第二筆留在原位，下一輪再試。
                    assert_eq!(
                        rt.dispatch_ready(id, &mut slot, 2, |s| { Ok(s.intents.is_empty()) })
                            .unwrap(),
                        1
                    );
                    let delivered = slot.intents.pop();
                    assert_eq!(
                        delivered,
                        Some(ComponentIntent::ValueProposed {
                            window: id,
                            mount,
                            value_raw: i.dispatch as i64
                        })
                    );
                    i.dispatch += 1;
                }
                WorkClass::Cleanup => {
                    assert!(rt.acknowledge_cleanup(releases[i.cleanup]));
                    i.cleanup += 1;
                }
            }
            true
        });
        assert_eq!(done, ready);
        assert_eq!(i, ready);
        assert_eq!(pool.occupied(), 0);
    });
    measure_rejected_turn();
    let host = rt.window(id).unwrap().host_ticket().unwrap();
    rt.begin_shutdown();
    assert!(rt.acknowledge_cleanup(host));
    rt.finish_shutdown(None);
    assert!(inbox.monitor().report().is_some());
}

/// <summary>LC-18。停用診斷存放後重播按鈕拒絕、一次成功交付、卸載與分欄降級，固定錯誤碼和拒絕計數仍可查詢。</summary>
fn measure_rejected_turn() {
    use bricks_behavior::{ButtonBinding, ResponsiveGrid};
    use bricks_tokens::{BricksError, Diagnostic};
    let mut rt = Runtime::new(RuntimeBudget {
        max_windows: 1,
        max_mounts_per_window: 1,
        max_intents_per_window: 1,
        max_diagnostics: 0,
    })
    .unwrap();
    let w = rt.create_window().unwrap();
    let action = ActionId::try_from(1).unwrap();
    let mut grid = ResponsiveGrid::default();
    let mut sink = RecordingSink::with_capacity(1);
    measure_zero_gc("rejected_turn", 10_000, || {
        let mut button = ButtonBinding::mount(&mut rt, w, action).unwrap();
        let input = InputId::try_from(1).unwrap();
        let error = button.capture(input, true).unwrap_err();
        assert_eq!(error, BricksError::invalid("button.disabled"));
        let prior = rt.diagnostic_overflow_count();
        let diag = Diagnostic::new(error.kind, error.code, w.raw(), input.raw());
        assert_eq!(
            rt.try_record_diagnostic(diag),
            Err(BricksError::quota("diagnostic.full"))
        );
        assert!(rt.diagnostics().is_empty());
        assert_eq!(rt.diagnostic_overflow_count(), prior + 1);
        let event = button
            .capture(InputId::try_from(2).unwrap(), false)
            .unwrap();
        let id = button.activate(&mut rt, event, false).unwrap();
        assert!(rt.window_mut(w).unwrap().unmount(button.mount_id()));
        sink.clear();
        assert_eq!(rt.dispatch_guarded(w, &mut sink, 1).unwrap(), 1);
        assert!(button.settle(id));
        assert!(grid.begin(600, 600, 280, 16, 2).reject_split());
        assert_eq!(grid.begin(600, 585, 280, 16, 2).columns(), 1);
        assert_eq!(grid.begin(640, 625, 280, 16, 2).columns(), 2);
    });
    rt.finish_shutdown(None);
}

/// <summary>外部應用直接建立預設色盤與三種部位，使用黑箱保留實際計算和結果。</summary>
fn measure_portable_styles() {
    use bricks_components::{
        BadgeSpec, ButtonSpec, Component, Interaction, SwitchSpec, style::ResolvedScope,
    };
    use core::hint::black_box;
    let appearance = AppearanceInput::default_light(EnvironmentRevision::from_raw(1).unwrap());
    measure_zero_gc("portable_preset", 10_000, || {
        black_box(ResolvedScope::preset(black_box(BrandPreset::Frost)));
    });
    let scope = ResolvedScope::preset(BrandPreset::Frost);
    let styles = scope.styles(appearance);
    let button = ButtonSpec::new(
        MountId::from_raw(1).unwrap(),
        ActionId::from_raw(1).unwrap(),
        "儲存",
    );
    let toggle = SwitchSpec::new(MountId::from_raw(2).unwrap(), "提醒", true);
    let badge = BadgeSpec::new("已儲存", SemanticTone::Success);
    measure_zero_gc("portable_button", 10_000, || {
        let control = black_box(button);
        black_box(control.style(
            black_box(styles),
            Interaction {
                hovered: true,
                ..Default::default()
            },
        ));
        assert!(control.activation().is_some());
    });
    measure_zero_gc("portable_switch", 10_000, || {
        let mut control = black_box(toggle);
        let plan = black_box(control.plan(black_box(styles), Interaction::default()));
        assert!(plan.change.is_some_and(|event| control.apply(event)));
        assert!(!black_box(control.checked));
    });
    measure_zero_gc("portable_badge", 10_000, || {
        black_box(black_box(badge).style(black_box(styles), Interaction::default()));
    });
}

/// <summary>將版次驗證、混合勾選、選項核對、離散刻度與草稿驗證分開計數，框架編輯器在量測範圍外。</summary>
fn measure_form_controls() {
    use bricks_components::{
        CheckboxSpec, Checked, ChoiceSpec, Control, RadioGroupSpec, SelectSpec, SliderSpec,
        TextFieldSpec,
    };
    use core::hint::black_box;
    let mount = MountId::from_raw(1).unwrap();
    let mut value = Control::new(mount, false).unwrap();
    measure_zero_gc("controlled_commit", 10_000, || {
        let edit = black_box(value.stamp().propose(!*value.value()));
        assert!(value.commit(edit, |_| true).is_ok());
        assert!(value.commit(edit, |_| true).is_err());
    });
    let mixed = CheckboxSpec::new(mount, "全選", Checked::Mixed);
    measure_zero_gc("checkbox_mixed", 10_000, || {
        let mut spec = black_box(mixed);
        assert!(
            ChoiceSpec::from(spec)
                .activate()
                .is_some_and(|e| spec.apply(e))
        );
        assert!(black_box(spec.checked));
    });
    let radio = RadioGroupSpec {
        mount,
        legend: "模式",
        options: &["慢", "快"],
        selected_index: 0,
    };
    measure_zero_gc("radio_select", 10_000, || {
        assert!(black_box(radio).accepts_index(1));
    });
    let menu = SelectSpec {
        mount,
        label: "地區",
        selected_label: Some("西"),
        placeholder: "",
        disabled: false,
        open: false,
    };
    measure_zero_gc("select_bind", 10_000, || {
        assert!(
            black_box(menu)
                .bind(&["西", "西"], Some(0))
                .is_ok_and(|v| v.accepts_index(1))
        );
    });
    let slider = SliderSpec {
        min: 0,
        max: 10,
        value: 9,
        step: 3,
        label: "間隔",
    };
    measure_zero_gc("slider_last_tick", 10_000, || {
        let spec = black_box(slider);
        assert_eq!(spec.value_at(black_box(4)), Some(10));
    });
    let field = TextFieldSpec {
        mount,
        field: bricks_tokens::FieldKey::from_raw(1).unwrap(),
        label: "名稱",
        value: "",
        placeholder: "",
        error: None,
        disabled: false,
        readonly: false,
        max_chars: Some(4),
    };
    measure_zero_gc("text_commit_check", 10_000, || {
        assert!(black_box(field).accepts_text(black_box("中文字")));
    });
    let notes = bricks_components::TextareaSpec {
        mount,
        field: field.field,
        label: "備註",
        value: "",
        max_chars: Some(4),
        rows: 3,
        disabled: false,
    };
    measure_zero_gc("textarea_commit_check", 10_000, || {
        assert!(black_box(notes).accepts_text(black_box("字\n𠮷")));
        assert!(!black_box(notes).accepts_text(black_box("字\n𠮷換行")));
    });
    let password = bricks_components::PasswordSpec {
        mount,
        field: field.field,
        label: "通行碼",
        value: "",
        revealed: true,
        disabled: false,
    };
    measure_zero_gc("password_blur", 10_000, || {
        let mut input = black_box(password);
        input.protect(black_box(false));
        input.protect(black_box(true));
        assert!(!black_box(input.revealed));
    });
    // 量測借用字串與固定結果緩衝區。包括舊查詢晚到、收到正式結果及鍵盤確認，不包括宿主繪製。
    measure_zero_gc("combobox_reply", 10_000, || {
        use bricks_behavior::ComboboxOption;
        use bricks_components::{ComboboxAction as Action, ComboboxPage, ComboboxState, EditError};
        let mut field = ComboboxState::remote(black_box(mount), 1).unwrap();
        let mut rows = [ComboboxOption {
            id: 1,
            label: "北站",
            secondary: "河東",
            enabled: true,
        }];
        field
            .update(field.stamp().propose(Action::Input(black_box("北"))), &rows)
            .unwrap();
        let late = field.stamp().propose(rows);
        field
            .update(field.stamp().propose(Action::Input(black_box("港"))), &rows)
            .unwrap();
        let current = field.request().unwrap().0;
        let next = [ComboboxOption {
            id: 4,
            secondary: "港區",
            ..rows[0]
        }];
        // CMB-06。量測錯頁拒絕與重試。重複鍵放在最後，確實走完固定容量的排序檢查。
        let mut scratch = [0; 64];
        let mut invalid = core::array::from_fn::<_, 64, _>(|i| ComboboxOption {
            id: (64 - i) as u64,
            ..rows[0]
        });
        invalid[63].id = invalid[0].id;
        let mut previous = &rows[..];
        assert_eq!(
            field.resolve_page(
                current.propose(Some(black_box(&invalid[..]))),
                &mut previous,
                &mut scratch
            ),
            Ok(ComboboxPage::DuplicateKey)
        );
        assert_eq!(previous[0].id, 1);
        field
            .update(field.stamp().propose(Action::Open), &rows)
            .unwrap();
        let retry = field.request().unwrap().0;
        assert_eq!(
            field.resolve_page(
                retry.propose(Some(black_box(next))),
                &mut rows,
                &mut scratch
            ),
            Ok(ComboboxPage::Ready)
        );
        assert_eq!(
            field.resolve(black_box(late), &mut rows),
            Err(EditError::Stale)
        );
        field
            .update(field.stamp().propose(Action::Next), &rows)
            .unwrap();
        field
            .update(field.stamp().propose(Action::Confirm), &rows)
            .unwrap();
        assert_eq!(black_box(field.confirmed()), 4);
        // 在同一計量範圍驗證受控清除、目錄索引、提議核准及凍結交付。
        use bricks_components::{ComboboxCatalog, ControlledCombobox, apps::STATIONS};
        use bricks_tokens::{CollectionId, RowIncarnation};
        let generations = [RowIncarnation::from_raw(1).unwrap(); 4];
        let mut index = [0; 4];
        let catalog = ComboboxCatalog::indexed(
            CollectionId::from_raw(1).unwrap(),
            black_box(&STATIONS),
            &generations,
            &mut index,
        )
        .unwrap();
        let mut selection =
            ControlledCombobox::<&str>::new(mount, catalog, catalog.identity(0)).unwrap();
        let old = selection.freeze(true).unwrap();
        let clear = selection.clear(selection.field().stamp()).unwrap();
        assert!(selection.accept(clear).unwrap());
        assert!(selection.deliver(old).is_err());
        selection
            .update(
                selection
                    .field()
                    .stamp()
                    .propose(Action::Input(black_box("北"))),
            )
            .unwrap();
        let choice = selection
            .update(
                selection
                    .field()
                    .stamp()
                    .propose(Action::Choose(black_box(8))),
            )
            .unwrap()
            .unwrap();
        assert!(selection.accept(choice).unwrap());
        let frozen = selection.freeze(true).unwrap();
        assert_eq!(selection.deliver(frozen).unwrap(), catalog.identity(8));
    });
}

/// <summary>四條路徑獨立計數。成功情境凍結全部 32 欄，拒絕情境保留原表單及所有已借出位置。</summary>
fn measure_submission_paths() {
    use bricks_behavior::{SnapshotPool, TextField, TextQueue};
    let pool = SnapshotPool::<4, 32>::default();
    let mount = MountId::try_from(1).unwrap();
    let request = RequestId::try_from(1).unwrap();
    let action = ActionId::try_from(1).unwrap();
    let mut form = FormEngine::<32>::new(mount);
    let text = format!("{}磚", "a".repeat(253));
    let mut values = [(FieldKey::INVALID, ""); 32];
    for (i, value) in values.iter_mut().enumerate() {
        let key = FieldKey::try_from((i + 1) as u64).unwrap();
        form.register_field(
            key,
            MountId::try_from((i + 2) as u64).unwrap(),
            FieldOwnership::Local,
            true,
        )
        .unwrap();
        *value = (key, text.as_str());
    }
    measure_zero_gc("snapshot_32x256_handoff", 10_000, || {
        let owned = pool
            .freeze(&mut form, action, request, core::hint::black_box(&values))
            .unwrap()
            .deliver(false)
            .unwrap();
        assert_eq!(
            core::hint::black_box(&owned).get(values[31].0),
            Some(text.as_str())
        );
        assert!(form.complete_review(owned.key()).unwrap());
    });
    measure_zero_gc("snapshot_32x256_stale", 10_000, || {
        let mut candidate = pool
            .freeze(&mut form, action, request, core::hint::black_box(&values))
            .unwrap();
        candidate.form_mut().bump_rules();
        assert!(candidate.deliver(true).is_err());
        assert_eq!(pool.occupied(), 0);
    });
    let old = form.freeze(action, request).unwrap();
    assert!(form.abort_review(old.key()));
    let live = form.freeze(action, request).unwrap();
    measure_zero_gc("snapshot_reused_request", 10_000, || {
        assert!(
            form.complete_review(core::hint::black_box(old.key()))
                .is_err()
        );
        assert!(!form.abort_review(core::hint::black_box(old.key())));
        assert!(form.check_review(&live).is_ok());
    });
    let mut q = TextQueue::<1>::default();
    let mut first = TextField::new(mount, FieldOwnership::Controlled, "甲").unwrap();
    let mut second = TextField::new(mount, FieldOwnership::Controlled, "甲").unwrap();
    first.edit(first.stamp(), "乙", &mut q).unwrap();
    let stale = q.pop().unwrap().stamp;
    second.edit(second.stamp(), "丙", &mut q).unwrap();
    let active = q.pop().unwrap().stamp;
    measure_zero_gc("text_cross_window_rejection", 10_000, || {
        assert!(second.resolve(core::hint::black_box(stale), true).is_err());
        assert_eq!(second.stamp(), active);
    });
    assert!(second.resolve(active, true).unwrap());
}

/// <summary>API-13、INV-19。校準後逐項量測純核心，宿主程序另記。</summary>
#[test]
fn hot_paths_are_strictly_zero_gc_and_within_p99_budget() {
    verify_counts();
    list_scaling();
    measure_portable_styles();
    measure_form_controls();
    measure_submission_paths();
    measure_mixed_turn();
    // 比例、換算、定點格式與互換方向都屬核心路徑。文字排版及框架繪圖另計。
    measure_zero_gc("currency_convert_and_swap", 10_000, || {
        let Some(rate) = bricks_components::ExchangeRate::new(core::hint::black_box(100), 20)
        else {
            unreachable!()
        };
        let value = core::hint::black_box(50001);
        let left = bricks_components::AmountText::new(value, 2);
        let right = rate
            .convert(value)
            .and_then(|n| bricks_components::AmountText::new(n, 0));
        assert!(left.zip(right).is_some_and(|(a, b)| {
            let quote = bricks_components::CurrencySwapSpec {
                mount: MountId::from_raw(605).unwrap_or(MountId::INVALID),
                from_label: "人民幣",
                from_amount: a.as_str(),
                to_label: "日元",
                to_amount: b.as_str(),
                swapped: true,
            };
            core::hint::black_box(quote.sides()) == [("日元", "10,000"), ("人民幣", "500.01")]
        }));
    });
    // 格點計算、交付前核對和端點拒絕均在原始整數值上完成。
    let stepper = bricks_components::NumberStepperSpec {
        mount: MountId::from_raw(604).unwrap_or(MountId::INVALID),
        label: "每頁筆數",
        value: 3,
        min: 1,
        max: 6,
        step: 1,
        disabled: false,
    };
    measure_zero_gc("number_stepper_change", 10_000, || {
        let control = core::hint::black_box(stepper);
        let change = control.change(bricks_components::NumberStep::Increment);
        assert!(change.is_some_and(|e| e.value == 4 && control.accepts(e)));
        assert!(
            control
                .change(bricks_components::NumberStep::Set(7))
                .is_none()
        );
    });

    // 冷配置階段
    let spec = ThemeSpec {
        default_brand: BrandPreset::Plum,
        default_surface: SurfaceStyle::Glass,
        ..ThemeSpec::default()
    };
    let snapshot = ResolvedSnapshot::compile(&spec).unwrap();
    let appearance = AppearanceInput::default_light(EnvironmentRevision::from_raw(1).unwrap());
    let query = StyleQuery::button(ComponentVariant::Primary);

    // 1. 樣式熱查詢 0GC
    // 主題檔只編譯一次。懸停部位與子作用域都在原先的樣式路徑逐輪量測。
    let (_,layered)=bricks_resolve::parse_and_compile_bricks_theme_json(
        br##"{"format":"bricks-theme","formatVersion":1,"id":"tested","modes":{"light":{"parts":{"button.root.background":{"when":{"states":["hover"]},"set":{"ref":"semantic.primary.hover"}}}},"dark":{}},"scopes":[{"id":"box","parent":"root","modes":{"light":{"semantic":{"primary.hover":{"set":{"color":"#263457"}}}},"dark":{}}}]}"##
    ).unwrap();
    let mut hover = query;
    hover.scope = bricks_tokens::ScopeId::from_raw(1);
    hover.hovered = true;
    measure_zero_gc("style_query", 5_000, || {
        let style = snapshot.query(query, appearance);
        core::hint::black_box(style);
        let painted = layered.query_button(core::hint::black_box(hover), appearance);
        assert_eq!(painted.background, bricks_tokens::Color::hex(0x263457));
    });

    // 2. 執行期掛載、意圖排隊與鎖外排空 + 按鈕動作槽 0GC
    let mut rt = Runtime::new(RuntimeBudget::default()).unwrap();
    let win = rt.create_window().unwrap();
    let m1 = rt.mount(win, None).unwrap();
    let act1 = ActionId::from_raw(1).unwrap();
    let mut slot = ActionSlot::new(m1, act1);
    let mut sink = RecordingSink::with_capacity(16);
    let mut seq = 1u64;

    measure_zero_gc("button_and_intent_cycle", 2_000, || {
        seq += 1;
        let req = RequestId::from_raw(seq).unwrap();
        let plan = resolve_button(ButtonState {
            hovered: true,
            focus_visible: true,
            ..ButtonState::default()
        });
        core::hint::black_box(plan);
        let _ = slot.activate(false, req);
        let _ = rt
            .window_mut(win)
            .unwrap()
            .enqueue_intent(ComponentIntent::ButtonActivated {
                window: win,
                mount: m1,
                action: act1,
                request: req,
            });
        sink.clear();
        let n = rt.window_mut(win).unwrap().drain_intents(&mut sink);
        core::hint::black_box(n);
        let _ = slot.complete(req);
    });

    // 3. 表單驗證與組合框導覽 0GC
    // FORM-24。固定容量草稿逐次改值、先驗錯誤再驗警告，確認後交付一次。應用的延後工作與寫檔另計。
    let mut typed = FormEngine::<1>::new(m1);
    let typed_key = FieldKey::try_from(1).unwrap();
    let mut value = typed
        .register_value(
            typed_key,
            m1,
            FieldOwnership::Local,
            true,
            Some(false),
            None,
        )
        .unwrap();
    let save = bricks_tokens::ActionId::try_from(1).unwrap();
    let mut form = FormEngine::<8>::new(m1);
    let fk = FieldKey::from_raw(1).unwrap();
    form.register_field(fk, m1, FieldOwnership::Local, true)
        .unwrap();
    let other = FieldKey::try_from(2).unwrap();
    form.register_field(
        other,
        MountId::try_from(2).unwrap(),
        FieldOwnership::Local,
        false,
    )
    .unwrap();
    let mut cb = ComboboxEngine::new(0);
    let north = &STATIONS[1..4];
    let mut fseq = 10_000u64;

    measure_zero_gc("form_and_combobox", 2_000, || {
        fseq += 1;
        let req = RequestId::from_raw(fseq).unwrap();
        let next = Some(!value.value().unwrap());
        let changed = value
            .apply(
                &mut typed,
                bricks_behavior::form::FieldOperation::Edit(core::hint::black_box(next)),
            )
            .unwrap();
        assert!(matches!(
            changed,
            bricks_behavior::form::FieldEffect::Changed(_)
        ));
        let report = value
            .validate(
                &mut typed,
                req,
                |_| None,
                |x| (x == Some(false)).then_some("confirm"),
            )
            .unwrap();
        assert_eq!(
            matches!(report.state, FieldValidationState::Warning { .. }),
            next == Some(false)
        );
        let mut review = typed.freeze(save, req).unwrap();
        let key = review.key();
        let dispatch = typed
            .dispatch_review(
                &mut review,
                bricks_behavior::form::WarningPolicy::RequireConfirmation,
                Some(key),
            )
            .unwrap();
        assert_eq!(dispatch.request, req);
        assert!(typed.complete_review(key).unwrap());
        let _ = form.record_edit(fk);
        if let Ok(t) = form.begin_field_validation(fk, req) {
            let _ = form.apply_validation(t, FieldValidationState::Valid);
        }
        // 將單欄選取展開成兩個結果，在相同計數範圍中檢查跨欄發布。
        use bricks_behavior::form::{ValidationRule, ValidationSelection, ValidationStatus};
        let targets = [fk, other];
        let batch = form
            .begin_validation_batch(
                ValidationSelection::Explicit(&[fk]),
                &[ValidationRule {
                    inputs: &targets,
                    outputs: &targets,
                }],
                req,
            )
            .unwrap();
        let report = form
            .apply_validation_batch(&batch, &targets.map(|k| (k, FieldValidationState::Valid)))
            .unwrap();
        assert_eq!(
            (report.updated, report.status()),
            (2, ValidationStatus::Passed)
        );
        let _ = cb.on_edit();
        let _ = cb.move_active(north, true);
        let _ = cb.move_active(north, true);
        let _ = cb.confirm_active(north);
        let _ = cb.escape();
    });

    // 4. 彈層開關、12 候選定位求解、直接操作與動效 0GC
    let mut arbiter = OverlayArbiter::<8>::new();
    let mut manip = ManipulationEngine::new();
    let mut tl = MotionTimeline::new(0.0);
    let ov_id = OverlayId::from_raw(1).unwrap();
    let g1 = GeometryRevision::from_raw(1).unwrap();
    let in1 = InputId::from_raw(1).unwrap();
    let ser1 = PointerSerial::from_raw(1).unwrap();

    // 將掛接到卸載與一次受限量測一起計數。投影回報是固定測試向量，未執行框架繪製。
    measure_zero_gc("anchored_measure_correct_ack", 10_000, || {
        use bricks_behavior::overlay::geometry::*;
        let open = arbiter
            .open(OpenOverlayRequest {
                overlay_id: ov_id,
                kind: OverlayKind::Popover,
                source_scope: None,
                trigger_mount: Some(m1),
                modality: Modality::NonModal,
                focus_scope: FocusScope::RestoreOnly,
                dismiss: DismissPolicy {
                    escape: true,
                    outside_pointer: true,
                    interceptable: false,
                },
                scroll: ScrollPolicy::Reposition,
                layer: LayerClass::Popover,
                opening_input: None,
                geometry_revision: g1,
            })
            .unwrap();
        let space = CoordinateSpace {
            runtime: bricks_tokens::RuntimeId::try_from(1).unwrap(),
            window: bricks_tokens::WindowId::try_from(1).unwrap(),
            container: m1,
            open,
        };
        let mut layout = AnchorLayout::attach(&mut arbiter, space).unwrap();
        let read = |x, y, width, height| Measurement {
            space,
            revision: g1,
            rect: Rect {
                x,
                y,
                width,
                height,
            },
        };
        let frame =
            AnchorFrame::new(read(100, 100, 120, 20), read(0, 0, 400, 300), [8; 4]).unwrap();
        let policy = AnchorPolicy {
            minimum: [100, 60],
            gap: 8,
            preferred: Placement::BottomStart,
            direction: Direction::Ltr,
            arrow_size: 10,
            arrow_padding: 6,
        };
        let first = layout
            .measured(&arbiter, frame, policy, core::hint::black_box([450, 210]))
            .unwrap();
        assert!(matches!(first, LayoutStep::Remeasure(_)));
        if let LayoutStep::Remeasure(ticket) = first {
            let second = layout.corrected(&arbiter, ticket, [360, 160]).unwrap();
            assert!(matches!(second, LayoutStep::Project(_)));
            if let LayoutStep::Project(p) = second {
                assert!(matches!(
                    layout.acknowledge(&arbiter, p, read(32, 128, 360, 160)),
                    Ok(LayoutStep::Confirmed(_))
                ));
            }
        }
        assert!(
            arbiter
                .request_dismiss(open, DismissReason::Programmatic, None, None, g1, false)
                .unwrap()
        );
    });
    let mut contact = 8_u64;
    measure_zero_gc("overlay_manipulation_motion", 2_000, || {
        if let Ok(ticket) = arbiter.open(OpenOverlayRequest {
            overlay_id: ov_id,
            kind: OverlayKind::Popover,
            source_scope: None,
            trigger_mount: Some(m1),
            modality: Modality::NonModal,
            focus_scope: FocusScope::RestoreOnly,
            dismiss: DismissPolicy {
                escape: true,
                outside_pointer: true,
                interceptable: false,
            },
            scroll: ScrollPolicy::Reposition,
            layer: LayerClass::Popover,
            opening_input: Some(in1),
            geometry_revision: g1,
        }) {
            let plan = solve_placement(PositionInput {
                geometry_revision: g1,
                anchor: Rect {
                    x: 120,
                    y: 720,
                    width: 180,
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
                offset: 6,
                preferred: Placement::BottomStart,
            });
            core::hint::black_box(plan);
            let _ = arbiter.request_dismiss(ticket, DismissReason::Escape, None, None, g1, false);
        }

        if let Ok(mid) = manip.arm(ManipulationKind::DragReorder, 1, in1, ser1, 0, 0, 6, g1) {
            let _ = manip.pointer_move(mid, 12, 0);
            let _ = manip.pointer_up_drop(mid, 2, bricks_behavior::DropPosition::After, false, g1);
            let _ = manip.commit(mid);
            let _ = manip.should_suppress_click(in1, ser1);
        }
        // MAN-36。量測包含正規化、命中去重、放開與受控應答。斷言阻止失敗的空操作冒充熱路徑。
        use bricks_behavior::{
            DropPosition, DropTarget, NormalizedPointer, PointerKind, PointerStep, ScrollRoom,
        };
        contact += 1;
        let down = NormalizedPointer {
            kind: PointerKind::Pen,
            x: 0,
            y: 0,
            primary_down: true,
            serial: PointerSerial::try_from(contact).unwrap(),
        };
        let id = manip
            .begin_drag(1, in1, down, Default::default(), g1, 0)
            .unwrap();
        let moved = NormalizedPointer { y: 12, ..down };
        let room = ScrollRoom::default();
        assert!(matches!(
            manip.drag_sample(id, moved, room),
            PointerStep::Started(_)
        ));
        let target = Some(DropTarget {
            key: 3,
            position: DropPosition::After,
            can_drop: true,
            related: false,
            previous: None,
            next: None,
        });
        assert!(manip.retarget(id, g1, target));
        assert!(!manip.retarget(id, g1, target));
        // MAN-14、MAN-39。以容器捲動後的量測計算預覽本地位置及反向縮排的放置線。
        use bricks_behavior::{
            CoordinateSpace, DragFrame, DragPoint, DropBounds, IndicatorGeometry,
        };
        let frame = DragFrame {
            revision: g1,
            container_in_window: (20, 50),
            scroll: (5, 6),
            preview_in_window: (18, 39),
        };
        let point = DragPoint {
            revision: g1,
            space: CoordinateSpace::Container,
            x: moved.x,
            y: moved.y,
        };
        let local = frame.convert(point, CoordinateSpace::Preview).unwrap();
        assert_eq!((local.x, local.y), (-3, 17));
        let bounds = DropBounds {
            origin: point,
            width: 100,
            height: 40,
            indent: 10,
            direction: bricks_tokens::Direction::Rtl,
        };
        assert!(
            matches!(core::hint::black_box(manip.indicator(id,3,bounds)),Some(IndicatorGeometry::Line{right,..}) if right.x==90 && right.y==52)
        );
        assert!(matches!(
            manip.drag_sample(
                id,
                NormalizedPointer {
                    primary_down: false,
                    ..moved
                },
                room
            ),
            PointerStep::Released(Some(_))
        ));
        manip.commit(id).unwrap();
        assert!(manip.should_suppress_click(in1, down.serial));
        let split = solve_split_pane(
            SplitConstraints {
                total: 1000,
                min_first: 250,
                max_first: 750,
                min_second: 250,
                max_second: 750,
            },
            420,
        );
        let snapped = snap_slider_value(0, 100, 10, 63);
        let motion_gen = tl.start(1.0, 180, false).unwrap_or(0);
        let _ = tl.tick(motion_gen, 16);
        let _ = tl.cancel(motion_gen);
        core::hint::black_box((split, snapped));
    });

    // 5. 資料列表選取、動作票與虛擬視口 0GC
    let mut store = ListStore::<u32, 32>::new(CollectionId::from_raw(1).unwrap());
    let rows = [(1, true), (2, true), (3, false), (4, true), (5, true)];
    let order = [1, 2, 3, 4, 5];
    store.publish_collection(&rows).unwrap();
    store.publish_order(&order).unwrap();
    let page = [1, 2, 3];

    let action = ActionId::try_from(22).unwrap();
    let mut request = 0;
    measure_zero_gc("list_selection_and_virtual_range", 2_000, || {
        // 完整回合也包含跨頁接續、條件核對、控制式回覆、整批反轉及單次交付。
        use bricks_list_data::{CursorToken, PageContinuation, ScopeCommand, SelectionMode};
        request += 2;
        let root = store
            .try_begin_query(RequestId::try_from(request).unwrap(), false)
            .unwrap();
        let next = PageContinuation::More(CursorToken::new(b"next").unwrap());
        let mut chain = store
            .accept_cursor_root::<16, 2>(root, &rows[..4], &order[..4], next)
            .unwrap();
        let (ticket, _) = store
            .begin_next_page(&chain, RequestId::try_from(request + 1).unwrap())
            .unwrap();
        assert!(
            store
                .accept_next_page(&mut chain, ticket, &rows[4..], PageContinuation::End)
                .unwrap()
        );
        let proposal = store
            .propose_selection(5, false, SelectionMode::Multiple)
            .unwrap();
        store.resolve_selection(proposal, true).unwrap();
        store
            .apply_scope(SelectionScope::CurrentPage, &[5], ScopeCommand::Invert)
            .unwrap();
        let _ = store.toggle_row(1, false);
        let _ = store.toggle_row(4, true);
        store.select_scope(SelectionScope::CurrentPage, &page, true);
        let hdr = store.header_check_state(&page);
        let ticket = store.prepare_action_ticket(&page);
        let frozen = store
            .prepare_selection_action(action, SelectionScope::All, &page)
            .unwrap();
        assert_eq!(
            store
                .deliver_selection_action(frozen, action, &page)
                .unwrap(),
            ticket
        );
        let vr = compute_virtual_range(50_000, 44, 12_340, 880, 3);
        // 有界樹、草稿、反查索引與過期量測也計入同一完整回合。
        use bricks_list_data::{
            AppliedFilterSet, FilterOwnership, Join, LogicalRows, RowAccess, TreeLink,
            TreeSelection, ValueOrder,
        };
        let tree = store
            .bind_tree(
                &order.map(|key| TreeLink {
                    key,
                    parent: (key != 1).then_some(1),
                    incomplete: key == 2,
                }),
                2,
            )
            .unwrap();
        store
            .check_branch(&tree, 1, true, TreeSelection::Cascade)
            .unwrap();
        assert!(
            tree.check(&store, 1, TreeSelection::Cascade)
                .unwrap()
                .incomplete
        );
        let empty = AppliedFilterSet::<u32, 2, 4>::new(Join::All);
        let mut draft = store
            .bind_filters(FilterOwnership::Controlled, empty, empty)
            .unwrap();
        let mut criteria = empty;
        criteria
            .replace(2, Join::Any, ValueOrder::Set, &[3, 1, 3])
            .unwrap();
        draft.edit(criteria).unwrap();
        assert!(draft.propose(&store).unwrap().is_some());
        draft.reset().unwrap();
        let mut buffer = [0; 5];
        let mut logic =
            LogicalRows::<_, 2>::new(&order, &mut buffer, RowAccess::Paged { size: 2 }).unwrap();
        logic.set_checked(1, true).unwrap();
        let old = logic.measure(0).unwrap();
        logic.focus_key(5).unwrap();
        assert!(!logic.accept_measurement(old, 50));
        assert!(logic.at(0).unwrap().1.selected);
        store.clear_selection();
        core::hint::black_box((hdr, ticket.ready_count, vr));
    });

    // 6. 樹狀檢視連動核取與鍵盤漫遊 0GC
    let mut tree = TreeEngine::<32>::new(false);
    let tr_root = tree.push_node(1, None, false, false).unwrap();
    let _ = tree.push_node(2, Some(tr_root), false, false).unwrap();
    let _ = tree.push_node(3, Some(tr_root), false, false).unwrap();
    let _ = tree.push_node(4, Some(tr_root), true, false).unwrap();
    let _ = tree.set_expanded(tr_root, true, None);

    measure_zero_gc("tree_nav_and_cascade", 2_000, || {
        let _ = tree.toggle_check(tr_root);
        let _ = tree.handle_key(TreeNavKey::Down);
        let _ = tree.handle_key(TreeNavKey::Up);
        let _ = tree.toggle_check(tr_root);
        core::hint::black_box(tree.active_index());
    });

    // 7. 純整數格里曆 42 格網格建置與區間選取 0GC
    let d_start = CivilDate::new(2026, 12, 10).unwrap();
    let d_end = CivilDate::new(2026, 12, 22).unwrap();
    let mut cal = CalendarEngine::new(CalendarMode::Range, d_start);

    measure_zero_gc("calendar_grid_and_nav", 2_000, || {
        let _ = cal.select(d_start);
        let _ = cal.select(d_end);
        let _ = cal.handle_key(CalendarNavKey::Right);
        let _ = cal.handle_key(CalendarNavKey::Left);
        let grid = cal.build_month_grid();
        core::hint::black_box(grid[0].date);
    });

    // 受控區間的選取、預覽、繪製部位及取消，僅測純值投影，不含宿主字形配置。
    let mut dates = bricks_components::DateRangeState::new(
        bricks_tokens::IdAllocator::new().next_id().unwrap(),
        cal,
    )
    .unwrap();
    let palette = bricks_tokens::palette::SemanticPalette::preset(
        bricks_tokens::BrandPreset::Frost,
        bricks_tokens::ThemeMode::Light,
    );
    {
        use bricks_components::{
            AdjustAction as A, AdjustHold, NumberState, NumberStepperSpec, SegmentState,
            SegmentedControlSpec,
        };
        let mut ids = bricks_tokens::IdAllocator::new();
        let mut segment = SegmentState::new(
            SegmentedControlSpec {
                mount: ids.next_id().unwrap(),
                labels: &["往返", "單程", "多程"],
                selected_index: 0,
                full_width: true,
            },
            &[false, true, false],
        )
        .unwrap();
        let mut number = NumberState::new(NumberStepperSpec {
            mount: ids.next_id().unwrap(),
            label: "旅客",
            min: 1,
            max: 8,
            step: 1,
            value: 1,
            disabled: false,
        })
        .unwrap();
        measure_zero_gc("segment_delivery", 2_000, || {
            let mut e = segment.editor("航程");
            segment.update(e.act(A::Next).unwrap()).unwrap();
            e.tiles(232, &palette, true, None, |t| {
                core::hint::black_box(t);
            });
        });
        measure_zero_gc("stepper_hold", 2_000, || {
            let mut e = number.editor();
            let mut press = AdjustHold::new(&e, A::Next, 0).unwrap();
            number
                .update(press.tick(&mut e, Some(A::Next), 420).unwrap())
                .unwrap();
            e.tiles(246, &palette, true, None, |t| {
                core::hint::black_box(t);
            });
            number.update(e.act(A::Previous).unwrap()).unwrap();
        });
    }
    {
        use bricks_behavior::{RangeSliderEngine, RateEngine};
        use bricks_components::{RangeState, RatingState, ScaleHandle, ScaleKey};
        let mut ids = bricks_tokens::IdAllocator::new();
        let mut range = RangeState::from_engine(
            ids.next_id().unwrap(),
            "房價",
            RangeSliderEngine::new(0, 100, 5, 15, 20, 80).unwrap(),
        )
        .unwrap();
        let mut stars = RatingState::from_engine(
            ids.next_id().unwrap(),
            "評價",
            RateEngine::new(5, true, true).unwrap(),
        )
        .unwrap();
        measure_zero_gc("range_drag", 2_000, || {
            let mut e = range.editor();
            let d = e.press(30., 200.).unwrap();
            range
                .update(d.release(&mut e, 190., 200.).unwrap())
                .unwrap();
            range
                .update(e.key(ScaleHandle::First, ScaleKey::Home).unwrap())
                .unwrap();
        });
        measure_zero_gc("half_star", 2_000, || {
            let mut e = stars.editor();
            let d = e.press(85., 190.).unwrap();
            stars.update(d.release(&mut e, 85., 190.).unwrap()).unwrap();
        });
    }
    measure_zero_gc("calendar_delivery", 2_000, || {
        use bricks_components::CalendarAction;
        let mut input = dates.editor();
        dates
            .update(input.act(CalendarAction::Pick(d_start)).unwrap())
            .unwrap();
        input.tiles(
            246,
            &palette,
            true,
            Some(CalendarAction::Pick(d_end)),
            |tile| {
                core::hint::black_box(tile);
            },
        );
        dates
            .update(input.act(CalendarAction::Cancel).unwrap())
            .unwrap();
        core::hint::black_box(dates.confirmed());
    });

    // 8. Tabs / Accordion / Menu / ToastQueue 導覽與通知 0GC
    let mut tabs = TabsEngine::<8>::new(Orientation::Horizontal, TabActivation::Automatic);
    for i in 1..=5u64 {
        let _ = tabs.add_tab(i, i == 2, true);
    }
    let mut acc = AccordionEngine::<4>::new(false, true);
    let _ = acc.add_item(true, false);
    let _ = acc.add_item(false, false);
    let menu_items = [
        MenuItemSpec {
            id: 1,
            label: "Copy",
            disabled: false,
            separator: false,
            has_submenu: false,
        },
        MenuItemSpec {
            id: 2,
            label: "Export",
            disabled: false,
            separator: false,
            has_submenu: true,
        },
        MenuItemSpec {
            id: 3,
            label: "Share",
            disabled: false,
            separator: false,
            has_submenu: false,
        },
    ];
    let mut menu = MenuEngine::new();
    let mut toasts = ToastQueue::<4>::new(3);

    measure_zero_gc("tabs_menu_toast_cycle", 2_000, || {
        let _ = tabs.handle_key(NavKey::Next);
        let _ = tabs.handle_key(NavKey::Prev);
        let _ = acc.toggle(1);
        let _ = acc.toggle(0);
        let _ = menu.move_next(&menu_items);
        let _ = menu.typeahead(&menu_items, 's');
        if let Ok(tid) = toasts.push(7, 3000) {
            let _ = toasts.tick(500);
            let _ = toasts.dismiss(tid);
        }
        core::hint::black_box(tabs.active_index());
    });

    // 9. 行動端手勢（下拉整理／滑動列／無限捲動）0GC
    let mut pr = PullRefreshEngine::new(40, 120);
    let mut sw = SwipeCellEngine::<4>::new(80, 36);
    let _ = sw.register_row(1);
    let _ = sw.register_row(2);
    let mut inf = InfiniteScrollEngine::new();
    let crev = CollectionRevision::from_raw(1).unwrap();
    let mut mseq = 50_000u64;

    measure_zero_gc("mobile_gestures_cycle", 2_000, || {
        mseq += 1;
        let req = RequestId::from_raw(mseq).unwrap();
        let _ = pr.on_pull(120, true);
        let _ = pr.on_release(req);
        let _ = pr.complete(req);
        pr.reset_idle();
        let _ = sw.finish_swipe(1, -60);
        let _ = sw.finish_swipe(2, 60);
        let _ = inf.on_reach_threshold(req, crev);
        let _ = inf.complete_success(req, crev, true);
        core::hint::black_box(pr.phase);
    });

    // 10. Fenwick 可變列高虛擬視口與欄位固定拖曳 0GC
    let mut vvp = VariableVirtualViewport::<1024>::new();
    vvp.reset_uniform(1024, 44).unwrap();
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
        width_px: 200,
        min_width_px: 100,
        max_width_px: 320,
        pin: ColumnPin::None,
        resizable: true,
    })
    .unwrap();
    let mut toggle_h = false;

    measure_zero_gc("variable_virtual_fenwick_cols", 2_000, || {
        toggle_h = !toggle_h;
        let h = if toggle_h { 64 } else { 44 };
        let scroll = vvp.set_row_height(128, h, 8_000).unwrap_or(8_000);
        let range = vvp.compute_range(scroll, 720, 3);
        let _ = cols.resize_column(0, if toggle_h { 12 } else { -12 }, true);
        let g = cols.geometry_of(1);
        core::hint::black_box((range.first_visible, g));
    });

    // 11. 五類宿主適配器熱路徑投影與守門點 0GC
    let publisher = ThemePublisher::new(&spec).unwrap();
    let mut egui = EguiAdapter::<4>::new();
    let sc1 = ScopeId::from_raw(1).unwrap();
    let mut gtk = Gtk4Adapter::<4>::new();
    let gw = WindowId::from_raw(9).unwrap();
    let gp1 = PublicationId::from_raw(1).unwrap();
    let _ = gtk.bind_window_publication(gw, gp1);
    let mut iced = IcedAdapter::new(gw);
    let mut islot = ActionSlot::new(m1, act1);
    let gpui = GpuiAdapter::new(gw);
    let gtok = GpuiEntityToken {
        window: gw,
        mount: m1,
        entity_generation: 1,
    };
    let mut hseq = 90_000u64;

    measure_zero_gc("host_adapter_projections", 2_000, || {
        hseq += 1;
        let req = RequestId::from_raw(hseq).unwrap();
        let _ = egui.push_scope(sc1);
        let ep = egui.project_button(publisher.current(), query);
        let _ = egui.pop_scope(sc1);
        let _ = gtk.freeze_notify(gw);
        let _ = gtk.thaw_notify(gw);
        let _ = iced.arbitrate_button_activation(
            &mut islot,
            gw,
            req,
            ActivationSource::KeyboardEnterOrSpace,
            false,
            false,
        );
        islot.complete(req);
        let ok = gpui.accepts_entity_callback(gtok, gtok);
        core::hint::black_box((ep.background, ok));
    });

    // 12. V5 自定義色彩推導與風格化多作用域熱查詢 0GC
    let cyber_spec = ThemeSpec {
        default_brand: BrandPreset::Cyberpunk,
        default_surface: SurfaceStyle::Neon,
        ..ThemeSpec::default()
    };
    let cyber_snap = ResolvedSnapshot::compile(&cyber_spec).unwrap();
    let custom_seed = CustomColorSeed::from_accent(Color::hex(0xFF2A9D));

    measure_zero_gc("custom_color_and_stylized_query", 2_000, || {
        let pal = derive_custom_palette(custom_seed, ThemeMode::Dark).unwrap();
        let st = cyber_snap.query(query, appearance);
        core::hint::black_box((pal.accent, st.surface_style));
    });

    // 13. V5 自定義分區與區塊佈局引擎（增刪、跨區搬移、縮放、排序查詢與完整性檢查）0GC
    let mut layout = ZoneLayoutEngine::<8, 24>::new();
    let z1 = layout.add_zone(ZoneSlot::Sidebar, 1, 25, None).unwrap();
    let z2 = layout.add_zone(ZoneSlot::Main, 3, 75, None).unwrap();
    let b_keep = layout
        .add_block(z2, BlockKind::HudStatus, 2, 1, None, None)
        .unwrap();
    let mut out_buf = [BlockRecord {
        id: b_keep,
        zone: z2,
        kind: BlockKind::MetricKpi,
        col_span: 1,
        row_span: 1,
        order: 0,
        visible: true,
        pinned: false,
        style_scope: None,
        image: None,
    }; 8];

    measure_zero_gc("zone_and_block_layout_cycle", 2_000, || {
        if let Ok(tmp) = layout.add_block(z1, BlockKind::ComicPanel, 1, 1, None, None) {
            let _ = layout.move_block_to_zone(tmp, z2);
            let _ = layout.resize_block_span(tmp, 2, 1);
            let cnt = layout.query_zone_blocks(z2, &mut out_buf);
            let _ = layout.remove_block(tmp);
            let _ = layout.verify_integrity();
            core::hint::black_box(cnt);
        }
    });

    // 14. V6 Sonner 堆疊通知佈局、Promise 轉態與滑動關閉 0GC
    let mut sonner = SonnerEngine::<6>::new(3, SonnerPosition::BottomRight);
    let mut s_layout = [ToastLayoutSlot::EMPTY; 6];
    measure_zero_gc("v6_sonner_stack_and_promise", 2_000, || {
        if let Ok(pid) = sonner.start_promise(99) {
            let _ = sonner.resolve_promise(pid, true, 2_000);
            let n = sonner.compute_stack_layout(64, 12, &mut s_layout);
            let _ = sonner.begin_swipe(pid);
            let _ = sonner.move_swipe(pid, 80);
            let _ = sonner.end_swipe(pid, 60);
            core::hint::black_box((n, s_layout[0].offset_y_px));
        }
    });

    // 15. V6 cmdk 模糊子序列評分、排序與導覽 0GC
    let cmd_items = [
        CommandItemRef {
            id: CommandId::from_raw(1).unwrap(),
            group_id: 1,
            page_id: 0,
            label: "前往 Bento 展廳",
            keywords: "bento travel",
            disabled: false,
        },
        CommandItemRef {
            id: CommandId::from_raw(2).unwrap(),
            group_id: 1,
            page_id: 0,
            label: "切換冰川清透",
            keywords: "frost bento light",
            disabled: false,
        },
        CommandItemRef {
            id: CommandId::from_raw(3).unwrap(),
            group_id: 2,
            page_id: 0,
            label: "開啟設定中心",
            keywords: "settings",
            disabled: false,
        },
    ];
    let mut cmdk = CommandPaletteEngine::<4>::new();
    cmdk.open();
    let mut ranked = [RankedCommand::EMPTY; 8];
    measure_zero_gc("v6_cmdk_fuzzy_filter_rank", 2_000, || {
        let n = cmdk.filter_and_rank("bento", &cmd_items, &mut ranked);
        // 翻頁和循環導覽共用同一批排名，連同有效範圍和命令鍵的重新核對一併計數。
        let _ = cmdk.move_to_page(&ranked[..n], &cmd_items, 1..n);
        let _ = cmdk.move_next(&ranked[..n], &cmd_items);
        let cid = cmdk.confirm_active(&ranked[..n], &cmd_items);
        core::hint::black_box((n, cid));
    });

    // 16. V6 dnd-kit 雙感測器可排序碰撞與預覽提交 0GC
    let mut sortable =
        SortableEngine::<8>::new(CollisionStrategy::ClosestCenter, AxisLock::Vertical, true);
    sortable.set_items(&[1, 2, 3, 4]).unwrap();
    let s_rects = [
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
    // 同一路徑交替重播取消、延遲同意與反向復原，避免第二輪起只量到同位置放下。
    measure_zero_gc("v6_dnd_kit_sortable_cycle", 2_000, || {
        let _ = sortable.pointer_arm(1, true, 40, 20, 6);
        let _ = sortable.pointer_move(40, 160, &s_rects);
        let _ = sortable.cancel();
        sortable.keyboard_pickup(1).unwrap();
        assert_eq!(sortable.keyboard_step(2), Some(2));
        let proposal = sortable.propose_drop().unwrap().unwrap();
        assert!(sortable.resolve_drop(&proposal, true).unwrap());
        sortable.keyboard_pickup(1).unwrap();
        sortable.keyboard_step(-2);
        assert!(sortable.drop_commit().unwrap());
        core::hint::black_box(sortable.committed_slice()[0]);
    });

    // 17. V6 TanStack Table 多欄排序、顯隱與分頁夾緊 0GC
    let mut table = TableEngine::<8, 4>::new(10);
    let _ = table.register_column(1, true, false, true, ColumnPin::Left);
    let _ = table.register_column(2, true, true, true, ColumnPin::None);
    let _ = table.register_column(3, true, true, true, ColumnPin::Right);
    table.set_total_rows(95);
    // 把代理線、延後確認、分割器收合及回復納入實際配置計數。
    use bricks_behavior::{PaneGroup, PaneKey, PaneSpec, Separator, SeparatorKey, SplitMode};
    use bricks_tokens::{SizeLimits, SizeValue::Pixels};
    let limits = SizeLimits {
        min: Pixels(50),
        max: None,
    };
    let mut widths = ColumnLayoutEngine::<2>::new();
    for id in 1..=2 {
        widths
            .push_column(
                ColumnDef::sized(
                    bricks_list_data::ColumnKey(id),
                    100,
                    limits,
                    200,
                    ColumnPin::None,
                    true,
                )
                .unwrap(),
            )
            .unwrap();
    }
    let revision = GeometryRevision::try_from(1).unwrap();
    let mut panes = PaneGroup::new(
        revision,
        206,
        [1, 2].map(|k| PaneSpec {
            key: PaneKey(k),
            initial_px: 100,
            limits,
        }),
        &[Separator {
            key: SeparatorKey(5),
            thickness_px: 6,
        }],
        SplitMode::Lazy,
    )
    .unwrap();
    let mut delta = 8;
    measure_zero_gc("v6_tanstack_table_cycle", 2_000, || {
        let ticket = widths
            .begin_resize(
                bricks_list_data::ColumnKey(1),
                widths.resize_policy(200, 40),
            )
            .unwrap();
        core::hint::black_box(widths.preview_resize(ticket, delta).unwrap());
        assert!(widths.propose_resize(ticket).unwrap().is_some());
        widths.resolve_resize(ticket, true).unwrap();
        let drag = panes.begin(SeparatorKey(5), revision).unwrap();
        core::hint::black_box(panes.preview(drag, delta).unwrap());
        assert!(panes.finish(drag, true).unwrap());
        assert!(panes.set_collapsed(PaneKey(1), true).unwrap());
        assert!(panes.set_collapsed(PaneKey(1), false).unwrap());
        delta = -delta;
        let _ = table.toggle_sort(2, false);
        let _ = table.toggle_sort(3, true);
        use bricks_list_data::{SortExecution, SortKind, SortRule, SortValue};
        let spec = table
            .sort_spec(SortExecution::Local { complete: true }, |_| {
                Some(SortRule::new(SortKind::Numeric))
            })
            .unwrap();
        let mut indices = [0, 1, 2, 3, 4, 5, 6, 7];
        spec.order_indices(
            &mut indices,
            |i| 8 - i,
            |i, c| SortValue::Integer((i % c.0 as usize) as i64),
        )
        .unwrap();
        core::hint::black_box(indices);
        let _ = table.next_page();
        let _ = table.prev_page();
        let p = table.pagination();
        core::hint::black_box((p.start_row, p.end_row));
    });

    // 18. V6 input-otp 貼上淨化、退格與單字元推進 0GC
    let mut otp = OtpEngine::<6>::new(5, OtpPattern::Numeric).unwrap();
    let mut otp_buf = [0u8; 5];
    measure_zero_gc("v6_input_otp_cycle", 2_000, || {
        otp.clear();
        let _ = otp.paste("73-920");
        let _ = otp.backspace();
        let _ = otp.input_char('5');
        let n = otp.write_filled(&mut otp_buf);
        core::hint::black_box((n, otp_buf[4]));
    });

    // 受控欄位的完整週期，包括換發後拒收舊回覆。測量範圍不含傳輸和宿主繪製。
    let mut field = bricks_components::OtpState::<5>::new(
        bricks_tokens::IdAllocator::new().next_id().unwrap(),
        OtpPattern::Numeric,
    )
    .unwrap();
    measure_zero_gc("otp_delivery", 2_000, || {
        let change = field
            .editor()
            .unwrap()
            .edit(|slots| {
                slots.paste("73-920");
            })
            .unwrap();
        assert!(field.update(change).unwrap());
        let sent = field.submit().unwrap();
        core::hint::black_box(sent.expose());
        field.resend().unwrap();
        assert_eq!(
            field.resolve(sent.stamp.propose(true)),
            Err(bricks_components::EditError::Stale)
        );
    });

    // 19. V6 number-flow 滾動數字動畫與千分位 0GC 格式化
    let mut nflow = NumberFlowEngine::new(1_924, 0);
    let mut nf_buf = [0u8; 48];
    let mut nf_rolls = [DigitRollSlot::EMPTY; 24];
    let mut nf_flip = false;
    measure_zero_gc("v6_number_flow_roll_format", 2_000, || {
        nf_flip = !nf_flip;
        nflow.set_target(if nf_flip { 2_480 } else { 1_924 }, 240, false);
        let _ = nflow.tick(120);
        let rc = nflow.compute_digit_rolls(true, &mut nf_rolls);
        let fl = nflow.format_current("¥", "", true, &mut nf_buf);
        core::hint::black_box((rc, fl));
    });

    // 20. V6 embla-carousel 拖曳吸附與自動播放 0GC
    let mut carousel = CarouselEngine::new(4, true).unwrap();
    carousel.autoplay_interval_ms = 3_000;
    measure_zero_gc("v6_embla_carousel_cycle", 2_000, || {
        let mut swipe = bricks_behavior::EdgeGesture::new(0);
        swipe.sample(-20, 1, 10);
        swipe.sample(-40, 1, 20);
        carousel.drag_start();
        core::hint::black_box(carousel.release_gesture(swipe, 300, 300, 450));
        core::hint::black_box(carousel.take_change());
        carousel.drag_start();
        carousel.drag_move(-72);
        let idx = carousel.drag_end(-500);
        let _ = carousel.tick_autoplay(3_000, false);
        core::hint::black_box((idx, carousel.progress_permille()));
    });

    // 21. V6 react-dropzone 深度防閃爍與檔案線性生命週期 0GC
    let mut dropzone = DropzoneEngine::<4>::new(DropzoneConfig::default());
    let mut external = bricks_behavior::ExternalDrop::default();
    measure_zero_gc("v6_react_dropzone_cycle", 2_000, || {
        external.drag_over(true, Some(bricks_behavior::DropLocation::default()));
        core::hint::black_box(external.deliver(
            true,
            core::hint::black_box(&["application/pdf"]),
            |_, types| types[0],
        ));
        let _ = dropzone.drag_enter(true);
        let _ = dropzone.drag_leave();
        if let Ok(fid) = dropzone.accept_file(4_096, EXT_PDF, None) {
            let _ = dropzone.set_progress(fid, 50);
            let _ = dropzone.set_progress(fid, 100);
            let _ = dropzone.remove(fid);
        }
        core::hint::black_box(dropzone.active_file_count());
    });

    // 22. V6 floating-ui 完整中介軟體管線（offset/flip/shift/size/arrow/hide）0GC
    measure_zero_gc("v6_floating_ui_middleware", 5_000, || {
        let plan = compute_floating_position(FloatingMiddlewareInput {
            geometry_revision: g1,
            anchor: Rect {
                x: 920,
                y: 740,
                width: 64,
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
        core::hint::black_box((plan.rect.x, plan.arrow.offset_px));
    });

    // 23. V6 Bento 航空選座矩陣與費用彙總 0GC
    let mut seatmap = SeatMapEngine::<8, 6>::new(1, Some(2));
    let _ = seatmap.configure_seat(4, 0, SeatState::Available, SeatTier::Window, 6_000);
    let _ = seatmap.configure_seat(2, 5, SeatState::Available, SeatTier::ExtraLegroom, 9_000);
    let mut seat_flip = false;
    measure_zero_gc("v6_bento_seatmap_cycle", 2_000, || {
        seat_flip = !seat_flip;
        let _ = if seat_flip {
            seatmap.toggle_seat(4, 0)
        } else {
            seatmap.toggle_seat(2, 5)
        };
        let _ = seatmap.move_focus(0, 1);
        core::hint::black_box(seatmap.total_fee_cents());
    });

    // 24. V7 Segmented / Stepper / Pagination 導覽控制群組 0GC
    let mut seg = SegmentedEngine::<4>::new(3, 0).unwrap();
    let mut stp = StepperEngine::new(4, false).unwrap();
    let mut pg = PaginationEngine::new(24);
    let mut pg_slots = [PageSlot::Ellipsis; 11];
    measure_zero_gc("v7_segmented_stepper_pagination", 2_000, || {
        let _ = seg.handle_key(SegmentedKey::Next);
        let _ = stp.complete_and_next();
        let _ = stp.prev();
        pg.goto(12);
        let n = pg.build_slots(&mut pg_slots);
        core::hint::black_box((seg.selected(), n));
    });

    // 25. V7 Rate / TimePicker / RangeSlider 數值與時間控制 0GC
    let mut rate = RateEngine::new(5, true, false).unwrap();
    let mut tp = TimePickerEngine::new(14, 30, 0, false).unwrap();
    let mut tp_buf = [0u8; 11];
    let mut rs = RangeSliderEngine::new(0, 10_000, 100, 500, 1_500, 5_000)
        .unwrap()
        .with_marks(&[2125, 2180, 2200, 2235])
        .unwrap();
    measure_zero_gc("v7_rate_time_range_slider", 2_000, || {
        let _ = rate.step_key(true);
        let _ = rate.step_key(false);
        tp.step_minute(1);
        let tl = tp.format_into(&mut tp_buf);
        let r = rs.set_thumb(RangeThumb::Start, 2_200);
        core::hint::black_box(rs.step_active(-2));
        core::hint::black_box((tl, r));
    });

    // 26. V7 Transfer 雙欄穿梭與 TagInput 去重標籤 0GC
    let mut tr = TransferEngine::<8>::new();
    let _ = tr.add_item(1, TransferPane::Source, false);
    let _ = tr.add_item(2, TransferPane::Target, false);
    let mut tags = TagInputEngine::<6>::new(false);
    measure_zero_gc("v7_transfer_and_tag_input", 2_000, || {
        tr.select_all_in(TransferPane::Source, true);
        let m1 = tr.move_checked(TransferPane::Source, TransferPane::Target);
        tr.select_all_in(TransferPane::Target, true);
        let m2 = tr.move_checked(TransferPane::Target, TransferPane::Source);
        let _ = tags.add_tag("Rust");
        let _ = tags.backspace_on_empty();
        core::hint::black_box((m1, m2, tags.len()));
    });

    // 27. V7 多表面統一樣式查詢（Surface / Control / Overlay / Badge）0GC
    measure_zero_gc("v7_multi_surface_style_queries", 5_000, || {
        let surf = snapshot.query_surface(None, appearance);
        let ctrl = snapshot.query_control(None, true, false, true, appearance);
        let ovl = snapshot.query_overlay(None, appearance);
        let bdg = snapshot.query_badge(None, SemanticTone::Success, appearance);
        core::hint::black_box((surf.radius_px, ctrl.active_fill, ovl.border, bdg.foreground));
    });

    // 28. V7 88 元件註冊表檢索與分類篩選 0GC
    let mut cat_buf = [ComponentKind::Button; 20];
    measure_zero_gc("v7_registry_lookup_and_filter", 5_000, || {
        let d1 = descriptor_of(ComponentKind::DataTable);
        let d2 = find_by_id("bricks.sonner_stack");
        let cnt = collect_by_category(ComponentCategory::Forms, &mut cat_buf);
        core::hint::black_box((d1.id.len(), d2.is_some(), cnt));
    });

    // 29. V7 跨宿主統一投影 UniversalFrameTokens（官方＋生態系）0GC
    let slint = EcosystemBridge::for_ecosystem(EcosystemHost::Slint);
    measure_zero_gc("v7_universal_host_projection", 5_000, || {
        let u1 = egui.project_universal(publisher.current(), query);
        let u2 = gpui.project_universal(publisher.current(), None, query);
        let u3 = slint.project(publisher.current(), None, query);
        core::hint::black_box((
            u1.effective_surface,
            u2.badge(SemanticTone::Danger),
            u3.surface.radius_px,
        ));
    });

    // 30. V7 元件宿主能力與降級計畫求解 0GC
    let egui_caps = CapabilityRecord::baseline(HostKind::Egui);
    measure_zero_gc("v7_component_host_plan_eval", 5_000, || {
        let p = plan_component_for_host(
            ComponentKind::DataTable,
            egui_caps,
            SurfaceStyle::Glass,
            false,
        );
        core::hint::black_box((p.use_paged_fallback, p.effective_surface));
    });

    // 31. V8 FocusManager 焦點陷阱、Tab 循環與關閉還原 0GC
    let mut focus = FocusManager::<16, 4>::new();
    let fm1 = MountId::from_raw(101).unwrap();
    let fm2 = MountId::from_raw(102).unwrap();
    let fm_dlg = MountId::from_raw(103).unwrap();
    let fov = OverlayId::from_raw(55).unwrap();
    let _ = focus.register(fm1, None, None, 0, false);
    let _ = focus.register(fm2, None, None, 0, false);
    let _ = focus.register(fm_dlg, None, Some(fov), 0, false);
    measure_zero_gc("v8_focus_manager_trap_and_tab", 2_000, || {
        let _ = focus.focus(fm1, FocusModality::Keyboard);
        let _ = focus.push_trap(fov, None);
        let t = focus.step_tab(true);
        let r = focus.pop_trap(fov);
        core::hint::black_box((t, r, focus.is_focus_visible(fm1)));
    });

    // 32. V8 ShortcutRouter 鍵盤快捷鍵與 IME／模態屏障仲裁 0GC
    let mut shortcuts = ShortcutRouter::<16>::new();
    let sc_act = ActionId::from_raw(77).unwrap();
    let _ = shortcuts.register(
        sc_act,
        KeyModifiers::META,
        ShortcutKey::Char('k'),
        ShortcutScope::Global,
        true,
        10,
    );
    let sctx = ShortcutContext {
        active_scope: None,
        active_overlay: None,
        modal_barrier: false,
        in_editable_input: true,
        composing: false,
    };
    measure_zero_gc("v8_shortcut_router_dispatch", 5_000, || {
        let hit = shortcuts.resolve(KeyModifiers::META, ShortcutKey::Char('K'), sctx);
        core::hint::black_box(hit);
    });

    // 33. V8 響應式斷點與四種捲軸寬度預算求解 0GC
    let layout_in = LayoutInput {
        viewport_width_px: 1280,
        viewport_height_px: 800,
        scale_percent: 125,
        scrollbar_model: ScrollbarModel::Classic,
        classic_scrollbar_width_px: 15,
        has_vertical_overflow: true,
        direction: Direction::Ltr,
    };
    measure_zero_gc("v8_responsive_layout_and_gutter", 5_000, || {
        let plan = solve_responsive_layout(layout_in, 280, 16, 4);
        core::hint::black_box((plan.breakpoint, plan.columns, plan.content_width_px));
    });

    // 34. V8 UndoRedoStack 有界環狀合併復原／重做 0GC
    let mut history = UndoRedoStack::<u32, 16>::new(0);
    let mut h_step = 1u32;
    measure_zero_gc("v8_undo_redo_ring_coalesce", 2_000, || {
        h_step = h_step.wrapping_add(1);
        history.push(h_step, 1);
        history.push(h_step.wrapping_add(1), 0);
        let u = history.undo();
        let r = history.redo();
        core::hint::black_box((u, r));
    });

    // 35. V8 無障礙節點投影（AccessKit/AT-SPI/WAI-ARIA）0GC
    measure_zero_gc("v8_a11y_node_projection", 5_000, || {
        let node = project_a11y_node(
            fm1,
            ComponentKind::AlertDialog,
            A11yStateFlags::NONE.with(A11yStateFlags::FOCUSED),
            Direction::Ltr,
        );
        core::hint::black_box((node.role, node.live, node.flags.bits()));
    });

    // 36. V8 輕量單元件查詢、字體／動效查詢與 sRGB LUT／Hex／Linear 轉換 0GC
    measure_zero_gc("v8_focused_queries_and_color_lut", 5_000, || {
        let btn = publisher.current().query_button(query);
        let txt = publisher.current().query_typography(TypographyRole::Body);
        let mot = publisher.current().query_motion(MotionPreset::Standard);
        let hex = btn.background.to_hex_buf();
        let lin = btn.background.to_linear_f32();
        let ok = btn.foreground.meets_contrast_over_layers(
            Color::rgba(255, 255, 255, 220),
            Color::hex(0x101828),
            ContrastThreshold::NonText,
        );
        core::hint::black_box((txt.base.size_px, mot.duration_ms, hex.1, lin[0], ok));
    });

    // 37. V8 TauriBridge 統一投影 0GC
    let tauri_bridge = TauriBridge::<8>::new(win, CatalogCoveragePolicy::AllowAdditiveCatalog);
    measure_zero_gc("v8_tauri_universal_projection", 5_000, || {
        let t_tok = tauri_bridge.project_universal(publisher.current(), None, query);
        core::hint::black_box((t_tok.effective_surface, t_tok.body_text.base.size_px));
    });

    // 38. 使用數字、中文及空結果交錯查詢，再反轉同一集合的顯示順序。
    let mut records = bricks_components::apps::RecordsModel::new(
        bricks_tokens::CollectionId::try_from(1).unwrap(),
    )
    .unwrap();
    let mut index = 0usize;
    measure_zero_gc("records_filter_sort_ticket", 2_000, || {
        let query = ["241", "潮汐誌", "無此印件", ""][index % 4];
        index += 1;
        records.filter(core::hint::black_box(query)).unwrap();
        records.toggle_sort().unwrap();
        core::hint::black_box((records.current_page_keys(), records.prepare_export()));
    });

    // 39 至 45 分開啟動、分派、文字回填、提議拒絕與無操作分支，避免混合結果遮蔽成本。
    measure_zero_gc("action_activate_complete", 10_000, || {
        seq += 1;
        let request = RequestId::try_from(seq).unwrap();
        assert_eq!(slot.activate(false, request), Ok(request));
        assert!(slot.complete(request));
    });
    measure_zero_gc("intent_enqueue_dispatch", 10_000, || {
        let session = rt.window_mut(win).unwrap();
        sink.clear();
        session
            .enqueue_intent(ComponentIntent::ValueProposed {
                window: win,
                mount: m1,
                value_raw: core::hint::black_box(42),
            })
            .unwrap();
        assert_eq!(session.drain_intents(&mut sink), 1);
        core::hint::black_box(&sink);
    });
    let mut text = bricks_behavior::TextField::new(m1, FieldOwnership::Local, "").unwrap();
    let mut notices = bricks_behavior::TextQueue::<64>::default();
    let fit = "北".repeat(85);
    let full = "🦀".repeat(64);
    let extra = "a".repeat(254) + "海";
    measure_zero_gc("text_local_255_256", 10_000, || {
        let incoming = if text.value() == fit { &full } else { &fit };
        assert!(
            text.edit(text.stamp(), core::hint::black_box(incoming), &mut notices)
                .unwrap()
        );
        assert_eq!(notices.pop().unwrap().text(), incoming);
        assert_eq!(text.value(), incoming);
    });
    measure_zero_gc("text_backfill_256", 10_000, || {
        let incoming = if text.value() == full {
            ""
        } else {
            full.as_str()
        };
        assert!(
            text.reset(text.stamp(), core::hint::black_box(incoming))
                .unwrap()
        );
        assert_eq!(text.value(), incoming);
    });
    measure_zero_gc("text_257_reject_recover", 10_000, || {
        assert!(
            text.edit(text.stamp(), core::hint::black_box(&extra), &mut notices)
                .is_err()
        );
        assert!(!text.can_submit());
        text.cancel(text.stamp()).unwrap();
        assert!(text.can_submit() && notices.pending() == 0);
    });
    let mut controlled =
        bricks_behavior::TextField::new(m1, FieldOwnership::Controlled, "甲").unwrap();
    controlled
        .edit(controlled.stamp(), "乙", &mut notices)
        .unwrap();
    let stale = notices.pop().unwrap().stamp;
    controlled.reset(controlled.stamp(), "甲").unwrap();
    measure_zero_gc("text_stale_reply", 10_000, || {
        assert!(
            controlled
                .resolve(core::hint::black_box(stale), true)
                .is_err()
        );
        assert_eq!(controlled.value(), "甲");
    });
    measure_zero_gc("text_unchanged", 10_000, || {
        assert!(
            !controlled
                .edit(
                    controlled.stamp(),
                    core::hint::black_box("甲"),
                    &mut notices
                )
                .unwrap()
        );
        assert_eq!(notices.pending(), 0);
    });

    // 只量測訊息與快照。文字格式化、宿主按鈕建立及實際繪製另計。
    let checkbox = bricks_components::CheckboxSpec {
        mount: m1,
        label: "全選本頁",
        disabled: false,
        checked: false,
        indeterminate: true,
    };
    measure_zero_gc("choice_state", 10_000, || {
        let spec = bricks_components::ChoiceSpec::from(core::hint::black_box(checkbox));
        let change = spec.activate().unwrap();
        assert!(change.desired && spec.accepts(core::hint::black_box(change)));
    });
    let mut records =
        bricks_components::apps::RecordsModel::new(CollectionId::try_from(1).unwrap()).unwrap();
    records.select_current_page(true);
    // 完整編號反查、查閱取消列及本頁範圍跨過停用列，獨立於宿主文字格式化與系統剪貼簿。
    let mut page =
        bricks_components::apps::RecordsModel::new(CollectionId::try_from(2).unwrap()).unwrap();
    // 定位、退出與重設只移動純值，字形量測和宿主繪製不在此計數。
    let mut tooltip = bricks_components::TooltipState::default();
    let hint = bricks_components::TooltipSpec::plain("只複製編號");
    let source = bricks_components::TooltipInput {
        revision: bricks_tokens::GeometryRevision::try_from(1).unwrap(),
        anchor: bricks_behavior::Rect {
            x: 12,
            y: 4,
            width: 68,
            height: 24,
        },
        viewport: bricks_behavior::Rect {
            x: 0,
            y: 0,
            width: 340,
            height: 400,
        },
        size: (184, 32),
        focused: true,
        hovered: false,
        pointer: None,
        inline_only: false,
    };
    measure_zero_gc("tooltip_position_and_dismiss", 10_000, || {
        let result = tooltip.update(hint, core::hint::black_box(source));
        assert!(matches!(
            result,
            bricks_components::TooltipPlan::Floating(_)
        ));
        assert!(tooltip.dismiss(false));
        assert_eq!(
            tooltip.update(
                hint,
                bricks_components::TooltipInput {
                    focused: false,
                    ..source
                }
            ),
            bricks_components::TooltipPlan::Hidden
        );
    });
    // 掛載只建立一次，量測浮點座標轉換、重排撤銷舊票、繪製回報及退出。實際字形塑形另計。
    let handle = bricks_adapters::tooltip::TooltipHandle::default();
    let metrics = bricks_adapters::tooltip::TooltipMetrics {
        anchor: [12.5, 4., 68., 24.],
        viewport: [0., 0., 340., 400.],
        size: [184., 32.],
        pointer: None,
        focused: true,
        inline_only: false,
    };
    measure_zero_gc("tooltip_host_receipt", 10_000, || {
        handle.project(hint, core::hint::black_box(metrics));
        let old = handle.pending().unwrap();
        handle.project(hint, core::hint::black_box(metrics));
        let actual = bricks_behavior::Rect {
            x: 0,
            y: 28,
            width: 184,
            height: 32,
        };
        assert!(!old.acknowledge(actual) && handle.pending().unwrap().acknowledge(actual));
        assert_eq!(handle.confirmed(), Some(actual));
        assert!(handle.dismiss(false));
        handle.project(
            hint,
            bricks_adapters::tooltip::TooltipMetrics {
                focused: false,
                ..metrics
            },
        );
    });
    measure_zero_gc("record_detail_and_range", 10_000, || {
        page.filter(core::hint::black_box("PK-2414")).unwrap();
        let info = page.page_info(2414).unwrap();
        assert_eq!(info.code, "PK-2414");
        assert!(!info.row.eligible);
        page.filter("").unwrap();
        assert!(page.toggle_on_page(2416, false));
        assert!(page.toggle_on_page(2413, true));
        assert_eq!(page.store.selected_count(), 3);
        page.store.clear_selection();
    });
    measure_zero_gc("record_summary", 10_000, || {
        let summary = core::hint::black_box(&records).summary();
        assert_eq!(summary.badge.count, Some(5));
        assert_eq!(summary.progress.unwrap().percent, 100);
        core::hint::black_box(summary);
    });
    use bricks_components::RecordColumn::{Number, Owner, Station};
    records.sort_column(Station, false).unwrap();
    measure_zero_gc("record_table_sort", 10_000, || {
        records.sort_column(Number, true).unwrap();
        assert_eq!(records.store.selected_count(), 5);
        core::hint::black_box(records.current_page_keys());
    });
    measure_zero_gc("record_table_layout", 10_000, || {
        records.show_column(Owner, false).unwrap();
        records.change_page_size(3).unwrap();
        assert_eq!(records.table_spec(m1).visible_columns, 3);
        records.show_column(Owner, true).unwrap();
        records.change_page_size(6).unwrap();
        core::hint::black_box(records.table_spec(m1));
    });
    // 只在計數外預留視窗容量。首輪含診斷入列，此後容量耗盡仍逐輪核對拒絕與累計值。
    let mut ledger = Runtime::new(RuntimeBudget {
        max_windows: 1,
        max_mounts_per_window: 1,
        max_intents_per_window: 1,
        max_diagnostics: 1,
    })
    .unwrap();
    let mut current = ledger.create_window().unwrap();
    let mut closed = 0usize;
    measure_zero_gc("window_reuse_ledger", 10_000, || {
        let session = ledger.window_mut(current).unwrap();
        session
            .enqueue_intent(ComponentIntent::ShortcutTriggered {
                window: current,
                action: act1,
            })
            .unwrap();
        assert_eq!(session.finish_close(), 1);
        closed += 1;
        assert_eq!(ledger.abandoned_intents_total(), closed);
        current = ledger.create_window().unwrap();
        assert_eq!(ledger.abandoned_intents_total(), closed);
        assert_eq!(ledger.diagnostic_overflow_count(), closed - 1);
    });
    ledger.finish_shutdown(None);
    let harbor = bricks_components::RecordFilters::default()
        .with(bricks_components::RecordFacet::Harbor, true);
    measure_zero_gc("record_filters_scope", 10_000, || {
        records.apply_filters("241", harbor).unwrap();
        let counts = core::hint::black_box(&records).scope_counts();
        assert_eq!((counts.matched, counts.hidden), (3, 3));
        assert!(counts.warning().is_some());
        records
            .apply_filters("", bricks_components::RecordFilters::default())
            .unwrap();
        assert_eq!(records.scope_counts().hidden, 0);
    });
    // 雙品牌交接與晚到退場。每輪在原槽重開，包含兩張意圖、一次強制清理和重複回覆。
    use bricks_behavior::overlay::dialog::{
        DialogDismiss, DialogStack, DismissOutcome, ReleaseRoute,
    };
    let mut dialogs = DialogStack::<u32, 2>::new().unwrap();
    let geometry = GeometryRevision::try_from(1).unwrap();
    let modal = |id| OpenOverlayRequest {
        overlay_id: OverlayId::try_from(id).unwrap(),
        kind: OverlayKind::Dialog,
        source_scope: Some(ScopeId::try_from(id).unwrap()),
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
        geometry_revision: geometry,
    };
    let quit = DialogDismiss {
        reason: DismissReason::Escape,
        input: None,
        pointer: None,
        geometry,
        composing: false,
    };
    // 先固定來源，量測中只讀取作用域並重排，不把建立品牌的冷路徑計入每次開啟。
    let mut scope = bricks_resolve::ResolvedScope::preset(bricks_tokens::BrandPreset::Frost);
    scope.scope_id = modal(1).source_scope;
    let base_env = bricks_adapters::overlay::OverlayEnvironment {
        font: bricks_tokens::LayoutRevision::try_from(1).unwrap(),
        appearance: bricks_tokens::AppearanceInput::default_light(
            bricks_tokens::EnvironmentRevision::try_from(1).unwrap(),
        ),
        hovered: false,
    };
    measure_zero_gc("dialog_handoff_and_forced_exit", 10_000, || {
        use bricks_behavior::overlay::dialog::{Background, Content, Origin, Subscription};
        let source = MountId::try_from(1).unwrap();
        let origin = Origin::native(source, source);
        let a = dialogs
            .prepare_overlay(modal(1), origin, Content::Interactive)
            .unwrap();
        let saved = Background {
            mount: source,
            position: [12, 34],
            style: 18,
            gutter: 14,
        };
        let mut recipes = bricks_adapters::overlay::OverlayRecipes::default();
        let mut frame = recipes.frame(&dialogs, a, &scope, base_env).unwrap();
        recipes
            .apply(OverlayKind::Dialog, &[("padding", 43), ("shadow", 10)])
            .unwrap();
        let fresh = frame
            .refresh(&mut dialogs, &recipes, &scope, base_env)
            .unwrap();
        assert!(fresh > geometry && dialogs.positioned(a, fresh));
        assert_eq!(dialogs.activate_locked(a, saved), Some(true));
        assert_eq!(
            dialogs
                .request_checked(
                    a,
                    DialogDismiss {
                        reason: DismissReason::OutsidePointer,
                        ..quit
                    },
                    0
                )
                .unwrap(),
            bricks_behavior::overlay::dialog::DismissReport::StaleGeometry
        );
        assert!(dialogs.subscribe(a, Subscription::Observer));
        let b = dialogs
            .prepare_overlay(
                modal(2),
                Origin {
                    parent: Some(a),
                    ..origin
                },
                Content::Number(0),
            )
            .unwrap();
        assert!(dialogs.positioned(b, geometry) && dialogs.activate(b));
        assert_eq!(
            dialogs.request(b, quit, 2).unwrap(),
            DismissOutcome::Accepted
        );
        assert_eq!(dialogs.take_intent(b).unwrap().value, 2);
        assert!(dialogs.handoff(b));
        assert_eq!(dialogs.take_focus(b, true).unwrap().destination, Some(a));
        assert_eq!(
            dialogs.request(a, quit, 1).unwrap(),
            DismissOutcome::Accepted
        );
        assert!(dialogs.force(a));
        assert!(dialogs.unsubscribed(a, Subscription::Observer));
        assert_eq!(dialogs.take_background(a, Some(source)), Some(saved));
        assert!(dialogs.released(a, ReleaseRoute::Forced));
        assert_eq!(dialogs.take_intent(a).unwrap().value, 1);
        assert!(dialogs.released(b, ReleaseRoute::Exit));
        assert!(!dialogs.released(b, ReleaseRoute::Exit));
        assert_eq!(
            (dialogs.depth(), dialogs.occupied(), dialogs.locks()),
            (0, 0, 0)
        );
    });
    // LC-28、LC-29。釋放最後擁有者必然會歸還既有記憶體。將「無新增配置」與完全無配置、釋放的熱路徑分開。
    let budget = RuntimeBudget {
        max_windows: 1,
        max_mounts_per_window: 1,
        max_intents_per_window: 1,
        max_diagnostics: 1,
    };
    for connected in [true, false] {
        let mut frees = 0;
        for _ in 0..10_000 {
            let (mut owner, inbox) = Runtime::with_host(budget, 0).unwrap();
            let monitor = inbox.monitor();
            let id = owner.create_window().unwrap();
            let node = owner.window(id).unwrap().host_ticket().unwrap();
            owner
                .window_mut(id)
                .unwrap()
                .enqueue_intent(ComponentIntent::OverlayDismissed {
                    window: id,
                    overlay: OverlayId::try_from(1).unwrap(),
                    reason_code: 7,
                })
                .unwrap();
            let receiver = connected.then_some(inbox);
            let measured = count(|| {
                drop(owner);
            });
            assert_eq!(
                [
                    measured[0],
                    measured[1],
                    measured[3],
                    measured[4],
                    measured[5]
                ],
                [0; 5]
            );
            frees += measured[2];
            if let Some(receiver) = receiver {
                let mut adopted = receiver.try_take().unwrap();
                assert_eq!(adopted.close_progress().pending, 1);
                assert!(adopted.acknowledge_cleanup(node));
                sink.clear();
                adopted.finish_shutdown(Some(&mut sink));
                assert_eq!(
                    sink.intents,
                    [ComponentIntent::OverlayDismissed {
                        window: id,
                        overlay: OverlayId::try_from(1).unwrap(),
                        reason_code: 7,
                    }]
                );
            }
            let report = monitor.report().unwrap();
            assert_eq!(report.progress.hosts, usize::from(!connected));
            assert_eq!(report.progress.delivered, usize::from(connected));
            assert_eq!(
                report.state == bricks_behavior::RuntimeState::Closed,
                connected
            );
            assert_eq!(report.transferred, connected);
            assert_eq!(report.progress.abandoned, usize::from(!connected));
        }
        eprintln!("[DROP] connected={connected} iters=10000 allocs=0 reallocs=0 deallocs={frees}");
    }
    let (mut hosted, _inbox) = Runtime::with_host(budget, 2).unwrap();
    let mut id = hosted.create_window().unwrap();
    measure_zero_gc("host_cleanup_reuse", 10_000, || {
        let win = hosted.window_mut(id).unwrap();
        let node = win.host_ticket().unwrap();
        let worker = win
            .track_cleanup(bricks_behavior::CleanupKind::Worker)
            .unwrap();
        let subscription = win
            .track_cleanup(bricks_behavior::CleanupKind::Subscription)
            .unwrap();
        win.enqueue_intent(ComponentIntent::ShortcutTriggered {
            window: id,
            action: act1,
        })
        .unwrap();
        win.finish_close();
        assert_eq!(win.close_progress().workers, 1);
        assert!(hosted.acknowledge_cleanup(node));
        assert!(hosted.acknowledge_cleanup(subscription));
        assert!(hosted.acknowledge_cleanup(worker));
        assert!(!hosted.acknowledge_cleanup(worker));
        sink.clear();
        assert_eq!(hosted.dispatch_guarded(id, &mut sink, 1).unwrap(), 1);
        hosted.window_mut(id).unwrap().finish_close();
        id = hosted.create_window().unwrap();
    });
    let last = hosted.window(id).unwrap().host_ticket().unwrap();
    hosted.begin_shutdown();
    assert!(hosted.acknowledge_cleanup(last));
    hosted.finish_shutdown(None);
    rt.finish_shutdown(None);
}

/// <summary>LIST-34。資料量相關操作另列完整執行成本。獨立記錄 60 幀參考線，不以固定命令入口預算代替。</summary>
fn measure_list(work: &str, rows: usize, mut run: impl FnMut()) {
    const SAMPLES: usize = 200;
    let totals = count(|| {
        for _ in 0..SAMPLES {
            core::hint::black_box(&mut run)();
        }
    });
    assert_eq!(totals, [0; 7]);
    let mut ns = [0u64; SAMPLES];
    for value in &mut ns {
        let start = Instant::now();
        core::hint::black_box(&mut run)();
        *value = start.elapsed().as_nanos() as u64;
    }
    ns.sort_unstable();
    let late = ns.iter().filter(|&&n| n > 16_666_667).count();
    eprintln!(
        "[LIST SCALE] {work} rows={rows} samples={SAMPLES} counts=0/0/0/0/0/0/0 p50={}ns p99={}ns max={}ns over_60hz={late}",
        ns[99], ns[197], ns[199]
    );
}

/// <summary>冷資料與索引在計時外建立。第一組從掃描原始整數到完整重排，第二組從定位到取完每個掛載列的語義。</summary>
fn list_scaling() {
    use bricks_list_data::{
        AppliedFilterSet, Join, LogicalRows, RowAccess, SortExecution, SortKind, SortRule,
        SortValue, ValueOrder,
    };
    let mut grid = TableEngine::<2, 2>::new(32);
    for id in 1..=2 {
        grid.register_column(id, true, true, true, ColumnPin::None)
            .unwrap();
        grid.toggle_sort(id, true).unwrap();
    }
    let mut filter = AppliedFilterSet::<usize, 1, 4>::new(Join::All);
    filter
        .replace(1, Join::Any, ValueOrder::Set, &[1, 2, 3])
        .unwrap();
    for len in [32usize, 512, 4096] {
        let values: Vec<_> = (0..len)
            .map(|i| [(i * 157) % 32, (i * 113) % 509])
            .collect();
        let mut indices = vec![0; len];
        measure_list("filter_sort", len, || {
            let mut count = 0;
            for (i, v) in core::hint::black_box(&values).iter().enumerate() {
                if filter.matches(|c| c.matches(|n| *n == v[0] % 4)) {
                    indices[count] = i;
                    count += 1;
                }
            }
            assert_eq!(count, len * 3 / 4);
            let spec = grid
                .sort_spec(SortExecution::Local { complete: true }, |_| {
                    Some(SortRule::new(SortKind::Numeric))
                })
                .unwrap();
            spec.order_indices(
                &mut indices[..count],
                |i| i,
                |i, c| SortValue::Integer(values[i][c.0 as usize - 1] as i64),
            )
            .unwrap();
            core::hint::black_box(&indices[..count]);
        });
    }
    let keys: Vec<_> = (1u32..=100_000).collect();
    let mut scratch = vec![0; keys.len()];
    let mut list = LogicalRows::<_, 2>::new(
        &keys,
        &mut scratch,
        RowAccess::Virtual {
            height: 44,
            overscan: 3,
        },
    )
    .unwrap();
    list.scroll(0, 880).unwrap();
    list.set_checked(10, true).unwrap();
    list.set_checked(90_001, true).unwrap();
    let mut key = 1u32;
    measure_list("focus_window", keys.len(), || {
        key = (key - 1 + 3600) % 100_000 + 1;
        let range = list.focus_key(key).unwrap().range;
        for i in range.start_index..range.end_index_exclusive {
            core::hint::black_box(list.at(i).unwrap());
        }
    });
}
