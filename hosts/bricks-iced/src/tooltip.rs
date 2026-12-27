//! 以同一棵介面樹量測原生按鈕和補充文字。行內回退參與排版，浮層繪製不佔用按鈕命中區。
pub use bricks_adapters::tooltip::TooltipHandle;
use bricks_adapters::tooltip::{TooltipMetrics, TooltipPaint};
use bricks_components::{TooltipPlan, TooltipSpec};
use iced::{
    Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Overlay, Shell, Widget, layout, mouse, overlay, renderer,
        widget::{Operation, Tree},
    },
    widget::{container, text},
};

/// <summary>用於單一按鈕或其他無子浮層的控制項。宿主先讓把手處理退出鍵，再決定是否關閉父層。</summary>
pub fn tooltip<'a, M: 'a>(
    trigger: impl Into<Element<'a, M>>,
    spec: TooltipSpec<'a>,
    handle: &TooltipHandle,
    focused: bool,
    inline_only: bool,
) -> Element<'a, M> {
    let label = container(text(spec.description().unwrap_or_default()).size(15))
        .padding([6, 10])
        .style(|theme: &Theme| {
            let palette = theme.palette();
            container::Style {
                background: Some(palette.text.into()),
                text_color: Some(palette.background),
                border: iced::Border::default().rounded(6),
                ..Default::default()
            }
        });
    Element::new(Hint {
        trigger: trigger.into(),
        label: label.into(),
        handle: handle.clone(),
        spec,
        focused,
        inline_only,
    })
}

struct Hint<'a, M> {
    trigger: Element<'a, M>,
    label: Element<'a, M>,
    handle: TooltipHandle,
    spec: TooltipSpec<'a>,
    focused: bool,
    inline_only: bool,
}

/// <summary>保留宿主傳入的捲動座標系，只有建立最上層繪製時才套用視口平移。</summary>
fn bounds(b: Rectangle) -> [f32; 4] {
    [b.x, b.y, b.width, b.height]
}

impl<M> Widget<M, Theme, Renderer> for Hint<'_, M> {
    /// <summary>文字及按鈕分開持有字形與互動狀態。</summary>
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.trigger), Tree::new(&self.label)]
    }
    /// <summary>每次換色或換字保留原按鈕的狀態。</summary>
    fn diff(&self, t: &mut Tree) {
        t.diff_children(&[self.trigger.as_widget(), self.label.as_widget()]);
    }
    /// <summary>繼承來源原有的尺寸偏好。</summary>
    fn size(&self) -> Size<Length> {
        self.trigger.as_widget().size()
    }
    /// <summary>以不換行的自然寬度選擇顯示方式。行內回退時再依父容器量測一次。</summary>
    fn layout(&mut self, t: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let button = self
            .trigger
            .as_widget_mut()
            .layout(&mut t.children[0], r, limits);
        let mut size = button.size();
        let natural = self.label.as_widget_mut().layout(
            &mut t.children[1],
            r,
            &layout::Limits::new(Size::ZERO, Size::INFINITE),
        );
        let measure = layout::Node::new(natural.size());
        let mut children = vec![button, measure];
        if self.handle.plan() == TooltipPlan::Inline {
            let label = self.label.as_widget_mut().layout(
                &mut t.children[1],
                r,
                &layout::Limits::new(Size::ZERO, limits.max()),
            );
            let pos = Point::new(0., size.height);
            size.height += label.size().height;
            size.width = size.width.max(label.size().width);
            children.push(label.move_to(pos));
        }
        layout::Node::with_children(size, children)
    }
    /// <summary>游標和焦點共用狀態。幾何變更後重新挑選方向，指標移至文字時保留浮層。</summary>
    fn update(
        &mut self,
        t: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let mut children = layout.children();
        let (Some(button), Some(measure)) = (children.next(), children.next()) else {
            return;
        };
        let old = self.handle.plan();
        let size = measure.bounds();
        // 上層游標只可延續眼前已存在的提示，不可穿透別的浮層去啟動按鈕。
        let pointer = match (cursor, old) {
            (mouse::Cursor::Levitating(p), TooltipPlan::Floating(r))
                if p.x >= r.x as f32
                    && p.x < r.right() as f32
                    && p.y >= r.y as f32
                    && p.y < r.bottom() as f32 =>
            {
                Some([p.x, p.y])
            }
            _ => cursor.position().map(|p| [p.x, p.y]),
        };
        let new = self.handle.project(
            self.spec,
            TooltipMetrics {
                anchor: bounds(button.bounds()),
                viewport: bounds(*viewport),
                size: [size.width, size.height],
                pointer,
                focused: self.focused,
                inline_only: self.inline_only,
            },
        );
        // 繪製階段發現錯位時，把手可能已回退，但上一幀的子樹尚未為行內文字預留位置。
        let inline_missing = new == TooltipPlan::Inline && children.next().is_none();
        if old != new || inline_missing {
            shell.invalidate_layout();
            shell.request_redraw();
        }
        self.trigger.as_widget_mut().update(
            &mut t.children[0],
            event,
            button,
            cursor,
            r,
            clipboard,
            shell,
            viewport,
        );
    }
    /// <summary>指標外觀只來自觸發控制項。</summary>
    fn mouse_interaction(
        &self,
        t: &Tree,
        l: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        l.children()
            .next()
            .map_or(mouse::Interaction::None, |button| {
                self.trigger.as_widget().mouse_interaction(
                    &t.children[0],
                    button,
                    cursor,
                    viewport,
                    r,
                )
            })
    }
    /// <summary>原生操作只傳給按鈕，補充說明不參與焦點導覽。</summary>
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        if let Some(button) = l.children().next() {
            self.trigger
                .as_widget_mut()
                .operate(&mut t.children[0], button, r, op);
        }
    }
    /// <summary>行內說明交給普通繪製，隨頁面一起捲動。</summary>
    fn draw(
        &self,
        t: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        l: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let mut children = l.children();
        if let Some(button) = children.next() {
            self.trigger.as_widget().draw(
                &t.children[0],
                r,
                theme,
                style,
                button,
                cursor,
                viewport,
            );
        }
        if self.handle.plan() == TooltipPlan::Inline
            && let Some(label) = children.nth(1)
        {
            self.label.as_widget().draw(
                &t.children[1],
                r,
                theme,
                style,
                label,
                mouse::Cursor::Unavailable,
                viewport,
            );
        }
    }
    /// <summary>以宿主提供的平移向量取代重算捲動距離。</summary>
    fn overlay<'b>(
        &'b mut self,
        t: &'b mut Tree,
        _: Layout<'b>,
        _: &Renderer,
        _: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let ticket = self.handle.pending()?;
        let rect = ticket.rect()?;
        let position = Point::new(rect.x as f32, rect.y as f32) + translation;
        Some(overlay::Element::new(Box::new(Floating {
            ticket,
            position,
            translation,
            tree: &mut t.children[1],
            label: &mut self.label,
        })))
    }
}
struct Floating<'b, 'a, M> {
    ticket: TooltipPaint,
    position: Point,
    translation: Vector,
    tree: &'b mut Tree,
    label: &'b mut Element<'a, M>,
}

impl<M> Overlay<M, Theme, Renderer> for Floating<'_, '_, M> {
    /// <summary>浮層使用文字原始尺寸，與先前量測採相同限制。</summary>
    fn layout(&mut self, r: &Renderer, _: Size) -> layout::Node {
        self.label
            .as_widget_mut()
            .layout(
                self.tree,
                r,
                &layout::Limits::new(Size::ZERO, Size::INFINITE),
            )
            .move_to(self.position)
    }
    /// <summary>延遲到達的舊繪製不再覆蓋新頁。完成標記置於框架的文字繪製呼叫之後。</summary>
    fn draw(
        &self,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        l: Layout<'_>,
        _: mouse::Cursor,
    ) {
        if self.ticket.rect().is_some() {
            self.label.as_widget().draw(
                self.tree,
                r,
                theme,
                style,
                l,
                mouse::Cursor::Unavailable,
                &l.bounds(),
            );
            // 讀取框架配置的節點，先消除捲動平移，再與原容器的整數量測核對。
            let b = l.bounds();
            self.ticket.acknowledge(bricks_components::tooltip::Rect {
                x: (b.x - self.translation.x).round() as i32,
                y: (b.y - self.translation.y).round() as i32,
                width: b.width.ceil() as i32,
                height: b.height.ceil() as i32,
            });
        }
    }
}
