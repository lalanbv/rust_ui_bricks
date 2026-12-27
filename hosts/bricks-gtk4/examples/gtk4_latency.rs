//! ARCH-35，透明小視窗的原生點擊訊號與真實幀時鐘，無實體指標或顯示器掃描輸出。
//! 整段測試在圖形主執行緒，預先規劃絕對時間，受測時不輸出檔案。
use bricks_behavior::{ButtonBinding, ComponentIntent, IntentSink, Runtime, RuntimeBudget};
use bricks_gtk4::button;
use bricks_resolve::ComponentVariant;
use bricks_tokens::{ActionId, BricksError, InputId, RequestId, WindowId};
use gtk4::{Grid, Label, Window, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    error::Error,
    io::{BufWriter, Write},
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const WIDTH: usize = 32;
const LIMIT: usize = 992;

#[derive(Clone, Copy)]
struct Event {
    group: &'static str,
    seed: usize,
    target: usize,
    due: u64,
    enter: u64,
    queued: u64,
    dispatch: u64,
    request: Option<RequestId>,
    status: &'static str,
}

struct Trace {
    events: Vec<Event>,
    index: usize,
    origin: Instant,
    runtime: Runtime,
    window: WindowId,
    bindings: Vec<ButtonBinding>,
}

impl Trace {
    /// <summary>預先掛載三十二個獨立動作。每個突發輪次都遍歷全部掛載。</summary>
    fn new(events: Vec<Event>) -> Result<Self> {
        let mut runtime = Runtime::new(RuntimeBudget {
            max_windows: 1,
            max_mounts_per_window: WIDTH,
            max_intents_per_window: LIMIT,
            ..RuntimeBudget::default()
        })?;
        let window = runtime.create_window()?;
        let mut bindings = Vec::with_capacity(WIDTH);
        for i in 1..=WIDTH {
            bindings.push(ButtonBinding::mount(
                &mut runtime,
                window,
                ActionId::try_from(i as u64)?,
            )?);
        }
        Ok(Self {
            events,
            index: 0,
            origin: Instant::now(),
            runtime,
            window,
            bindings,
        })
    }

    /// <summary>回呼入口先讀時鐘，再做資格檢查、動作預留與固定佇列入列。</summary>
    fn receive(&mut self, target: usize, start: Instant) {
        let index = self.index;
        let Some(event) = self.events.get_mut(index) else {
            return;
        };
        self.index += 1;
        event.enter = (start - self.origin).as_nanos() as u64;
        if event.target != target {
            event.status = "wrong_target";
            return;
        }
        let binding = &mut self.bindings[target];
        let result = InputId::try_from((index + 1) as u64)
            .and_then(|id| binding.capture(id, false))
            .and_then(|ticket| binding.activate(&mut self.runtime, ticket, false));
        event.queued = self.origin.elapsed().as_nanos() as u64;
        match result {
            Ok(request) => {
                event.request = Some(request);
                event.status = "accepted";
            }
            Err(error) => {
                event.status = error.code;
            }
        }
    }
}

struct Receiver {
    start: Instant,
    arrived: Option<(u64, ComponentIntent)>,
}
impl IntentSink for Receiver {
    /// <summary>分派入口只讀取單調時鐘，業務處理與更新畫面另算。</summary>
    fn dispatch(&mut self, intent: ComponentIntent) {
        let now = self.start.elapsed().as_nanos() as u64;
        self.arrived = Some((now, intent));
    }
}

/// <summary>接收器已準備好才移出一筆，結束宿主狀態借用後再進入分派。</summary>
fn deliver(trace: &RefCell<Trace>, cursor: &mut usize, receiver: &mut Receiver) -> Result<()> {
    let end = trace.borrow().index;
    while *cursor < end {
        let index = *cursor;
        *cursor += 1;
        let event = trace.borrow().events[index];
        let Some(request) = event.request else {
            continue;
        };
        let intent = {
            let mut state = trace.borrow_mut();
            let win = state.window;
            state
                .runtime
                .window_mut(win)
                .and_then(|s| s.take_intent())
                .ok_or("接受後未入列")?
        };
        receiver.dispatch(intent);
        let (when, record) = receiver.arrived.take().ok_or("接收器未記錄")?;
        let mut state = trace.borrow_mut();
        let binding = &mut state.bindings[event.target];
        if !matches!(record,ComponentIntent::ButtonActivated{mount,request:id,..} if id==request && mount==binding.mount_id())
            || !binding.settle(request)
        {
            return Err("錯序或重複結案".into());
        }
        state.events[index].dispatch = when;
        state.events[index].status = "dispatched";
    }
    Ok(())
}

/// <summary>時間由批次序號直接計算，上一輪的實際完成時間不影響下一輪的預定到達時間。</summary>
fn plan(quick: bool) -> Vec<Event> {
    let mut events = Vec::with_capacity(22_000);
    let mut offset = 0;
    for (group, batches, width, rate) in [
        ("warm", 12, WIDTH, 60),
        ("normal", if quick { 60 } else { 10_800 }, 1, 60),
        ("burst", if quick { 10 } else { 320 }, WIDTH, 10),
    ] {
        for batch in 0..batches {
            let seed = 1 + batch % 100;
            let start = (seed * 17 + batch / 100 * 7) % WIDTH;
            let stride = 2 * ((seed * 13 + batch / 100) % 16) + 1;
            for j in 0..width {
                events.push(Event {
                    group,
                    seed,
                    target: (start + stride * j) % WIDTH,
                    due: offset + batch as u64 * 1_000_000_000 / rate,
                    enter: 0,
                    queued: 0,
                    dispatch: 0,
                    request: None,
                    status: "missing",
                });
            }
        }
        offset += batches as u64 * 1_000_000_000 / rate;
    }
    events
}

/// <summary>停消費時灌滿一般槽，保留獨立取消和關閉入口。關閉後只交付已接受工作，每輪最多三十二筆。</summary>
fn overload(out: &mut impl Write) -> Result<()> {
    let mut runtime = Runtime::new(RuntimeBudget {
        max_windows: 1,
        max_intents_per_window: LIMIT,
        ..RuntimeBudget::default()
    })?;
    let w = runtime.create_window()?;
    let mut button = ButtonBinding::mount(&mut runtime, w, ActionId::try_from(1)?)?;
    let cancelled = button.capture(InputId::try_from(1)?, false)?;
    let mut samples = Vec::with_capacity(LIMIT + 1);
    let start = Instant::now();
    let mut receiver = Receiver {
        start,
        arrived: None,
    };
    for i in 1..=LIMIT + 1 {
        let intent = ComponentIntent::ShortcutTriggered {
            window: w,
            action: ActionId::try_from(i as u64)?,
        };
        let before = start.elapsed().as_nanos();
        let accepted = runtime
            .window_mut(w)
            .ok_or("視窗失效")?
            .enqueue_intent(intent);
        let after = start.elapsed().as_nanos();
        if i <= LIMIT {
            accepted?;
        } else if accepted != Err(BricksError::quota("intent.queue_full")) {
            return Err("拒絕位置異常".into());
        }
        samples.push((before, after, 0));
    }
    button.cancel_input();
    if button.activate(&mut runtime, cancelled, false)
        != Err(BricksError::stale("button.stale_input"))
    {
        return Err("取消未生效".into());
    }
    let session = runtime.window_mut(w).ok_or("關閉目標不存在")?;
    session.begin_close();
    let close = start.elapsed().as_nanos();
    if session.enqueue_intent(ComponentIntent::ShortcutTriggered {
        window: w,
        action: ActionId::try_from(1)?,
    }) != Err(BricksError::stale("window.closed"))
    {
        return Err("關閉後仍能入列".into());
    }
    for (batch, chunk) in samples[..LIMIT].chunks_mut(WIDTH).enumerate() {
        for (i, slot) in chunk.iter_mut().enumerate() {
            let intent = session.take_intent().ok_or("一般意圖遺失")?;
            receiver.dispatch(intent);
            let (end, record) = receiver.arrived.take().ok_or("無交付記錄")?;
            if !matches!(record,ComponentIntent::ShortcutTriggered{action,..} if action.raw()==(batch*WIDTH+i+1) as u64)
            {
                return Err("交付順序異常".into());
            }
            slot.2 = end;
        }
        assert_eq!(session.pending_intent_count(), LIMIT - (batch + 1) * WIDTH);
    }
    assert_eq!(session.finish_close(), 0);
    let new = runtime.create_window()?;
    let session = runtime.window_mut(new).ok_or("無法重用視窗")?;
    session.enqueue_intent(ComponentIntent::ShortcutTriggered {
        window: new,
        action: ActionId::try_from(1)?,
    })?;
    receiver.dispatch(session.take_intent().ok_or("恢復後事件遺失")?);
    let recovery = start.elapsed().as_nanos();
    runtime.finish_shutdown(None);
    writeln!(
        out,
        "sequence,enter_ns,queued_ns,dispatch_ns,close_ns,recovered_ns,status"
    )?;
    for (i, (enter, queued, dispatch)) in samples.iter().enumerate() {
        let status = if i < LIMIT { "dispatched" } else { "full" };
        writeln!(
            out,
            "{},{enter},{queued},{dispatch},{close},{recovery},{status}",
            i + 1
        )?;
    }
    Ok(())
}

/// <summary>以不取焦點的已映射表面記錄繪製回合，透明視窗不代表可見呈現或實機點擊。</summary>
fn main() -> Result<()> {
    let output = PathBuf::from(std::env::args_os().nth(1).ok_or("需要輸出目錄")?);
    let quick = std::env::args().any(|s| s == "--quick");
    std::fs::create_dir_all(&output)?;
    let file = |name: &str| std::fs::File::create(output.join(name)).map(BufWriter::new);
    gtk4::init()?;
    let trace = Rc::new(RefCell::new(Trace::new(plan(quick))?));
    let window = Window::builder()
        .decorated(false)
        .focusable(false)
        .default_width(300)
        .default_height(160)
        .build();
    window.set_opacity(0.);
    let grid = Grid::new();
    let label = Label::new(Some("待命"));
    grid.attach(&label, 0, 0, 8, 1);
    let mut buttons = Vec::new();
    let reentry = Rc::new(Cell::new(0));
    for target in 0..WIDTH {
        let b = button(&format!("{target}"), ComponentVariant::Secondary, true);
        let state = trace.clone();
        let lost = reentry.clone();
        let id = b.connect_clicked(move |_| {
            let start = Instant::now();
            if let Ok(mut trace) = state.try_borrow_mut() {
                trace.receive(target, start);
            } else {
                lost.set(lost.get() + 1);
            }
        });
        grid.attach(&b, (target % 8) as i32, 1 + (target / 8) as i32, 1, 1);
        buttons.push((b, id));
    }
    window.set_child(Some(&grid));
    window.set_visible(true);
    let surface = window.surface().ok_or("缺少原生表面")?;
    surface.set_input_region(Some(&gtk4::cairo::Region::create()));
    let clock = window.frame_clock().ok_or("缺少幀時鐘")?;
    let frames = Rc::new(RefCell::new(Vec::with_capacity(30000)));
    let frame_start = Rc::new(Cell::new(None));
    let origin = Instant::now();
    let start = frame_start.clone();
    let before = clock.connect_before_paint(move |_| {
        start.set(Some(origin.elapsed().as_nanos()));
    });
    let buffer = frames.clone();
    let after = clock.connect_after_paint(move |_| {
        if let Some(begin) = frame_start.take() {
            buffer
                .borrow_mut()
                .push((begin, origin.elapsed().as_nanos()));
        }
    });
    trace.borrow_mut().origin = origin;
    let mut receiver = Receiver {
        start: origin,
        arrived: None,
    };
    let mut cursor = 0;
    let ctx = glib::MainContext::default();
    let count = trace.borrow().events.len();
    let until = trace.borrow().events[count - 1].due + 5_000_000_000;
    let mut index = 0;
    let mut last_paint = 0;
    loop {
        if origin.elapsed().as_nanos() > u128::from(until) {
            return Err("幀或訊號逾時".into());
        }
        if index < count {
            let event = trace.borrow().events[index];
            if origin.elapsed().as_nanos() >= u128::from(event.due) {
                while index < count && trace.borrow().events[index].due == event.due {
                    let target = trace.borrow().events[index].target;
                    buttons[target].0.emit_clicked();
                    index += 1;
                    if trace.borrow().index != index {
                        return Err("訊號數量不符".into());
                    }
                }
                deliver(&trace, &mut cursor, &mut receiver)?;
                label.set_label(&format!("已處理 {index}"));
                window.queue_draw();
                last_paint = frames.borrow().len();
            }
        } else if frames.borrow().len() > last_paint {
            break;
        }
        if !ctx.iteration(false) {
            let next = trace.borrow().events.get(index).map_or(1_000_000, |e| {
                e.due.saturating_sub(origin.elapsed().as_nanos() as u64)
            });
            std::thread::sleep(Duration::from_nanos(next.min(1_000_000)));
        }
    }
    assert_eq!(reentry.get(), 0);
    assert!(surface.is_mapped() && window.is_mapped());
    clock.disconnect(before);
    clock.disconnect(after);
    for (b, id) in buttons {
        b.disconnect(id);
    }
    window.close();
    let mut state = trace.borrow_mut();
    state.runtime.finish_shutdown(None);
    assert!(state.bindings.iter().all(|b| { !b.is_busy() }));
    let mut events = file("events.csv")?;
    writeln!(
        events,
        "group,seed,target,due_ns,enter_ns,queued_ns,dispatch_ns,request,status"
    )?;
    for e in &state.events {
        writeln!(
            events,
            "{},{},{},{},{},{},{},{},{}",
            e.group,
            e.seed,
            e.target,
            e.due,
            e.enter,
            e.queued,
            e.dispatch,
            e.request.map_or(0, RequestId::raw),
            e.status
        )?;
    }
    events.flush()?;
    let mut paint = file("frames.csv")?;
    writeln!(paint, "before_ns,after_ns")?;
    for (a, b) in frames.borrow().iter() {
        writeln!(paint, "{a},{b}")?;
    }
    paint.flush()?;
    let mut load = file("overload.csv")?;
    overload(&mut load)?;
    load.flush()?;
    Ok(())
}
