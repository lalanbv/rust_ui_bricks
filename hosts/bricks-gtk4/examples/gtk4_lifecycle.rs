//! 使用顯示裝置與原生控制項驗證註冊回收。此測試不映射一千個視窗。
#[path = "gtk4_lifecycle/dialogs.rs"]
mod dialogs;
#[path = "gtk4_lifecycle/markers.rs"]
mod markers;
#[path = "gtk4_lifecycle/publication.rs"]
mod publication;
#[path = "gtk4_lifecycle/workers.rs"]
mod workers;

use bricks_gtk4::{Sheet, button, entry};
use bricks_resolve::{ComponentVariant, ThemePublisher, ThemeSpec};
use gtk4::{Label, Widget, prelude::*};

/// <summary>同版號的兩個安裝互不干擾，已釋放的編輯器不會被樣式延長生命。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    gtk4::init()?;
    rollback_windows()?;
    isolate_callbacks()?;
    workers::verify()?;
    dialogs::verify()?;
    publication::verify()?;
    markers::verify()?;
    let a = ThemePublisher::new(&ThemeSpec::default())?;
    let b = ThemePublisher::new(&ThemeSpec::default())?;
    let owner: Widget = button("保留", ComponentVariant::Primary, true).upcast();
    owner.add_css_class("app-owned");
    let display = owner.display();
    let original = owner.css_classes();
    let mut outer = None;
    Sheet::prepare(&display, a.current(), None)?
        .install(std::slice::from_ref(&owner), &mut outer)?;
    let installed = owner.css_classes();
    assert_eq!(installed.len(), original.len() + 1);
    let mut observed = std::collections::BTreeSet::new();
    for _ in 0..1000 {
        let label = Label::new(Some("名稱"));
        let editor = entry("保留文字", &label);
        let weak = editor.downgrade();
        let before = editor.css_classes();
        let mut current = None;
        for theme in [a.current(), b.current()] {
            Sheet::prepare(&display, theme, None)?
                .install(std::slice::from_ref(editor.upcast_ref()), &mut current)?;
            assert!(current.as_ref().is_some_and(Sheet::healthy));
            assert_eq!(editor.css_classes().len(), before.len() + 1);
            assert!(editor.css_classes().iter().all(|c| !installed.contains(c)));
            assert_eq!(editor.text(), "保留文字");
            for class in editor.css_classes() {
                if !before.contains(&class) {
                    observed.insert(class.to_string());
                }
            }
        }
        drop(current);
        assert_eq!(editor.css_classes(), before);
        drop(editor);
        drop(label);
        assert!(weak.upgrade().is_none());
        assert_eq!(owner.css_classes(), installed);
    }
    let retained = observed
        .iter()
        .filter(|name| gtk4::glib::Quark::try_from_str(name).is_some())
        .count();
    let bytes: usize = observed
        .iter()
        .filter(|name| gtk4::glib::Quark::try_from_str(name).is_some())
        .map(|name| name.len() + 1)
        .sum();
    println!(
        "安裝 2000 樣式名稱 {} 原生表仍可讀回 {} 名稱位元組含結尾 {}",
        observed.len(),
        retained,
        bytes
    );
    assert_eq!((observed.len(), retained), (2, 2));
    drop(outer);
    assert_eq!(owner.css_classes(), original);
    println!("完成 1000 輪 GTK4 樣式安裝、替換、釋放");
    Ok(())
}

/// <summary>在真正的 GTK4 訊號內注入外部錯誤與可捕捉展開。兩次按鍵只進入一次故障回呼。</summary>
fn isolate_callbacks() -> Result<(), Box<dyn std::error::Error>> {
    use bricks_behavior::{CleanupKind, HealthState, Runtime, RuntimeBudget, RuntimeState};
    use bricks_tokens::BricksError;
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };
    for unwind in [false, true] {
        let (mut rt, inbox) = Runtime::with_host(RuntimeBudget::default(), 1)?;
        let mut windows = Vec::new();
        let mut tickets = Vec::new();
        let mut nodes = Vec::new();
        for _ in 0..2 {
            let (id, window) = rt.try_create_window(|_| Ok(gtk4::Window::new()))?;
            let win = rt.window_mut(id).ok_or("視窗缺失")?;
            tickets.push(win.track_cleanup(CleanupKind::Subscription)?);
            nodes.push(win.host_ticket().ok_or("缺少視窗清理")?);
            windows.push((id, window));
        }
        let shared = Rc::new(RefCell::new(rt));
        let mut signals = Vec::new();
        let calls = Rc::new([Cell::new(0usize), Cell::new(0usize)]);
        for (i, (id, window)) in windows.iter().enumerate() {
            let control = button("檢查", ComponentVariant::Primary, true);
            window.set_child(Some(&control));
            let runtime = shared.clone();
            let counts = calls.clone();
            let target = *id;
            let signal = control.connect_clicked(move |_| {
                let _result = runtime.borrow_mut().run_host_callback(target, || {
                    counts[i].set(counts[i].get() + 1);
                    if i == 0 {
                        if unwind {
                            // 主動注入展開，不安裝或覆蓋整個程序的錯誤處理器。
                            std::panic::resume_unwind(Box::new(()));
                        }
                        return Err(BricksError::host_failure("test.native"));
                    }
                    Ok(())
                });
            });
            signals.push((control, signal));
        }
        for _ in 0..2 {
            for (control, _) in &signals {
                control.emit_clicked();
            }
        }
        assert_eq!([calls[0].get(), calls[1].get()], [1, 2]);
        {
            let mut rt = shared.borrow_mut();
            assert_eq!(rt.diagnostics().len(), 1);
            assert!(
                rt.window(windows[0].0)
                    .is_some_and(|w| w.health() == HealthState::Failed)
            );
            assert!(rt.mount(windows[0].0, None).is_err());
            rt.mount(windows[1].0, None)?;
            rt.begin_shutdown();
        }
        for ((control, signal), ticket) in signals.into_iter().zip(tickets) {
            control.disconnect(signal);
            assert!(shared.borrow_mut().acknowledge_cleanup(ticket));
        }
        for ((_, window), node) in windows.into_iter().zip(nodes) {
            let weak = window.downgrade();
            window.destroy();
            drop(window);
            assert!(weak.upgrade().is_none());
            assert!(shared.borrow_mut().acknowledge_cleanup(node));
        }
        shared.borrow_mut().finish_shutdown(None);
        assert!(
            inbox
                .monitor()
                .report()
                .is_some_and(|r| r.state == RuntimeState::Closed)
        );
    }
    println!("GTK4 訊號隔離通過，原生錯誤與展開各一次，健康視窗各收到兩次操作");
    Ok(())
}

/// <summary>建立失敗後驗證頂層、編輯器、樣式及訊號持有人均已歸還，每次失敗後都能再次建立。</summary>
fn rollback_windows() -> Result<(), Box<dyn std::error::Error>> {
    use bricks_behavior::{Runtime, RuntimeBudget, WindowLifecycle};
    use bricks_gtk4::{EntryWatch, prepare_window};
    use bricks_tokens::BricksError;
    use std::rc::Rc;
    let (mut rt, _inbox) = Runtime::with_host(
        RuntimeBudget {
            max_windows: 1,
            ..RuntimeBudget::default()
        },
        0,
    )?;
    let before = gtk4::Window::list_toplevels().len();
    let publisher = ThemePublisher::new(&ThemeSpec::default())?;
    let anchor: Widget = button("既有控制項", ComponentVariant::Primary, true).upcast();
    let original = anchor.css_classes();
    let listener = Rc::new(());
    for fail in 0..5 {
        let mut weak = None;
        let mut child = None;
        let mut rejected = None;
        let trial = rt.try_create_window(|id| {
            rejected = Some(id);
            prepare_window::<()>(|window| {
                let stop = |at| {
                    if fail == at {
                        return Err(BricksError::resource("test.acquire"));
                    }
                    Ok(())
                };
                weak = Some(window.downgrade());
                stop(0)?;
                let label = Label::new(Some("工作區"));
                let field = entry("原文", &label);
                child = Some(field.downgrade());
                window.set_child(Some(&field));
                stop(1)?;
                let token = listener.clone();
                let _watch = EntryWatch::attach(&field, move |_, _| {
                    let _keep = &token;
                })?;
                stop(2)?;
                let mut style = None;
                Sheet::prepare(&anchor.display(), publisher.current(), None)?
                    .install(&[anchor.clone(), field.upcast()], &mut style)?;
                stop(3)?;
                std::panic::resume_unwind(Box::new(()))
            })
        });
        let expected = if fail == 4 {
            BricksError::host_failure("host.callback_unwind")
        } else {
            BricksError::resource("test.acquire")
        };
        assert_eq!(trial.err(), Some(expected));
        assert!(rt.window(rejected.ok_or("未取得待建識別")?).is_none());
        assert!(weak.is_some_and(|w| w.upgrade().is_none()));
        assert!(child.is_none_or(|w| w.upgrade().is_none()));
        assert_eq!(anchor.css_classes(), original);
        assert_eq!(Rc::strong_count(&listener), 1);
        assert_eq!(gtk4::Window::list_toplevels().len(), before);
        let (id, (window, ())) = rt.try_create_window(|_| {
            prepare_window(|window| {
                window.set_child(Some(&Label::new(Some("重試"))));
                Ok(())
            })
        })?;
        let win = rt.window_mut(id).ok_or("重試視窗遺失")?;
        let node = win.host_ticket().ok_or("重試視窗無銷毀票")?;
        win.begin_close();
        window.destroy();
        drop(window);
        assert_eq!(gtk4::Window::list_toplevels().len(), before);
        assert!(rt.acknowledge_cleanup(node));
        let win = rt.window_mut(id).ok_or("重試視窗遺失")?;
        win.finish_close();
        assert_eq!(win.state(), WindowLifecycle::Closed);
    }
    rt.finish_shutdown(None);
    println!("GTK4 建立回復通過，四個取得點與一次展開均可重試");
    Ok(())
}
