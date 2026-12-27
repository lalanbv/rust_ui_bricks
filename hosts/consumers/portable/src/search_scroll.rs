//! 長清單應將鍵盤活動項帶入可見區，單靠核對資料鍵不能證明項目實際可見。
use super::{
    Styles,
    bricks::{
        ComboboxState,
        behavior::ComboboxOption,
        tokens::{BricksError, IdAllocator},
    },
};

/// <summary>最末筆停用，倒數第二個可選項使用較長標題，迫使兩個宿主依實際列高定位。</summary>
pub(super) fn check(styles: Styles<'_>, ids: &mut IdAllocator) -> Result<(), BricksError> {
    let rows: Vec<_> = (0..256)
        .map(|id| ComboboxOption {
            id,
            label: if id == 254 { "Harbour" } else { "Station" },
            secondary: if id % 5 == 0 || id == 254 {
                "North terminal / city centre / regional shuttle"
            } else {
                "East"
            },
            enabled: id != 255 && id != 253,
        })
        .collect();
    #[cfg(feature = "egui")]
    immediate(styles, ComboboxState::new(ids.next_id()?, 0)?, &rows);
    #[cfg(feature = "iced")]
    messages(styles, ComboboxState::new(ids.next_id()?, 0)?, &rows);
    println!("可搜尋單選框 256 筆鍵盤定位及停用項檢查通過");
    Ok(())
}

/// <summary>檢查窄窗下實際輔助節點的下緣與點擊位置，避免只能用鍵盤選中畫面外的列。</summary>
#[cfg(feature = "egui")]
fn immediate(styles: Styles<'_>, mut state: ComboboxState<String>, rows: &[ComboboxOption<'_>]) {
    use bricks_egui::{
        combobox,
        egui::{self, Event, Key, Modifiers, accesskit::Role},
    };
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut draw = |events| {
        let mut result = None;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(224., 416.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    result = Some(combobox(ui, styles, "Station", "East", &state, rows));
                });
            },
        );
        let (response, change) = result.unwrap();
        if let Some(change) = change {
            state.update(change, rows).unwrap();
        }
        let tree = output.platform_output.accesskit_update.unwrap();
        let last = tree.nodes.iter().find_map(|(_, node)| {
            if node.role() == Role::ListBoxOption
                && node.label().is_some_and(|s| s.starts_with("Harbour"))
            {
                node.bounds()
            } else {
                None
            }
        });
        (response, last, state.active_key(), state.confirmed())
    };
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    draw(vec![]).0.request_focus();
    draw(vec![key(Key::ArrowDown)]);
    draw(vec![]);
    draw(vec![]);
    assert_eq!(draw(vec![key(Key::ArrowUp)]).2, Some(254));
    draw(vec![]);
    let (input, last, active, confirmed) = draw(vec![]);
    let row = last.expect("沒有鍵盤活動列的輔助節點");
    assert_eq!((active, confirmed), (Some(254), 0));
    let top = input.rect.bottom() as f64;
    assert!(
        row.y0 >= top && row.y1 <= top + 212.,
        "活動列仍在彈層外 {row:?} {top}"
    );
    // 高亮項留在原位時，允許使用者捲回清單中段，直到下一次鍵盤導覽。
    let pointer = egui::pos2(70., top as f32 + 80.);
    draw(vec![
        Event::PointerMoved(pointer),
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0., 600.),
            modifiers: Modifiers::NONE,
        },
    ]);
    for _ in 0..48 {
        draw(vec![]);
    }
    let (_, hidden, still_active, _) = draw(vec![]);
    assert_eq!(still_active, Some(254));
    assert!(hidden.is_none_or(|r| r.y0 > top + 212.), "重繪中斷手動捲動");
    assert_eq!(draw(vec![key(Key::ArrowUp)]).2, Some(252));
    draw(vec![]);
    assert_eq!(draw(vec![key(Key::ArrowDown)]).2, Some(254));
    draw(vec![]);
    let row = draw(vec![]).1.unwrap();
    assert!(row.y0 >= top && row.y1 <= top + 212.);
    let pos = egui::pos2((row.x0 + 10.) as f32, ((row.y0 + row.y1) / 2.) as f32);
    draw(vec![Event::PointerMoved(pos)]);
    let click = |pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    draw(vec![click(true)]);
    assert_eq!(draw(vec![click(false)]).3, 254);
}

/// <summary>讀回原生捲動容器的位移，不依賴外部視窗管理器。</summary>
#[cfg(feature = "iced")]
fn messages(styles: Styles<'_>, mut state: ComboboxState<String>, rows: &[ComboboxOption<'_>]) {
    use bricks_iced::{
        combobox,
        iced::{
            self, Event, Font, Pixels, Rectangle, Renderer, Size,
            advanced::{
                Layout, Shell, clipboard, layout, mouse,
                widget::{Id, Operation, Tree, operation::Scrollable},
            },
            keyboard::{
                self, Key, Location, Modifiers,
                key::{Code, Named, Physical},
            },
        },
    };
    #[derive(Default)]
    struct Position(Option<(Rectangle, f32)>);
    impl Operation for Position {
        /// <summary>讓宿主遍歷到選項捲動區。</summary>
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }
        /// <summary>儲存目前裁切範圍及實際捲動位移。</summary>
        fn scrollable(
            &mut self,
            _: Option<&Id>,
            rect: Rectangle,
            _: Rectangle,
            delta: iced::Vector,
            _: &mut dyn Scrollable,
        ) {
            self.0 = Some((rect, delta.y));
        }
    }
    let renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
    let mut tree = Tree::empty();
    let mut draw = |event: Option<Event>, point, width, index| {
        let view = Rectangle::with_size(Size::new(width, 352.));
        let mut ui = combobox(styles, "Station", "East", &state, rows, |change| change);
        tree.diff(&ui);
        let node = ui.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, view.size()),
        );
        let layout = Layout::new(&node);
        let mut pos = Position::default();
        ui.as_widget_mut()
            .operate(&mut tree, layout, &renderer, &mut pos);
        let bounds = pos.0.map(|(clip, scroll)| {
            let list = layout.children().nth(1).unwrap().children().nth(1).unwrap();
            let row = list
                .children()
                .next()
                .unwrap()
                .children()
                .nth(index)
                .unwrap();
            let mut bounds = row.bounds();
            bounds.y -= scroll;
            (clip, bounds, scroll)
        });
        if let Some(event) = event {
            let mut out = vec![];
            ui.as_widget_mut().update(
                &mut tree,
                &event,
                layout,
                mouse::Cursor::Available(point),
                &renderer,
                &mut clipboard::Null,
                &mut Shell::new(&mut out),
                &view,
            );
            for change in out {
                state.update(change, rows).unwrap();
            }
        }
        (bounds, state.active_key(), state.confirmed())
    };
    let key = |name, code| {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(name),
            modified_key: Key::Named(name),
            physical_key: Physical::Code(code),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: None,
            repeat: false,
        })
    };
    let up = || Some(key(Named::ArrowUp, Code::ArrowUp));
    let press = || {
        Some(Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        )))
    };
    let release = || {
        Some(Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        )))
    };
    let p = iced::Point::new(31., 44.);
    draw(press(), p, 324., 0);
    draw(release(), p, 324., 0);
    assert_eq!(draw(up(), p, 324., 254).1, Some(254));
    for width in [324., 185., 300.] {
        let (clip, row, scroll) = draw(None, p, width, 254).0.unwrap();
        assert!(
            scroll > 0.
                && row.y >= clip.y - 0.5
                && row.y + row.height <= clip.y + clip.height + 0.5,
            "活動列仍在裁切範圍外 {row:?} {clip:?} {scroll}"
        );
    }
    let (clip, _, old) = draw(None, p, 300., 254).0.unwrap();
    let wheel = Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Lines { x: 0., y: 16. },
    });
    draw(Some(wheel), clip.center(), 300., 254);
    let (bounds, active, _) = draw(None, p, 300., 254);
    assert_eq!(active, Some(254));
    assert!(old - bounds.unwrap().2 > clip.height, "重繪中斷手動捲動");
    assert_eq!(draw(up(), p, 300., 252).1, Some(252));
    let (clip, row, _) = draw(None, p, 300., 252).0.unwrap();
    assert!(clip.contains(row.center()));
    draw(press(), row.center(), 300., 252);
    assert_eq!(draw(release(), row.center(), 300., 252).2, 252);
}
