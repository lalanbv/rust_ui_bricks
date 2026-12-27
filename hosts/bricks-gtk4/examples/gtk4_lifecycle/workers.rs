//! ARCH-28。前景驗證程序只啟動一個有作用域的測試執行緒。以訊息決定先後次序，離開作用域前一定匯合。
//! GTK4 物件與執行期始終在主執行緒。此處的阻塞同步只用於未映射的測試視窗。
use bricks_behavior::{
    CleanupKind, CleanupTicket, CloseProgress, CompletionPool, Runtime, RuntimeBudget,
    RuntimeState, ShutdownMonitor, Terminal,
};
use bricks_tokens::RequestId;
use gtk4::{Button, Window, prelude::*};
use std::{error::Error, rc::Rc, sync::mpsc, thread, time::Duration};

const WAIT: Duration = Duration::from_secs(3);

/// <summary>重複請求與完成都不得跳過尚缺的實體清理，未完成時也不能產生收據。</summary>
fn waiting(
    rt: &mut Runtime,
    monitor: &ShutdownMonitor,
    hosts: usize,
    workers: usize,
    subscriptions: usize,
) {
    for _ in 0..2 {
        rt.begin_shutdown();
        rt.finish_shutdown(None);
        assert_eq!(rt.state(), RuntimeState::Quiescing);
        assert_eq!(
            rt.close_progress(),
            CloseProgress {
                hosts,
                workers,
                subscriptions,
                ..CloseProgress::default()
            }
        );
        assert!(monitor.report().is_none());
    }
}

/// <summary>先銷毀原生視窗並確認弱引用消失，最後才回報宿主已釋放。</summary>
fn remove(rt: &mut Runtime, window: Window, ticket: CleanupTicket) {
    let weak = window.downgrade();
    window.destroy();
    drop(window);
    assert!(weak.upgrade().is_none());
    assert!(rt.acknowledge_cleanup(ticket));
    assert!(!rt.acknowledge_cleanup(ticket));
}

/// <summary>同一工作位置在取消或完成後仍占用，必須等到執行緒實際返回才可回收。</summary>
fn run_order(host_last: bool, cancel_first: bool) -> Result<(), Box<dyn Error>> {
    let before = Window::list_toplevels().len();
    let (mut rt, inbox) = Runtime::with_host(RuntimeBudget::default(), 2)?;
    let monitor = inbox.monitor();
    let (id, window) = rt.try_create_window(|_| Ok(Window::new()))?;
    let session = rt.window_mut(id).ok_or("缺少測試視窗")?;
    let node = session.host_ticket().ok_or("缺少頂層票")?;
    let worker = session.track_cleanup(CleanupKind::Worker)?;
    let subscription = session.track_cleanup(CleanupKind::Subscription)?;
    let control = Button::with_label("測試關閉");
    window.set_child(Some(&control));
    let witness = Rc::new(());
    let watch = Rc::downgrade(&witness);
    let signal = control.connect_clicked(move |_| {
        let _keep = &witness;
    });
    let mut pool = CompletionPool::<1>::new()?;
    let ticket = pool.reserve(RequestId::try_from(1)?)?;
    let mut published = 0;
    thread::scope(|scope| -> Result<(), Box<dyn Error>> {
        // 測試執行緒先提交候選再保留資源。放行訊息由本作用域持有，提前返回會中斷等待。
        let (start, permission) = mpsc::sync_channel(1);
        let (sender, receiver) = mpsc::sync_channel(1);
        let (release, held) = mpsc::sync_channel(1);
        let handle = scope.spawn(move || -> Result<_, &'static str> {
            permission
                .recv_timeout(WAIT)
                .map_err(|_| "未收到提交許可")?;
            sender.send(ticket).map_err(|_| "完成接收端已關閉")?;
            held.recv_timeout(WAIT).map_err(|_| "未收到退出許可")?;
            Ok(thread::current().id())
        });
        // 取消先到時先關閉工作位置與宿主，再允許送出結果，確保晚到的訊息確實跨越關閉邊界。
        if cancel_first {
            assert_eq!(pool.begin_close(), 1);
            waiting(&mut rt, &monitor, 1, 1, 1);
        }
        start.send(())?;
        let message = receiver.recv_timeout(WAIT)?;
        if pool.settle(message, Terminal::Completed) {
            published += 1;
        }
        assert_eq!(pool.begin_close(), 0);
        assert!(!pool.settle(message, Terminal::Completed));
        assert!(!pool.settle(message, Terminal::Cancelled));
        assert_eq!(pool.occupied(), 1);
        assert!(watch.upgrade().is_some());
        waiting(&mut rt, &monitor, 1, 1, 1);
        control.disconnect(signal);
        drop(control);
        assert!(watch.upgrade().is_none());
        assert!(rt.acknowledge_cleanup(subscription));
        assert!(!rt.acknowledge_cleanup(subscription));
        waiting(&mut rt, &monitor, 1, 1, 0);
        let remaining = if host_last {
            Some(window)
        } else {
            remove(&mut rt, window, node);
            waiting(&mut rt, &monitor, 0, 1, 0);
            None
        };
        assert!(!handle.is_finished() && !pool.is_closed());
        release.send(())?;
        let joined = handle.join().map_err(|_| "工作者異常退出")??;
        assert_ne!(joined, thread::current().id());
        assert!(pool.worker_exited(ticket));
        assert!(!pool.worker_exited(ticket));
        assert!(pool.is_closed());
        assert!(rt.acknowledge_cleanup(worker));
        assert!(!rt.acknowledge_cleanup(worker));
        if let Some(window) = remaining {
            waiting(&mut rt, &monitor, 1, 0, 0);
            remove(&mut rt, window, node);
        }
        Ok(())
    })?;
    assert_eq!(published, usize::from(!cancel_first));
    assert_eq!(Window::list_toplevels().len(), before);
    rt.finish_shutdown(None);
    rt.finish_shutdown(None);
    let report = monitor.report().ok_or("缺少關窗收據")?;
    assert_eq!(report.state, RuntimeState::Closed);
    assert_eq!(report.progress, CloseProgress::default());
    assert!(!report.transferred && report.diagnostic.is_none());
    assert_eq!(
        rt.window(id).ok_or("視窗結案資料遺失")?.close_generation(),
        1
    );
    let last = if host_last { "宿主" } else { "工作者" };
    let first = if cancel_first { "取消" } else { "完成" };
    println!("GTK4 執行緒結案 {first}先到 最後確認{last} 發布 {published} 世代 1 未結案 0");
    Ok(())
}

/// <summary>四組獨立的原生視窗，分別控制工作結果、取消與最後清理的次序。</summary>
pub(super) fn verify() -> Result<(), Box<dyn Error>> {
    for host_last in [false, true] {
        for cancel_first in [false, true] {
            run_order(host_last, cancel_first)?;
        }
    }
    Ok(())
}
