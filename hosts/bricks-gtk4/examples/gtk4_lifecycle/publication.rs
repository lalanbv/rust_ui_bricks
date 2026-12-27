//! ARCH-27。第一個原生目標已移除舊提供器時注入宿主拒絕，核對另一個目標、通知與後續輸入。
use bricks_gtk4::{Sheet, button};
use bricks_resolve::ComponentVariant;
use bricks_tokens::{BricksError, ThemeMode};
use bricks_workbench::{Action, NativeResult, Screen, Workbench};
use gtk4::{Box as Container, Orientation, Widget, Window, prelude::*};
use std::{
    cell::{Cell, RefCell},
    error::Error,
    rc::Rc,
};

/// <summary>只讀回本案例的根作用域發布標記，避免把按鈕角色類別當作已安裝主題。</summary>
fn installed(widget: &Widget) -> Vec<u64> {
    widget
        .css_classes()
        .iter()
        .filter_map(|tag| {
            let rest = tag.strip_prefix("bricks-")?.strip_suffix("-0")?;
            let (instance, id) = rest.split_once('-')?;
            instance.parse::<u64>().ok()?;
            id.parse::<u64>().ok()
        })
        .collect()
}

/// <summary>在真實原生控制項上依次核對可逆失敗、部分安裝、回復失敗和完整提交。</summary>
pub fn verify() -> Result<(), Box<dyn Error>> {
    let before = Window::list_toplevels().len();
    for fault in 0..4 {
        // 紀錄頁只用內建樣本，不讀取也不寫入本機設定。
        let state = Rc::new(RefCell::new(Workbench::at(
            Screen::Records,
            Default::default(),
        )?));
        let root = Window::new();
        let container = Container::new(Orientation::Vertical, 8);
        let first = button("切換", ComponentVariant::Primary, true);
        let second = button("確認", ComponentVariant::Secondary, true);
        container.append(&first);
        container.append(&second);
        root.set_child(Some(&container));
        let controls = [
            first.clone().upcast::<Widget>(),
            second.clone().upcast::<Widget>(),
        ];
        let display = WidgetExt::display(&root);
        let mut styles = [None, None];
        for (slot, widget) in styles.iter_mut().zip(&controls) {
            Sheet::prepare(&display, state.borrow().theme(), None)?
                .install(std::slice::from_ref(widget), slot)?;
            assert_eq!(installed(widget), [1]);
        }
        super::dialogs::show(&root);
        let hits = Rc::new(Cell::new(0));
        let commands = hits.clone();
        let app = state.clone();
        first.connect_clicked(move |_| {
            if app.borrow().enabled(Action::Mode) {
                commands.set(commands.get() + 1);
            }
        });
        let reports = Rc::new(RefCell::new(Vec::new()));
        for widget in &controls {
            let reports = reports.clone();
            let app = state.clone();
            // 不在外部訊號內斷言。保留每次觀察，回到 Rust 呼叫層後逐筆比較。
            widget.connect_notify_local(Some("css-classes"), move |widget, _| {
                let model = app.borrow();
                reports.borrow_mut().push((
                    model.accepts_input(),
                    model.theme().publication_id.raw(),
                    installed(widget),
                ));
            });
        }
        first.emit_clicked();
        let guards: Vec<_> = controls.iter().map(|item| item.freeze_notify()).collect();
        let mut written = Vec::new();
        let mut stages = Vec::new();
        let error = BricksError::host_failure("test.native_rejected");
        let result = Workbench::dispatch_native(
            &state,
            Action::Mode,
            |theme| {
                let id = theme.publication_id.raw();
                stages.push(id);
                let primary = Sheet::prepare(&display, theme, None)?;
                if fault == 0 {
                    return Err(error);
                }
                Ok((id, primary, Sheet::prepare(&display, theme, None)?))
            },
            |(id, primary, secondary)| {
                primary.install(&controls[..1], &mut styles[0])?;
                written.push(id);
                first.emit_clicked();
                assert_eq!(installed(&controls[0]), [id]);
                assert_eq!(installed(&controls[1]), [1]);
                assert!(reports.borrow().is_empty());
                if fault == 2 || (fault == 1 && id == 2) {
                    return Err(error);
                }
                secondary.install(&controls[1..], &mut styles[1])
            },
        );
        assert_eq!(hits.get(), 1);
        assert!(reports.borrow().is_empty());
        let expected = match fault {
            0 => {
                assert_eq!(result, NativeResult::Rejected(error));
                assert!(written.is_empty());
                assert_eq!(stages, [2]);
                1
            }
            1 => {
                assert!(
                    matches!(result,NativeResult::Recovered{rejected,restored,cause} if rejected.raw()==2 && restored.raw()==3 && cause==error)
                );
                assert_eq!(stages, [2, 3]);
                assert_eq!(written, [2, 3]);
                3
            }
            2 => {
                assert_eq!(result, NativeResult::Isolated(error));
                assert_eq!(stages, [2, 3]);
                assert_eq!(written, [2, 3]);
                assert!(!state.borrow().accepts_input());
                assert_eq!(installed(&controls[0]), [3]);
                assert_eq!(installed(&controls[1]), [1]);
                root.close();
                assert!(!root.is_visible());
                1
            }
            _ => {
                assert!(matches!(result,NativeResult::Installed(id) if id.raw()==2));
                assert_eq!(stages, [2]);
                assert_eq!(written, [2]);
                2
            }
        };
        drop(guards);
        let trace = reports.take();
        assert_eq!(state.borrow().theme().publication_id.raw(), expected);
        assert_eq!(
            state.borrow().theme().appearance.mode,
            if fault == 3 {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            }
        );
        first.emit_clicked();
        if fault == 2 {
            assert_eq!(hits.get(), 1);
            assert!(trace.iter().all(|(active, _, _)| !*active));
            println!("GTK4 回復失敗 部分寫入 2 再寫入 3 視窗隔離 後續輸入 0");
        } else {
            assert_eq!(hits.get(), 2);
            assert_eq!(trace.len(), if fault == 0 { 0 } else { 2 });
            assert!(
                trace.iter().all(|(active, id, classes)| *active
                    && *id == expected
                    && classes == &[expected])
            );
            for item in &controls {
                assert_eq!(installed(item), [expected]);
            }
            match fault {
                0 => println!("GTK4 準備失敗 保留發布 1 原生寫入 0 仍可互動"),
                1 => println!("GTK4 部分寫入 2 回復發布 3 兩個目標僅通知 3 仍可互動"),
                _ => println!("GTK4 正常換色 發布 2 兩個目標僅通知 2 仍可互動"),
            }
            root.destroy();
        }
        drop(styles);
        assert!(controls.iter().all(|w| installed(w).is_empty()));
    }
    assert_eq!(Window::list_toplevels().len(), before);
    Ok(())
}
