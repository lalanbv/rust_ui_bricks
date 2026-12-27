//! ARCH-28、34。以原生繪製時鐘逐輪推進，同步驗證工作者延遲、視窗進度與回收順序。
//! 阻塞只出現在有期限的應用工作者。兩扇視窗都不取焦點，按鈕由測試主動發出訊號。
use bricks_behavior::{
    CleanupKind, CompletionPool, ComponentIntent, FieldOwnership, IntentSink, Runtime,
    RuntimeBudget, RuntimeState, Terminal, TextField, TextQueue, WindowLifecycle,
    runtime::{TurnBudget, WorkClass, WorkCounts},
};
use bricks_gtk4::button;
use bricks_resolve::ComponentVariant;
use bricks_tokens::{BricksError, MountId, WindowId};
use gtk4::{Button, Window, glib, prelude::*};
use std::{
    cell::Cell,
    error::Error,
    rc::Rc,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// <summary>主執行緒只用非阻塞查詢，在可重入的事件迴圈內不持有視窗借用或鎖。</summary>
fn poll<T>(stage: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let end = Instant::now() + Duration::from_secs(4);
    let ctx = glib::MainContext::default();
    loop {
        if let Some(value) = probe()? {
            return Ok(value);
        }
        if Instant::now() >= end {
            return Err(format!("逾時 {stage}").into());
        }
        if !ctx.iteration(false) {
            thread::sleep(Duration::from_millis(1));
        }
    }
}

/// <summary>只輪詢既有回覆。斷線單獨失敗，空佇列才讓事件迴圈繼續。</summary>
fn receive<T>(rx: &Receiver<T>) -> Result<T> {
    poll("工作者回覆", || match rx.try_recv() {
        Ok(value) => Ok(Some(value)),
        Err(TryRecvError::Empty) => Ok(None),
        Err(error) => Err(error.into()),
    })
}

struct Panel {
    id: WindowId,
    mount: MountId,
    window: Window,
    trigger: Button,
    clicks: Rc<Cell<i64>>,
    frames: Rc<Cell<usize>>,
    paint: glib::SignalHandlerId,
}

impl Panel {
    /// <summary>透過鏽磚原生按鈕接收操作。訊號只保存單調票號，業務交付由寫入者進行。</summary>
    fn open(rt: &mut Runtime) -> Result<Self> {
        let (id, window) = rt.try_create_window(|_| {
            Ok(Window::builder()
                .title("鏽磚 · 交付壓力驗證")
                .default_width(240)
                .default_height(80)
                .decorated(false)
                .focusable(false)
                .build())
        })?;
        let mount = rt.mount(id, None)?;
        window.set_opacity(0.);
        let trigger = button("新增操作", ComponentVariant::Primary, true);
        let clicks = Rc::new(Cell::new(0i64));
        let next = clicks.clone();
        trigger.connect_clicked(move |_| {
            next.set(next.get() + 1);
        });
        window.set_child(Some(&trigger));
        window.set_visible(true);
        let surface = window.surface().ok_or("缺少表面")?;
        surface.set_input_region(Some(&gtk4::cairo::Region::create()));
        let clock = window.frame_clock().ok_or("缺少時鐘")?;
        let frames = Rc::new(Cell::new(0usize));
        let observed = frames.clone();
        let paint = clock.connect_after_paint(move |_| {
            observed.set(observed.get() + 1);
        });
        window.queue_draw();
        poll("映射", || {
            Ok((window.is_mapped() && surface.is_mapped() && frames.get() > 0).then_some(()))
        })?;
        Ok(Self {
            id,
            mount,
            window,
            trigger,
            clicks,
            frames,
            paint,
        })
    }

    /// <summary>每次發出一個原生訊號，每次只嘗試接受一筆。拒絕也要計入原始序號。</summary>
    fn click(&self, rt: &mut Runtime) -> Result<bool> {
        let seq = self.clicks.get() + 1;
        self.trigger.emit_clicked();
        assert_eq!(self.clicks.get(), seq);
        let event = ComponentIntent::ValueProposed {
            window: self.id,
            mount: self.mount,
            value_raw: seq,
        };
        match rt
            .window_mut(self.id)
            .ok_or("無視窗")?
            .enqueue_intent(event)
        {
            Ok(()) => Ok(true),
            Err(e) if e == BricksError::quota("intent.queue_full") => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    /// <summary>只有實際繪製回呼前進才准進入下一輪。</summary>
    fn repaint(&self) -> Result<()> {
        let before = self.frames.get();
        self.trigger
            .set_label(&format!("已處理 {}", self.clicks.get()));
        self.window.queue_draw();
        poll("同伴重繪", || {
            Ok((self.frames.get() > before).then_some(()))
        })
    }

    /// <summary>先使掛載失效，解除繪製監聽並確認實體控制項與視窗都已銷毀才歸還宿主票。</summary>
    fn close(self, rt: &mut Runtime) -> Result<()> {
        let session = rt.window_mut(self.id).ok_or("無視窗")?;
        let host = session.host_ticket().ok_or("無宿主票")?;
        session.begin_close();
        assert!(!session.is_mount_live(self.mount));
        let weak = self.window.downgrade();
        let widget = self.trigger.downgrade();
        self.window
            .frame_clock()
            .ok_or("缺少時鐘")?
            .disconnect(self.paint);
        self.window.close();
        drop(self.window);
        drop(self.trigger);
        poll("控制項和視窗銷毀", || {
            Ok((weak.upgrade().is_none() && widget.upgrade().is_none()).then_some(()))
        })?;
        assert_eq!(Rc::strong_count(&self.clicks), 1);
        assert_eq!(Rc::strong_count(&self.frames), 1);
        assert!(rt.acknowledge_cleanup(host));
        Ok(())
    }
}

/// <summary>一次只允許一批在途，工作者未回覆前下一批不可出列。預留空間同時是交付位置。</summary>
#[derive(Default)]
struct Batch {
    events: [Option<ComponentIntent>; 32],
    used: usize,
}

impl IntentSink for Batch {
    /// <summary>只寫入已預留空間。此處不發送訊息、不等待工作者。</summary>
    fn dispatch(&mut self, intent: ComponentIntent) {
        self.events[self.used] = Some(intent);
        self.used += 1;
    }
}

impl Batch {
    /// <summary>在接收端逐筆核對來源與先後次序，錯送視窗、重送或跳號均失敗。</summary>
    fn check(&self, window: WindowId, mount: MountId, start: i64, expected: usize) {
        assert_eq!(self.used, expected);
        for (i, item) in self.events.iter().enumerate() {
            assert_eq!(
                *item,
                (i < expected).then_some(ComponentIntent::ValueProposed {
                    window,
                    mount,
                    value_raw: start + i as i64,
                })
            );
        }
    }
}

/// <summary>同一個工作者接手所有批次。收到第一筆先停住，處理完最後一筆後仍須等候明確退出。</summary>
fn consume(
    window: WindowId,
    mount: MountId,
    incoming: Receiver<Batch>,
    status: mpsc::SyncSender<usize>,
    gates: Receiver<()>,
) -> std::result::Result<usize, &'static str> {
    let timeout = Duration::from_secs(20);
    let mut processed = 0;
    for size in [1, 32, 32, 32, 32] {
        let batch = incoming.recv_timeout(timeout).map_err(|_| "無工作")?;
        batch.check(window, mount, processed as i64 + 1, size);
        if processed == 0 {
            status.try_send(0).map_err(|_| "啟動回覆失敗")?;
            gates.recv_timeout(timeout).map_err(|_| "未解除阻塞")?;
        }
        processed += size;
        status.try_send(processed).map_err(|_| "批次回覆失敗")?;
    }
    gates.recv_timeout(timeout).map_err(|_| "未准退出")?;
    Ok(processed)
}

/// <summary>連續百輪沒有空位，拒絕新操作時仍要完成額度內的文字、另一視窗的交付與資源清理。</summary>
fn stress(
    rt: &mut Runtime,
    slow: &Panel,
    peer: &Panel,
    busy: &Receiver<usize>,
    route: &str,
) -> Result<()> {
    let mut field = TextField::new(peer.mount, FieldOwnership::Local, "")?;
    let mut text = TextQueue::<32>::default();
    let words = [
        "甲".repeat(85),
        "A".to_owned() + &"乙".repeat(85),
        "AB".to_owned() + &"海".repeat(85),
    ];
    let mut rejects = 0;
    let budget = TurnBudget::default();
    let mut batch = Batch::default();
    let mut release = Vec::with_capacity(32);
    for round in 1..=100 {
        let start = Instant::now();
        for _ in 0..64 {
            rejects += usize::from(!slow.click(rt)?);
        }
        let before = field.stamp();
        assert_eq!(
            field.edit(before, &words[2], &mut text),
            Err(BricksError::limit_exceeded("text.too_many_bytes"))
        );
        assert!(!field.can_submit());
        assert_eq!(before.revision(), field.stamp().revision());
        assert_eq!(field.value(), if round == 1 { "" } else { &words[1] });
        for i in 0..32 {
            assert!(field.edit(field.stamp(), &words[i % 2], &mut text)?);
            assert!(field.can_submit());
            let session = rt.window_mut(slow.id).ok_or("缺少慢速視窗")?;
            release.push(session.track_cleanup(CleanupKind::Resource)?);
        }
        let mut processed = 0;
        let pending = rt.close_progress().pending;
        let mut attempts = 0;
        let done = budget.run(
            WorkCounts {
                input: text.pending(),
                dispatch: pending,
                cleanup: release.len(),
                ..WorkCounts::default()
            },
            |kind| {
                match kind {
                    WorkClass::Input => {
                        assert!(
                            text.pop()
                                .is_some_and(|e| { e.text() == words[processed % 2] })
                        );
                        processed += 1;
                    }
                    WorkClass::Dispatch => {
                        let result = rt.dispatch_ready(slow.id, &mut batch, 1, |_| {
                            attempts += 1;
                            // 回覆代表前一批已退出收件位置。在解除阻塞前不得出現回覆或斷線。
                            match busy.try_recv() {
                                Ok(1) => Ok(true),
                                Err(TryRecvError::Empty) => Ok(false),
                                _ => Err(BricksError::host_failure("worker.invalid_receipt")),
                            }
                        });
                        assert_eq!(result, Ok(0));
                        return false;
                    }
                    WorkClass::Cleanup => {
                        assert!(release.pop().is_some_and(|t| { rt.acknowledge_cleanup(t) }));
                    }
                    WorkClass::Control | WorkClass::Completion => {
                        return false;
                    }
                }
                true
            },
        );
        assert_eq!(
            (
                done.input,
                done.dispatch,
                done.cleanup,
                attempts,
                batch.used
            ),
            (32, 0, 32, 1, 0)
        );
        assert!(peer.click(rt)?);
        assert_eq!(rt.dispatch_guarded(peer.id, &mut batch, 1)?, 1);
        batch.check(peer.id, peer.mount, round, 1);
        batch = Batch::default();
        peer.repaint()?;
        let p = rt.close_progress();
        assert_eq!((p.pending, p.resources, p.workers), (pending, 0, 1));
        assert_eq!(p.accepted, p.delivered + p.pending);
        println!(
            "{route},hold,{round},{},{},{},{},{},{},{},{},{},{}",
            peer.frames.get(),
            pending,
            rejects,
            processed,
            done.cleanup,
            p.delivered,
            p.workers,
            p.hosts,
            p.abandoned,
            start.elapsed().as_nanos()
        );
    }
    assert_eq!(rejects, 6272);
    Ok(())
}

/// <summary>驗證完成先到與關閉先到兩條路徑。清空佇列及接獲結果都不能代替真實退出確認。</summary>
fn run(cancel: bool) -> Result<()> {
    let route = if cancel { "cancel" } else { "complete" };
    let (mut rt, inbox) = Runtime::with_host(
        RuntimeBudget {
            max_windows: 2,
            max_mounts_per_window: 1,
            max_intents_per_window: 128,
            max_diagnostics: 4,
        },
        33,
    )?;
    let slow = Panel::open(&mut rt)?;
    let peer = Panel::open(&mut rt)?;
    let (window, mount) = (slow.id, slow.mount);
    let worker = rt
        .window_mut(window)
        .ok_or("缺少慢速視窗")?
        .track_cleanup(CleanupKind::Worker)?;
    let mut pool = CompletionPool::<1>::new()?;
    let ticket = pool.reserve(rt.next_request_id()?)?;
    assert!(slow.click(&mut rt)?);
    let mut first = Batch::default();
    assert_eq!(
        rt.dispatch_ready(window, &mut first, 32, |b| { Ok(b.used < b.events.len()) })?,
        1
    );
    thread::scope(|scope| -> Result<()> {
        let (tx, rx) = mpsc::sync_channel(1);
        let (report, reply) = mpsc::sync_channel(1);
        let (allow, blocked) = mpsc::sync_channel(1);
        let handle = scope.spawn(move || consume(window, mount, rx, report, blocked));
        tx.try_send(first)?;
        assert_eq!(receive(&reply)?, 0);
        stress(&mut rt, &slow, &peer, &reply, route)?;
        let peer_id = peer.id;
        peer.close(&mut rt)?;
        let other = rt.window_mut(peer_id).ok_or("缺少同伴")?;
        other.finish_close();
        assert_eq!(other.state(), WindowLifecycle::Closed);
        assert_eq!(reply.try_recv(), Err(TryRecvError::Empty));
        assert!(!handle.is_finished());
        let mut remaining = Some(slow);
        if cancel {
            remaining.take().ok_or("視窗已關閉")?.close(&mut rt)?;
            assert_eq!(pool.begin_close(), 1);
            rt.finish_shutdown(None);
            assert_eq!(rt.state(), RuntimeState::Quiescing);
        }
        let start = Instant::now();
        allow.try_send(())?;
        assert_eq!(receive(&reply)?, 1);
        // 唯一發送者每次先取得上一批回覆。此時通道必有一個空位，移交不需在主執行緒等待。
        for turn in 1..=4 {
            let mut batch = Batch::default();
            assert_eq!(
                rt.dispatch_ready(window, &mut batch, 32, |b| { Ok(b.used < b.events.len()) })?,
                32
            );
            tx.try_send(batch)?;
            assert_eq!(receive(&reply)?, 1 + 32 * turn);
            let p = rt.close_progress();
            assert_eq!(p.pending, 128 - 32 * turn);
            println!(
                "{route},drain,{turn},0,{},0,0,0,{},{},{},{},{}",
                p.pending,
                p.delivered,
                p.workers,
                p.hosts,
                p.abandoned,
                start.elapsed().as_nanos()
            );
        }
        let accepted = pool.settle(ticket, Terminal::Completed);
        let live = rt.window(window).is_some_and(|w| w.is_mount_live(mount));
        assert_eq!((accepted, live), (!cancel, !cancel));
        assert!(!pool.settle(ticket, Terminal::Cancelled));
        if let Some(panel) = remaining {
            panel.close(&mut rt)?;
        }
        assert_eq!(pool.begin_close(), 0);
        rt.finish_shutdown(None);
        assert_eq!(rt.state(), RuntimeState::Quiescing);
        assert!(inbox.monitor().report().is_none());
        let waiting = rt.close_progress();
        assert_eq!(
            (
                waiting.hosts,
                waiting.workers,
                waiting.pending,
                pool.occupied()
            ),
            (0, 1, 0, 1)
        );
        assert!(!handle.is_finished());
        allow.try_send(())?;
        poll("工作者退出", || Ok(handle.is_finished().then_some(())))?;
        assert_eq!(handle.join().map_err(|_| { "工作者失敗" })??, 129);
        assert!(pool.worker_exited(ticket));
        assert!(!pool.worker_exited(ticket));
        assert!(pool.is_closed());
        assert!(rt.acknowledge_cleanup(worker));
        assert!(!rt.acknowledge_cleanup(worker));
        rt.finish_shutdown(None);
        let report = inbox.monitor().report().ok_or("無結案")?;
        assert_eq!(report.state, RuntimeState::Closed);
        let p = report.progress;
        assert_eq!(
            p,
            bricks_behavior::CloseProgress {
                accepted: 229,
                delivered: 229,
                ..Default::default()
            }
        );
        println!(
            "{route},closed,0,0,{},0,0,0,{},{},{},{},{}",
            p.pending,
            p.delivered,
            p.workers,
            p.hosts,
            p.abandoned,
            start.elapsed().as_nanos()
        );
        Ok(())
    })
}

/// <summary>只輸出計數和耗時。每條路徑各自建立與銷毀所有視窗和工作者。</summary>
fn main() -> Result<()> {
    gtk4::init()?;
    println!(
        "route,phase,turn,frames,pending,rejected,text,cleanup,delivered,workers,hosts,abandoned,ns"
    );
    run(false)?;
    run(true)?;
    assert_eq!(Window::list_toplevels().len(), 0);
    Ok(())
}
