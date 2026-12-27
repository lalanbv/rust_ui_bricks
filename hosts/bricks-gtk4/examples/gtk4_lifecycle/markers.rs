//! 樣式替換退場可同步觸發宿主事件，這時舊提供器尚未從顯示裝置移除。
use bricks_gtk4::Sheet;
use bricks_resolve::{ThemePublisher, ThemeSpec};
use bricks_tokens::BricksError;
use gtk4::{Label, Widget, prelude::*};
use std::{cell::RefCell, error::Error, rc::Rc, slice::from_ref};

/// <summary>用實際通知重入準備流程，並檢查外部類別碰撞不造成半套安裝。</summary>
pub(super) fn verify() -> Result<(), Box<dyn Error>> {
    let publisher = ThemePublisher::new(&ThemeSpec::default())?;
    let theme = publisher.current();
    let widget: Widget = Label::new(None).upcast();
    let other: Widget = Label::new(None).upcast();
    let spare: Widget = Label::new(None).upcast();
    let display = widget.display();
    let original = widget.css_classes();
    let mut current = None;
    Sheet::prepare(&display, theme, None)?.install(from_ref(&widget), &mut current)?;
    let name = widget
        .css_classes()
        .into_iter()
        .find(|name| !original.contains(name))
        .ok_or("缺少樣式")?;
    let result = Rc::new(RefCell::new(None));
    let captured = result.clone();
    let target = other.clone();
    let nested = theme.clone();
    let hook = widget.connect_notify_local(Some("css-classes"), move |_, _| {
        let mut holder = None;
        let trial = Sheet::prepare(&target.display(), &nested, None)
            .and_then(|candidate| candidate.install(from_ref(&target), &mut holder));
        captured.replace(Some((trial, holder)));
    });
    drop(current.take());
    widget.disconnect(hook);
    let (status, mut kept) = result.take().ok_or("未觸發退場通知")?;
    status?;
    assert!(!other.has_css_class(&name));
    assert_eq!(Sheet::style_markers(&other), [(theme.publication_id, None)]);
    assert_eq!(widget.css_classes(), original);
    let previous = other.css_classes();
    spare.add_css_class(&name);
    let conflict = BricksError::host_failure("gtk4.class_in_use");
    let candidate = Sheet::prepare(&display, theme, None)?;
    assert_eq!(
        candidate.install(&[widget.clone(), spare.clone()], &mut kept),
        Err(conflict)
    );
    assert_eq!(other.css_classes(), previous);
    assert_eq!(widget.css_classes(), original);
    assert!(spare.has_css_class(&name));
    spare.remove_css_class(&name);
    Sheet::prepare(&display, theme, None)?.install(from_ref(&widget), &mut current)?;
    assert!(widget.has_css_class(&name));
    let active = current.as_mut().ok_or("新樣式未安裝")?;
    active.rebind(theme, None, from_ref(&widget))?;
    spare.add_css_class(&name);
    assert_eq!(active.rebind(theme, None, from_ref(&spare)), Err(conflict));
    assert_eq!(active.targets(), from_ref(&widget));
    drop(current);
    assert_eq!(widget.css_classes(), original);
    assert!(spare.has_css_class(&name));
    assert!(Sheet::style_markers(&spare).is_empty());
    assert_eq!(other.css_classes(), previous);
    println!("GTK4 樣式退場重入隔離，安裝與重綁碰撞均保留原目標");
    Ok(())
}
