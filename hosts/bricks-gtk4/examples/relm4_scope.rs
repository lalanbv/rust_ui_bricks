//! 使用實際 Relm4 控制器驗證 GTK4 樣式重用與世代守衛。
use bricks_adapters::gtk4::Relm4ControllerGuard;
use bricks_gtk4::{Sheet, button, entry};
use bricks_resolve::{ComponentVariant, ThemePublisher, ThemeSpec};
use bricks_tokens::{MountId, ThemeMode};
use gtk4::{Box as Container, Label, Orientation, Window, glib, prelude::*};
use relm4::{ComponentParts, ComponentSender, RelmApp, SimpleComponent};
use std::{cell::Cell, rc::Rc};

struct Controller {
    publisher: ThemePublisher,
    lifecycle: Rc<Cell<Relm4ControllerGuard>>,
}
struct Widgets {
    sheet: Option<Sheet>,
    parts: Vec<gtk4::Widget>,
}

impl SimpleComponent for Controller {
    type Init = (ThemePublisher, MountId);
    type Root = Window;
    type Widgets = Widgets;
    type Input = (u64, MountId);
    type Output = ();

    /// <summary>建立驗證視窗。</summary>
    fn init_root() -> Window {
        Window::builder()
            .title("鏽磚 · 控制器換色")
            .default_width(420)
            .default_height(180)
            .build()
    }

    /// <summary>只建立一次文字欄位，用帶世代的原生訊號驅動控制器。</summary>
    fn init(
        (publisher, mount): Self::Init,
        window: Window,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let lifecycle = Rc::new(Cell::new(Relm4ControllerGuard::new(1, mount)));
        let column = Container::new(Orientation::Vertical, 12);
        column.add_css_class("bricks-card");
        let caption = Label::new(Some("編輯文字後切換明暗"));
        caption.add_css_class("bricks-label");
        let field = entry("海岸設計室", &caption);
        let toggle = button("切換明暗", ComponentVariant::Primary, true);
        toggle.connect_clicked(move |_| {
            sender.input((1, mount));
        });
        column.append(&caption);
        column.append(&field);
        column.append(&toggle);
        window.set_child(Some(&column));
        let guard = lifecycle.clone();
        window.connect_close_request(move |_| {
            let mut state = guard.get();
            state.shutdown_or_detach();
            guard.set(state);
            glib::Propagation::Proceed
        });
        if std::env::var_os("BRICKS_RELM_SMOKE").is_some() {
            let step = Cell::new(0);
            let b = toggle.clone();
            let editor = field.clone();
            window.add_tick_callback(move |window, _| {
                step.set(step.get() + 1);
                if step.get() == 2 {
                    editor.set_text("確認保留");
                    b.emit_clicked();
                }
                if step.get() >= 6 {
                    println!("控制器切換後欄位 {}", editor.text());
                    window.close();
                    return glib::ControlFlow::Break;
                }
                glib::ControlFlow::Continue
            });
        }
        let parts = vec![
            column.upcast(),
            caption.upcast(),
            field.upcast(),
            toggle.upcast(),
        ];
        let model = Self {
            publisher,
            lifecycle,
        };
        let mut widgets = Widgets { sheet: None, parts };
        model.apply(&mut widgets);
        ComponentParts { model, widgets }
    }

    /// <summary>在處理排隊訊息前檢查是否仍為同一控制器實體。</summary>
    fn update(&mut self, (generation, mount): Self::Input, _: ComponentSender<Self>) {
        if self.lifecycle.get().accepts(generation, mount) {
            let mut appearance = self.publisher.current().appearance;
            appearance.mode = if appearance.mode == ThemeMode::Light {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            if let Err(error) = self.publisher.publish_appearance(appearance) {
                eprintln!("{}", error.code);
            }
        }
    }

    /// <summary>只替換控制項上的樣式標記。</summary>
    fn update_view(&self, widgets: &mut Widgets, _: ComponentSender<Self>) {
        self.apply(widgets);
    }
}

impl Controller {
    /// <summary>直接重用 GTK4 的發布與回收機制。</summary>
    fn apply(&self, widgets: &mut Widgets) {
        if !self.lifecycle.get().alive {
            return;
        }
        let result = Sheet::prepare(&widgets.parts[0].display(), self.publisher.current(), None)
            .and_then(|sheet| sheet.install(&widgets.parts, &mut widgets.sheet));
        if let Err(error) = result {
            eprintln!("{}", error.code);
        } else if std::env::var_os("BRICKS_RELM_SMOKE").is_some() {
            println!("控制器發布 {:?}", self.publisher.current().appearance.mode);
        }
    }
}

/// <summary>啟動 Relm4 工作階段。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let initial = (
        ThemePublisher::new(&ThemeSpec::default())?,
        MountId::try_from(1)?,
    );
    RelmApp::new("dev.rust-ui-bricks.scope").run::<Controller>(initial);
    Ok(())
}
