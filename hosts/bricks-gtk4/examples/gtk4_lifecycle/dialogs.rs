//! 同一個根視窗內，兩個來源品牌各自持有按鈕、樣式與開啟世代。只讀取 GTK4 內部焦點，不模擬系統鍵盤。
use bricks_gtk4::{
    Sheet, button,
    dialog::{ConfirmSpec, DialogHost, FocusResult},
};
use bricks_resolve::{
    ComponentVariant, OverrideOp, ScopeNode, ScopeOverrides, StyleQuery, ThemePublisher, ThemeSpec,
};
use bricks_tokens::{BrandPreset, OverlayId, ScopeId};
use gtk4::{Box as Container, Button, Orientation, Window, prelude::*};
use std::{cell::Cell, error::Error, rc::Rc};

/// <summary>建立映射的原生表面，透明且不接收實體指標，驗證只由原生訊號驅動。</summary>
pub(super) fn show(window: &Window) {
    window.set_focusable(false);
    window.set_opacity(0.);
    window.set_visible(true);
    if let Some(surface) = window.surface() {
        surface.set_input_region(Some(&gtk4::cairo::Region::create()));
    }
    assert!(window.is_mapped());
}

/// <summary>從 GTK4 回讀實際的視窗焦點物件，避免只核對計畫中的候選。</summary>
fn focused(window: &Window, button: &Button) -> bool {
    GtkWindowExt::focus(window).as_ref() == Some(button.upcast_ref())
}

/// <summary>以實際樣式標記確認來源作用域和發布版次。不要求不同視窗共用原生提供器。</summary>
fn styled(button: &Button, publication: u64, scope: ScopeId) -> bool {
    let tail = format!("-{publication}-{}", scope.raw());
    button
        .css_classes()
        .iter()
        .any(|class| class.starts_with("bricks-") && class.ends_with(&tail))
}

/// <summary>順序重播兩層交接、來源強制卸載、重開後舊退場、來源回退和回呼內重入。</summary>
pub(super) fn verify() -> Result<(), Box<dyn Error>> {
    let before = Window::list_toplevels().len();
    let root = Window::new();
    let body = Container::new(Orientation::Vertical, 4);
    let fallback = Button::with_label("回退");
    body.append(&fallback);
    root.set_child(Some(&body));
    let a = ScopeId::try_from(1)?;
    let b = ScopeId::try_from(2)?;
    let spec = ThemeSpec {
        scopes: [(a, BrandPreset::Blue), (b, BrandPreset::Clay)]
            .map(|(id, brand)| ScopeNode {
                id,
                parent: None,
                overrides: ScopeOverrides {
                    brand: OverrideOp::Set(brand),
                    ..Default::default()
                },
            })
            .to_vec(),
        ..Default::default()
    };
    let publisher = ThemePublisher::new(&spec)?;
    let theme = publisher.current();
    let publication = theme.publication_id.raw();
    let style = |scope| {
        theme.query_button(StyleQuery {
            scope: Some(scope),
            ..StyleQuery::button(ComponentVariant::Primary)
        })
    };
    assert_ne!(style(a).background, style(b).background);
    let source = |scope, label| -> Result<_, bricks_tokens::BricksError> {
        let control = button(label, ComponentVariant::Primary, true);
        body.append(&control);
        let mut installed = None;
        Sheet::prepare(&WidgetExt::display(&root), theme, Some(scope))?
            .install(&[control.clone().upcast()], &mut installed)?;
        Ok((control, installed))
    };
    let (left, style_a) = source(a, "甲")?;
    let (right, _style_b) = source(b, "乙")?;
    let host = DialogHost::new(&root)?;
    show(&root);
    assert!(left.grab_focus());
    let calls = Rc::new(Cell::new((0u32, 0u32)));
    let open = |scope: ScopeId, trigger: &Button| -> Result<_, bricks_tokens::BricksError> {
        let calls = calls.clone();
        host.confirm(
            ConfirmSpec {
                id: OverlayId::try_from(scope.raw())?,
                scope: Some(scope),
                title: "核對來源",
                message: "保留這一筆？",
                accept: "確認",
                trigger: Some(trigger.upcast_ref()),
                fallback: Some(fallback.upcast_ref()),
            },
            theme,
            move |yes| {
                let (mut accepted, mut cancelled) = calls.get();
                if yes {
                    accepted += 1;
                } else {
                    cancelled += 1;
                }
                calls.set((accepted, cancelled));
            },
        )
    };
    {
        let earlier = open(a, &left)?;
        show(&earlier.window);
        let survivor = open(b, &right)?;
        show(&survivor.window);
        assert!(survivor.accept.grab_focus());
        assert_eq!(host.detach(a), 1);
        assert!(focused(&survivor.window, &survivor.accept));
        assert_eq!(host.counts(), (1, 1, 1, 5));
        assert!(styled(&survivor.accept, publication, b));
        assert!(!styled(&earlier.accept, publication, a));
        earlier.cancel.emit_clicked();
        assert!(host.retire(survivor.ticket));
        assert_eq!(calls.get(), (0, 0));
        assert_eq!(host.counts(), (0, 0, 0, 0));
        assert!(left.grab_focus());
    }
    println!("GTK4 下層先卸載 上層第二個動作保留焦點 五個訊號有效");
    let lower = open(a, &left)?;
    lower.accept.emit_clicked();
    assert_eq!(calls.get(), (0, 0));
    assert_eq!(host.counts(), (0, 0, 1, 5));
    show(&lower.window);
    assert!(focused(&lower.window, &lower.cancel));
    assert!(lower.accept.grab_focus());
    let top = open(b, &right)?;
    show(&top.window);
    assert!(focused(&top.window, &top.cancel));
    assert!(styled(&lower.accept, publication, a) && styled(&top.accept, publication, b));
    assert!(styled(&left, publication, a) && styled(&right, publication, b));
    assert_eq!(host.counts(), (2, 2, 2, 10));
    lower.cancel.emit_clicked();
    assert_eq!(calls.get(), (0, 0));
    top.accept.emit_clicked();
    top.cancel.emit_clicked();
    assert_eq!(calls.get(), (1, 0));
    assert_eq!(host.counts(), (1, 1, 2, 10));
    assert!(focused(&lower.window, &lower.accept));
    assert_eq!(host.last_focus(), Some((top.ticket, FocusResult::Primary)));
    println!("GTK4 雙品牌開啟 發布 {publication} 來源 1 2 兩層十訊號 乙關閉後焦點回甲");
    body.remove(&left);
    drop(style_a);
    assert_eq!(host.detach(a), 1);
    assert_eq!(host.detach(a), 0);
    assert_eq!(host.counts(), (0, 0, 1, 5));
    assert!(!styled(&lower.accept, publication, a) && styled(&top.accept, publication, b));
    assert!(focused(&root, &fallback));
    assert_eq!(
        host.last_focus(),
        Some((lower.ticket, FocusResult::Fallback))
    );
    lower.accept.emit_clicked();
    assert!(!host.finish_exit(lower.ticket));
    let fresh = open(b, &right)?;
    show(&fresh.window);
    assert_ne!(fresh.ticket, top.ticket);
    assert!(fresh.accept.grab_focus());
    assert!(host.finish_exit(top.ticket));
    assert!(!host.finish_exit(top.ticket));
    top.accept.emit_clicked();
    assert!(focused(&fresh.window, &fresh.accept));
    assert_eq!(
        host.last_focus(),
        Some((lower.ticket, FocusResult::Fallback))
    );
    assert!(!styled(&top.accept, publication, b) && styled(&fresh.accept, publication, b));
    assert_eq!(host.counts(), (1, 1, 1, 5));
    assert_eq!(calls.get(), (1, 0));
    fresh.window.close();
    assert!(host.finish_exit(fresh.ticket));
    assert_eq!(calls.get(), (1, 1));
    assert!(focused(&root, &right));
    assert_eq!(host.counts(), (0, 0, 0, 0));
    println!("GTK4 甲卸載焦點回退 乙同號重開保留焦點 舊退場零效果 確認一次取消一次");
    // 另一個流程已更新原生焦點，舊視窗不能在離場時搶回。再測完全沒有合格目標。
    let switched = open(b, &right)?;
    show(&switched.window);
    assert!(fallback.grab_focus());
    switched.cancel.emit_clicked();
    assert!(focused(&root, &fallback));
    assert!(host.finish_exit(switched.ticket));
    assert_eq!(
        host.last_focus(),
        Some((switched.ticket, FocusResult::Moved))
    );
    let no_target = open(b, &right)?;
    show(&no_target.window);
    right.set_sensitive(false);
    fallback.set_sensitive(false);
    GtkWindowExt::set_focus(&root, None::<&Button>);
    no_target.cancel.emit_clicked();
    assert!(host.finish_exit(no_target.ticket));
    assert_eq!(
        host.last_focus(),
        Some((no_target.ticket, FocusResult::Unavailable))
    );
    assert!(GtkWindowExt::focus(&root).is_none());
    right.set_sensitive(true);
    fallback.set_sensitive(true);
    assert_eq!(calls.get(), (1, 3));
    println!("GTK4 已移動焦點不搶回 兩個目標停用不復焦");
    let witness = Rc::new(Cell::new(0));
    let seen = witness.clone();
    let weak = Rc::downgrade(&host);
    let last = host.confirm(
        ConfirmSpec {
            id: OverlayId::try_from(3)?,
            scope: Some(b),
            title: "卸載",
            message: "關閉來源",
            accept: "確認",
            trigger: None,
            fallback: None,
        },
        theme,
        move |_| {
            seen.set(seen.get() + 1);
            if let Some(owner) = weak.upgrade() {
                owner.detach(b);
            }
        },
    )?;
    show(&last.window);
    last.accept.emit_clicked();
    last.cancel.emit_clicked();
    assert_eq!(witness.get(), 1);
    assert!(!host.finish_exit(last.ticket));
    assert_eq!(host.counts(), (0, 0, 0, 0));
    // 運行至自己登記的空閒回呼，確保排在此前的真實退場回呼已經過主迴圈。
    let marker = Rc::new(Cell::new(false));
    let reached = marker.clone();
    gtk4::glib::idle_add_local_once(move || reached.set(true));
    let context = gtk4::glib::MainContext::default();
    for _ in 0..128 {
        if marker.get() {
            break;
        }
        context.iteration(false);
    }
    assert!(marker.get());
    assert_eq!(host.counts(), (0, 0, 0, 0));
    assert!(!host.failed());
    // 故障視窗的應用回覆展開時，不能讓錯誤離開原生訊號或停止健康視窗。
    {
        let isolated = Window::new();
        show(&isolated);
        let faulty = DialogHost::new(&isolated)?;
        let count = Rc::new(Cell::new(0));
        let entered = count.clone();
        let view = faulty.confirm(
            ConfirmSpec {
                id: OverlayId::try_from(1)?,
                scope: Some(a),
                title: "異常",
                message: "隔離",
                accept: "確認",
                trigger: None,
                fallback: None,
            },
            theme,
            move |_| {
                entered.set(entered.get() + 1);
                std::panic::resume_unwind(Box::new(()))
            },
        )?;
        show(&view.window);
        view.accept.emit_clicked();
        view.accept.emit_clicked();
        assert_eq!(count.get(), 1);
        assert!(faulty.failed() && !isolated.is_visible());
        assert_eq!(faulty.counts(), (0, 0, 0, 0));
        assert!(!host.failed() && root.is_visible());
    }
    println!("GTK4 回覆展開僅進入一次 故障視窗已關閉 健康視窗可重開");
    let parent_close = open(b, &right)?;
    show(&parent_close.window);
    host.shutdown();
    host.shutdown();
    parent_close.accept.emit_clicked();
    assert_eq!(calls.get(), (1, 3));
    assert_eq!(host.counts(), (0, 0, 0, 0));
    assert!(open(b, &right).is_err());
    root.destroy();
    let weak = [
        &lower,
        &top,
        &fresh,
        &switched,
        &no_target,
        &last,
        &parent_close,
    ]
    .map(|v| v.window.downgrade());
    drop((lower, top, fresh, switched, no_target, last, parent_close));
    assert!(weak.iter().all(|w| w.upgrade().is_none()));
    assert_eq!(Window::list_toplevels().len(), before);
    println!("GTK4 關閉內卸載只交付一次 堆疊 0 捲動鎖 0 待清理 0 訂閱 0");
    Ok(())
}
