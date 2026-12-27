//! ARCH-36 的 GTK4 程序內重播。每一輪都建立實際頂層和原生表面，透明且不取焦點。
//! 經由 GtkText 發出預編輯訊號，沒有呼叫系統輸入法。Rust 計數與程序常駐量分列。
#[cfg(target_os = "macos")]
#[path = "gtk4_windows/memory.rs"]
mod memory;

use bricks_behavior::{
    CleanupKind, CompletionPool, ComponentIntent, IntentSink, Runtime, RuntimeBudget, RuntimeState,
    ShutdownReport, Terminal,
};
use bricks_components::apps::{FIELD_WORKSPACE_NAME, SettingsPresenter};
use bricks_gtk4::{EntryEvent, EntryWatch, Sheet, button, entry};
use bricks_resolve::ComponentVariant;
use bricks_tokens::{IdAllocator, ThemeMode};
use gtk4::{Box as Column, Label, Orientation, Widget, Window, glib, prelude::*};
use stats_alloc::{INSTRUMENTED_SYSTEM, StatsAlloc};
use std::{
    alloc::System,
    cell::{Cell, RefCell},
    error::Error,
    rc::Rc,
    time::{Duration, Instant},
};

#[global_allocator]
static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const WARMUP: usize = 20;
const CYCLES: usize = 1000;
// 在測量前預留 4 KiB 的程序級一次性快取差額，任何未釋放的受測物件仍直接失敗。
const MAX_EXTRA_BYTES: i128 = 4096;

/// <summary>預熱前用已知大小驗證計數器包含重配和釋放。</summary>
fn calibrate() {
    let before = ALLOCATOR.stats();
    let mut bytes = vec![0u8; 1024];
    bytes.reserve_exact(1024);
    std::hint::black_box(&bytes);
    let allocated = ALLOCATOR.stats();
    drop(bytes);
    let after = ALLOCATOR.stats();
    assert_eq!(allocated.bytes_allocated - before.bytes_allocated, 2048);
    assert_eq!(allocated.reallocations - before.reallocations, 1);
    assert_eq!(after.bytes_deallocated - before.bytes_deallocated, 2048);
}

/// <summary>重配的位元組差已由配置器歸入配置或釋放，不能再計一次。</summary>
fn live_bytes() -> i128 {
    let stats = ALLOCATOR.stats();
    (stats.bytes_allocated as i128) - (stats.bytes_deallocated as i128)
}

/// <summary>只讀取本程序的常駐頁量，平台沒有 ps 時留空。</summary>
fn rss_kib() -> Option<u64> {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    std::str::from_utf8(&out.stdout).ok()?.trim().parse().ok()
}

/// <summary>只在目前執行緒推進 GTK 主迴圈。超時保留發生階段，不自動略過樣本。</summary>
fn pump(stage: &str, mut done: impl FnMut() -> bool) -> Result<()> {
    let ctx = glib::MainContext::default();
    let until = Instant::now() + Duration::from_secs(3);
    while !done() {
        if Instant::now() > until {
            return Err(format!("逾時 {stage}").into());
        }
        if !ctx.iteration(false) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    Ok(())
}

/// <summary>只觀察已接受的原生按鈕操作，交付通知不重複執行儲存。</summary>
#[derive(Default)]
struct Observer {
    received: Option<ComponentIntent>,
    count: usize,
}

impl IntentSink for Observer {
    /// <summary>進入接收器即記一次，重送不能被相同的事件值掩蓋。</summary>
    fn dispatch(&mut self, event: ComponentIntent) {
        self.received = Some(event);
        self.count += 1;
    }
}

/// <summary>辨認實際裝在控制項上的新增類別。以只讀查詢驗證名稱已存在，觀測本身不新增原生字串。</summary>
fn style_class(widget: &Column, original: &[glib::GString]) -> Result<u32> {
    use glib::translate::IntoGlib;
    let names = widget.css_classes();
    let mut current = names.iter().filter(|name| !original.contains(name));
    let label = current.next().ok_or("缺少樣式標記")?;
    if current.next().is_some() || !original.iter().all(|name| names.contains(name)) {
        return Err("樣式標記重複或移除外部類別".into());
    }
    Ok(glib::Quark::try_from_str(label)
        .ok_or("原生表缺少標記")?
        .into_glib())
}

struct Report {
    class_ids: [u32; 2],
    route: &'static str,
    last: &'static str,
    receipt: ShutdownReport,
    generation: u64,
    deliveries: usize,
    frames: u32,
    completed: bool,
    late_rejected: bool,
    subscriptions: usize,
    live_widgets: usize,
    close_count: u32,
}

/// <summary>單輪元件、樣式、關閉終態、延遲回覆與訂閱歸還檢查。</summary>
fn cycle(index: usize, ids: &mut IdAllocator) -> Result<Report> {
    let (mut runtime, inbox) = Runtime::with_host(
        RuntimeBudget {
            max_windows: 1,
            max_mounts_per_window: 4,
            max_intents_per_window: 1,
            max_diagnostics: 2,
        },
        6,
    )?;
    let monitor = inbox.monitor();
    let (id, window) = runtime.try_create_window(|_| {
        Ok(Window::builder()
            .title("鏽磚 · 生命週期驗證")
            .default_width(300)
            .default_height(120)
            .decorated(false)
            .focusable(false)
            .build())
    })?;
    let action = ids.next_id()?;
    let mount = runtime.mount(id, None)?;
    let model = Rc::new(RefCell::new(SettingsPresenter::new(
        runtime.mount(id, None)?,
        runtime.mount(id, None)?,
        runtime.mount(id, None)?,
        mount,
        action,
    )?));
    let request = ids.next_id()?;
    let mut pool = CompletionPool::<1>::new()?;
    let completion = pool.reserve(request)?;
    let win = runtime.window_mut(id).ok_or("缺少視窗")?;
    let node = win.host_ticket().ok_or("缺少銷毀票")?;
    let worker = win.track_cleanup(CleanupKind::Worker)?;
    let style = win.track_cleanup(CleanupKind::Resource)?;
    let watches = [
        win.track_cleanup(CleanupKind::Subscription)?,
        win.track_cleanup(CleanupKind::Subscription)?,
        win.track_cleanup(CleanupKind::Subscription)?,
        win.track_cleanup(CleanupKind::Subscription)?,
    ];
    let intent = ComponentIntent::ButtonActivated {
        window: id,
        mount,
        action,
        request,
    };
    // 回呼不擁有執行期。交出原始擁有者後再按一次，舊回呼不能復活已關閉視窗。
    let owner = Rc::new(RefCell::new(Some(runtime)));
    window.set_opacity(0.);
    let column = Column::new(Orientation::Vertical, 4);
    let label = Label::new(Some("工作區名稱"));
    let editor = entry(&model.borrow().draft.name, &label);
    let trigger = button("提交", ComponentVariant::Primary, true);
    let text = editor
        .delegate()
        .and_then(|value| value.downcast::<gtk4::Text>().ok())
        .ok_or("缺少文字代理")?;
    let events = Rc::new(Cell::new(0u32));
    let listener = Rc::new(());
    let watch = {
        let events = events.clone();
        let model = model.clone();
        let token = listener.clone();
        EntryWatch::attach(&editor, move |entry, event| {
            let _keep = &token;
            let mut p = model.borrow_mut();
            events.set(events.get() + 1);
            let edit = match event {
                EntryEvent::Composing => {
                    p.form.set_composing(Some(FIELD_WORKSPACE_NAME));
                    false
                }
                EntryEvent::Finished { edited } => {
                    p.form.finish_composing(FIELD_WORKSPACE_NAME) && edited
                }
                EntryEvent::Changed => true,
            };
            if edit && let Err(e) = p.edit_name(&entry.text()) {
                eprintln!("{}", e.code);
            }
        })?
    };
    let on_click = {
        let token = listener.clone();
        let model = model.clone();
        let weak = Rc::downgrade(&owner);
        trigger.connect_clicked(move |_| {
            let _keep = &token;
            let Some(owner) = weak.upgrade() else {
                return;
            };
            let mut slot = owner.borrow_mut();
            let Some(rt) = slot.as_mut() else {
                return;
            };
            let begin = rt.run_host_callback(id, || model.borrow_mut().begin_save(request));
            if begin.is_ok()
                && let Some(win) = rt.window_mut(id)
            {
                let _queued = win.enqueue_intent(intent);
            }
        })
    };
    let closed = Rc::new(Cell::new(0));
    let close_id = {
        let token = listener.clone();
        let count = closed.clone();
        window.connect_close_request(move |_| {
            let _keep = &token;
            count.set(count.get() + 1);
            glib::Propagation::Proceed
        })
    };
    column.append(&label);
    column.append(&editor);
    column.append(&trigger);
    window.set_child(Some(&column));
    let widgets: [Widget; 4] = [
        column.clone().upcast(),
        label.clone().upcast(),
        editor.clone().upcast(),
        trigger.clone().upcast(),
    ];
    let weak = widgets.each_ref().map(|widget| widget.downgrade());
    let weak_window = window.downgrade();
    let weak_text = text.downgrade();
    let mut sheet = None;
    let display = WidgetExt::display(&window);
    let original = column.css_classes();
    Sheet::prepare(&display, model.borrow().publisher.current(), None)?
        .install(&widgets, &mut sheet)?;
    let light = style_class(&column, &original)?;
    window.set_visible(true);
    let surface = window.surface().ok_or("未建立原生表面")?;
    surface.set_input_region(Some(&gtk4::cairo::Region::create()));
    let weak_surface = surface.downgrade();
    let clock = window.frame_clock().ok_or("沒有繪製時鐘")?;
    let frames = Rc::new(Cell::new(0u32));
    let paint_id = {
        let token = listener.clone();
        let frames = frames.clone();
        clock.connect_after_paint(move |_| {
            let _keep = &token;
            frames.set(frames.get() + 1);
        })
    };
    window.queue_draw();
    pump("首次映射和繪製", || {
        window.is_mapped() && surface.is_mapped() && frames.get() > 0
    })?;
    text.emit_by_name::<()>("preedit-changed", &[&"bei"]);
    assert!(watch.is_composing() && model.borrow().form.is_composing());
    let before = frames.get();
    model.borrow_mut().preview_mode(ThemeMode::Dark)?;
    Sheet::prepare(&display, model.borrow().publisher.current(), None)?
        .install(&widgets, &mut sheet)?;
    let dark = style_class(&column, &original)?;
    assert_ne!(light, dark);
    window.queue_draw();
    pump("明暗發布後繪製", || frames.get() > before)?;
    assert!(sheet.as_ref().is_some_and(Sheet::healthy));
    trigger.emit_clicked();
    assert!(!model.borrow().save_slot.is_busy());
    editor.set_text("北");
    assert_ne!(model.borrow().draft.name, "北");
    text.emit_by_name::<()>("preedit-changed", &[&""]);
    assert_eq!(model.borrow().draft.name, "北");
    assert_eq!(events.get(), 2);
    trigger.emit_clicked();
    assert!(model.borrow().save_slot.is_busy());
    if index.is_multiple_of(2) {
        assert!(model.borrow_mut().finish_save(request, true)?);
    } else {
        assert!(model.borrow_mut().cancel_save(request));
    }
    let baseline = model.borrow().baseline.clone();
    let completed = baseline == model.borrow().draft;
    assert_eq!(completed, index.is_multiple_of(2));
    let terminal = if completed {
        Terminal::Completed
    } else {
        Terminal::Cancelled
    };
    assert!(pool.settle(completion, terminal));
    assert_eq!(pool.begin_close(), 0);
    assert_eq!(pool.occupied(), 1);
    let mut runtime = owner.borrow_mut().take().ok_or("遺失執行期")?;
    let before = runtime.close_progress();
    assert_eq!(
        (
            before.pending,
            before.hosts,
            before.workers,
            before.resources,
            before.subscriptions
        ),
        (1, 1, 1, 1, 4)
    );
    // 四組輪流驗證明確結案、執行中移交、停止新工作後移交及宿主先停止。
    // 每四輪交換提交成功和取消的分組，使每一種路徑都覆蓋兩種業務終態。
    let phase = (index / 4 + 1) % 2;
    let route = ["explicit", "transfer", "continue", "stopped"][(index % 4) ^ phase];
    let mut current = match route {
        "explicit" => Some(runtime),
        "stopped" => {
            drop(inbox);
            drop(runtime);
            None
        }
        _ => {
            if route == "continue" {
                runtime.finish_shutdown(None);
            }
            drop(runtime);
            let adopted = inbox.try_take().ok_or("滿載移交失敗")?;
            assert!(inbox.try_take().is_none());
            Some(adopted)
        }
    };
    let mut observer = Observer::default();
    let mut generation = 0;
    if let Some(rt) = current.as_mut() {
        assert_eq!(rt.close_progress(), before);
        rt.finish_shutdown(Some(&mut observer));
        rt.finish_shutdown(Some(&mut observer));
        generation = rt.window(id).ok_or("移交視窗遺失")?.close_generation();
        assert_eq!(generation, 1);
        assert_eq!((observer.count, observer.received), (1, Some(intent)));
        assert_eq!(rt.state(), RuntimeState::Quiescing);
        assert!(monitor.report().is_none());
    }
    trigger.emit_clicked();
    assert!(!model.borrow().save_slot.is_busy());
    drop(watch);
    trigger.disconnect(on_click);
    clock.disconnect(paint_id);
    drop(sheet);
    assert_eq!(column.css_classes(), original);
    window.close();
    pump("視窗關閉", || {
        closed.get() == 1 && !window.is_mapped() && !surface.is_mapped()
    })?;
    window.disconnect(close_id);
    let subscriptions = Rc::strong_count(&listener) - 1;
    assert_eq!(subscriptions, 0);
    if let Some(rt) = current.as_mut() {
        for ticket in watches {
            assert!(rt.acknowledge_cleanup(ticket));
        }
        assert!(rt.acknowledge_cleanup(style));
        rt.finish_shutdown(None);
        assert_eq!(rt.state(), RuntimeState::Quiescing);
        assert_eq!(rt.close_progress().subscriptions, 0);
    }
    // 在關閉後送入延遲文字和業務完成，驗證解除訂閱與舊請求均無公開效果。
    let arrived = Rc::new(Cell::new(None));
    {
        let editor = editor.clone();
        let model = model.clone();
        let arrived = arrived.clone();
        glib::idle_add_local_once(move || {
            editor.set_text("舊輸入");
            let rejected = model.borrow_mut().finish_save(request, true).is_err();
            arrived.set(Some(rejected));
        });
    }
    pump("關閉後回覆", || arrived.get().is_some())?;
    let late_rejected = arrived.get() == Some(true);
    assert!(late_rejected);
    assert_eq!(events.get(), 2);
    assert_eq!(model.borrow().draft.name, "北");
    assert_eq!(model.borrow().baseline, baseline);
    assert!(!model.borrow().save_slot.is_busy());
    assert_eq!(Rc::strong_count(&model), 1);
    drop((
        model, window, surface, clock, widgets, column, label, editor, text, trigger,
    ));
    let remaining = || {
        usize::from(weak_window.upgrade().is_some())
            + usize::from(weak_text.upgrade().is_some())
            + usize::from(weak_surface.upgrade().is_some())
            + weak.iter().filter(|w| w.upgrade().is_some()).count()
    };
    pump("物件歸還", || remaining() == 0)?;
    // 主迴圈回覆和弱參考已實際歸還。工作者退出用單執行緒完成池模擬，分別延後兩種確認。
    assert!(pool.worker_exited(completion));
    assert!(pool.is_closed());
    let mut last = "unconfirmed";
    if let Some(rt) = current.as_mut() {
        let (first, second) = if (index / 8).is_multiple_of(2) {
            (worker, node)
        } else {
            (node, worker)
        };
        assert!(rt.acknowledge_cleanup(first));
        rt.finish_shutdown(None);
        assert_eq!(rt.state(), RuntimeState::Quiescing);
        assert!(monitor.report().is_none());
        let waiting = rt.close_progress();
        last = match (waiting.hosts, waiting.workers) {
            (1, 0) => "host",
            (0, 1) => "worker",
            _ => return Err("關閉進度不符".into()),
        };
        assert!(rt.acknowledge_cleanup(second));
        assert!(!rt.acknowledge_cleanup(first));
        rt.finish_shutdown(Some(&mut observer));
        assert_eq!(rt.state(), RuntimeState::Closed);
    }
    drop(current);
    let receipt = monitor.report().ok_or("未取得終態收據")?;
    assert_eq!(
        receipt.transferred,
        matches!(route, "transfer" | "continue")
    );
    assert_eq!(receipt.progress.delivered, observer.count);
    assert_eq!(receipt.progress.abandoned, usize::from(route == "stopped"));
    assert_eq!(receipt.diagnostic.is_some(), route == "stopped");
    Ok(Report {
        class_ids: [light, dark],
        receipt,
        route,
        generation,
        last,
        deliveries: observer.count,
        frames: frames.get(),
        completed,
        late_rejected,
        subscriptions,
        live_widgets: remaining(),
        close_count: closed.get(),
    })
}

/// <summary>輸出逐輪資源曲線，將短程診斷與完整一千輪分開。</summary>
fn main() -> Result<()> {
    let short = std::env::args().any(|arg| arg == "--quick");
    let profile = std::env::args().any(|arg| arg == "--mac-memory");
    let blank = std::env::args().any(|arg| arg == "--mac-blank");
    if blank && (profile || short) {
        return Err("空白對照不可與其他取樣模式混用".into());
    }
    if (profile || blank) && !cfg!(target_os = "macos") {
        return Err("原生配置區診斷僅支援 macOS".into());
    }
    let cycles = if short { 3 } else { CYCLES };
    calibrate();
    gtk4::init()?;
    #[cfg(target_os = "macos")]
    if blank {
        return memory::blank();
    }
    #[cfg(target_os = "macos")]
    if profile {
        memory::calibrate()?;
    }
    let mut ids = IdAllocator::new();
    let toplevels = Window::list_toplevels().len();
    let classes = if profile {
        ",light_class,dark_class"
    } else {
        ""
    };
    println!(
        "cycle,paint_callbacks,save,late_rejected,subscriptions,live_widgets,live_rust_bytes,delta_rust_bytes,rss_kib,elapsed_us,close_count,route,close_generation,last_pending,transferred,accepted,callbacks,delivered,abandoned,unconfirmed_hosts,unconfirmed_workers,unconfirmed_subscriptions,unconfirmed_resources,runtime_closed{classes}"
    );
    let mut base = 0;
    let mut peak = 0;
    let mut last = 0;
    let mut max_delta = 0;
    for step in 1..=cycles + WARMUP {
        let start = Instant::now();
        let report = cycle(step, &mut ids).map_err(|e| format!("第 {step} 輪 {e}"))?;
        assert_eq!(Window::list_toplevels().len(), toplevels);
        if step < WARMUP {
            continue;
        }
        let row = step - WARMUP;
        let rss = if row.is_multiple_of(25) || row == cycles {
            rss_kib()
        } else {
            None
        };
        #[cfg(target_os = "macos")]
        if profile && row.is_multiple_of(100) {
            memory::sample(row)?;
        }
        let live = live_bytes();
        if row == 0 {
            base = live;
        }
        let delta = live - base;
        max_delta = max_delta.max(delta);
        peak = peak.max(rss.unwrap_or_default());
        last = delta;
        let save = if report.completed {
            "completed"
        } else {
            "cancelled"
        };
        let p = report.receipt.progress;
        let labels = if profile {
            format!(",{},{}", report.class_ids[0], report.class_ids[1])
        } else {
            String::new()
        };
        println!(
            "{row},{},{save},{},{},{},{live},{delta},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}{labels}",
            report.frames,
            u8::from(report.late_rejected),
            report.subscriptions,
            report.live_widgets,
            rss.map(|n| { n.to_string() }).unwrap_or_default(),
            start.elapsed().as_micros(),
            report.close_count,
            report.route,
            report.generation,
            report.last,
            u8::from(report.receipt.transferred),
            p.accepted,
            report.deliveries,
            p.delivered,
            p.abandoned,
            p.hosts,
            p.workers,
            p.subscriptions,
            p.resources,
            u8::from(report.receipt.state == RuntimeState::Closed),
        );
    }
    eprintln!(
        "完成 {cycles} 輪，Rust 最大增量 {max_delta}，末輪增量 {last}，程序常駐量取樣峰值 {peak} KiB"
    );
    if max_delta > MAX_EXTRA_BYTES {
        return Err("Rust 存活位元組超出預登記的 4 KiB 差額".into());
    }
    Ok(())
}
