//! 以觸發元件的實際位置進行排版。延後繪製的純文字不插入命中區，不變更按鈕焦點。
use super::{Color, color};
pub use bricks_adapters::tooltip::TooltipHandle;
use bricks_adapters::tooltip::TooltipMetrics;
use bricks_components::{TooltipPlan, TooltipSpec};
use gpui::{
    App, AvailableSpace, Bounds, DispatchPhase, MouseMoveEvent, Pixels, Point, TextRun, Window,
    canvas, fill, point, prelude::*, px,
};

/// <summary>依捲動和縮放後的邏輯座標判斷指標轉移。只有跨越有效區域時需要額外重繪。</summary>
fn inside(b: Bounds<Pixels>, plan: TooltipPlan, p: Point<Pixels>) -> bool {
    // 與共用量測的向外取整一致。否則游標停在半個像素寬的邊緣時可能一直不觸發離開。
    let x = f32::from(p.x);
    let y = f32::from(p.y);
    let hit = b.size.width > px(0.)
        && b.size.height > px(0.)
        && x >= f32::from(b.left()).floor()
        && x < f32::from(b.right()).ceil()
        && y >= f32::from(b.top()).floor()
        && y < f32::from(b.bottom()).ceil();
    hit || matches!(plan,TooltipPlan::Floating(r)
        if x>=r.x as f32 && x<r.right() as f32 && y>=r.y as f32 && y<r.bottom() as f32)
}

/// <summary>加到具有相對定位的觸發項。當把手要求行內回退，呼叫端在按鈕之外顯示原文。</summary>
pub fn tooltip(
    spec: TooltipSpec<'_>,
    handle: &TooltipHandle,
    focused: bool,
    inline_only: bool,
    ink: Color,
    paper: Color,
) -> impl IntoElement + use<> {
    let handle = handle.clone();
    let text = gpui::SharedString::from(spec.description().unwrap_or_default().to_owned());
    // 原生單行塑形器不能接收換行。多行補充說明交回普通文字版面。
    let inline_only = inline_only || text.contains(['\n', '\r']);
    let plain = text.clone();
    canvas(
        move |anchor, w, cx| {
            let line = if inline_only || plain.is_empty() {
                None
            } else {
                let run = TextRun {
                    len: plain.len(),
                    font: w.text_style().font(),
                    color: color(paper).into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                Some(w.text_system().shape_line(plain, px(15.), &[run], None))
            };
            let viewport = w.viewport_size();
            let cursor = w.mouse_position();
            let line_height = w.line_height();
            let old = handle.plan();
            let plan = handle.project(
                TooltipSpec::plain(&text),
                TooltipMetrics {
                    anchor: [
                        anchor.left().into(),
                        anchor.top().into(),
                        anchor.size.width.into(),
                        anchor.size.height.into(),
                    ],
                    viewport: [0., 0., viewport.width.into(), viewport.height.into()],
                    size: line.as_ref().map_or([0., 0.], |l| {
                        [(l.width + px(20.)).into(), (line_height + px(12.)).into()]
                    }),
                    pointer: Some([cursor.x.into(), cursor.y.into()]),
                    focused,
                    inline_only,
                },
            );
            if (old == TooltipPlan::Inline) != (plan == TooltipPlan::Inline) {
                // 只在行內說明改變時更新父版面，不能每次量測都要求下一幀。
                w.defer(cx, |w, _| w.refresh());
            }
            let current = inside(anchor, plan, cursor);
            if let Some(line) = line
                && let Some(ticket) = handle.pending()
                && let Some(r) = ticket.rect()
            {
                let origin = point(px(r.x as f32), px(r.y as f32));

                // 讓排版引擎建立獨立根節點。延後繪製時使用該節點回傳的邊界，不能以要求的座標代替。
                let mut overlay = canvas(
                    |_, _, _| (),
                    move |panel, (), w, cx| {
                        if ticket.rect().is_none() {
                            return;
                        }
                        w.paint_quad(fill(panel, color(ink)).corner_radii(px(6.)));
                        if line
                            .paint(
                                panel.origin + point(px(10.), px(6.)),
                                line_height,
                                gpui::TextAlign::Left,
                                None,
                                w,
                                cx,
                            )
                            .is_ok()
                        {
                            let actual = bricks_components::tooltip::Rect {
                                x: f32::from(panel.left()).round() as i32,
                                y: f32::from(panel.top()).round() as i32,
                                width: f32::from(panel.size.width).ceil() as i32,
                                height: f32::from(panel.size.height).ceil() as i32,
                            };
                            if !ticket.acknowledge(actual) {
                                w.defer(cx, |w, _| w.refresh());
                            }
                        }
                    },
                )
                .w(px(r.width as f32))
                .h(px(r.height as f32))
                .into_any_element();
                overlay.layout_as_root(AvailableSpace::min_size(), w, cx);
                w.defer_draw(overlay, origin, 1, None);
            }
            (current, plan)
        },
        move |anchor, (current, plan), w, _| {
            w.on_mouse_event(
                move |event: &MouseMoveEvent, phase: DispatchPhase, w: &mut Window, _: &mut App| {
                    if phase == DispatchPhase::Capture
                        && current != inside(anchor, plan, event.position)
                    {
                        w.refresh();
                    }
                },
            );
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bricks_components::tooltip::Rect;
    use gpui::size;
    /// <summary>同一指標從按鈕跨到已開啟提示仍在閱讀範圍，只有提示可延長懸停。另一顆相鄰按鈕的邊界應排除。</summary>
    #[test]
    fn pointer_tracks_trigger_and_visible_panel_only() {
        let b = Bounds::new(point(px(15.), px(50.)), size(px(90.), px(34.)));
        let rect = Rect {
            x: 2,
            y: 12,
            width: 140,
            height: 38,
        };
        let shown = TooltipPlan::Floating(rect);
        let marks = [
            (15., 50., true),
            (104.99, 83.99, true),
            (105., 60., false),
            (25., 84., false),
            (10., 30., false),
        ];
        for (x, y, hit) in marks {
            assert_eq!(
                inside(b, TooltipPlan::Hidden, point(px(x), px(y))),
                hit,
                "{x} {y}"
            );
        }
        let partial = Bounds::new(point(px(15.6), px(50.6)), size(px(90.), px(34.)));
        assert!(inside(
            partial,
            TooltipPlan::Hidden,
            point(px(15.5), px(50.5))
        ));
        assert!(!inside(
            partial,
            TooltipPlan::Hidden,
            point(px(14.9), px(50.5))
        ));
        assert!(inside(b, shown, point(px(10.), px(30.))));
        assert!(!inside(b, shown, point(px(142.), px(30.))));
        assert!(!inside(b, TooltipPlan::Inline, point(px(10.), px(30.))));
    }
}
