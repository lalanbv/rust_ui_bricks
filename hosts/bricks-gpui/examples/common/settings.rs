//! 只將共用設定頁轉為 GPUI 元素。輸入實體與指令驗證仍屬於視窗。
use super::*;
use bricks_workbench::{Control, SettingsPage};

impl Demo {
    /// <summary>所有設定按鈕共用掛載和事件檢查。組內單選保留原意圖，停用或過期的回呼無法交付。</summary>
    fn setting(&self, c: &Control, window: &Window, cx: &Context<Self>) -> gpui::AnyElement {
        let stamp = self.model.input_stamp();
        let key = c.key;
        let action = c.action;
        let choice = c.choice(&self.model);
        let controlled = choice.is_some();
        let change = c.intent(&self.model);
        let focused = self.focus.is_focused(window) && self.active == Some(key);
        let click = cx.listener(move |this, _, w, cx| {
            if stamp != this.model.input_stamp() || !this.model.enabled(action) {
                return;
            }
            let next = if controlled {
                change.and_then(|intent| this.model.resolve_choice(intent))
            } else {
                Some(action)
            };
            if let Some(next) = next {
                this.active = Some(key);
                this.focus.focus(w, cx);
                this.dispatch(next, w, cx);
            }
        });
        let theme = self.model.theme();
        if let Some(spec) = choice
            && spec.kind == bricks_workbench::ChoiceKind::Switch
        {
            return bricks_gpui::choice(theme, spec, focused, click).into_any_element();
        }
        let swatch = c.swatch(theme.appearance.mode);
        let button = focused_button(theme, c.spec(), focused, click);
        if let Some(dot) = swatch {
            return div()
                .relative()
                .child(button)
                .child(
                    div()
                        .absolute()
                        .right_2()
                        .top_3()
                        .size_3()
                        .rounded_full()
                        .border_1()
                        .border_color(color(
                            bricks_tokens::SemanticPalette::preset(
                                self.model.settings.draft.brand,
                                theme.appearance.mode,
                            )
                            .on_accent,
                        ))
                        .bg(color(dot)),
                )
                .into_any_element();
        }
        button.into_any_element()
    }

    /// <summary>固定頁首置於捲動區外，重排不替換兩個原生編輯器，色票與預覽跟隨本輪發布。</summary>
    pub(super) fn settings_view(
        &self,
        station: Entity<Editor>,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let page = self.model.settings_page();
        let preview = page.preview;
        let tokens =
            self.adapter
                .project_universal(self.model.theme(), None, StyleQuery::text_field());
        let s = tokens.surface;
        let width = f32::from(window.viewport_size().width);
        let columns = SettingsPage::columns(width);
        let wide = columns.is_some();
        let first = columns.map_or(width, |(left, _)| left);
        let stamp = self.model.input_stamp();
        let launch = div()
            .id("open-commands")
            .cursor_pointer()
            .rounded_lg()
            .border_1()
            .border_color(color(s.border))
            .p_2()
            .child(if width < 430. {
                "快速命令".into()
            } else {
                Palette::launcher()
            })
            .on_click(cx.listener(move |this, _, w, cx| {
                if stamp == this.model.input_stamp() {
                    this.palette_event(PaletteInput::Open, w, cx);
                }
            }));
        let action = |c: &Control| self.setting(c, window, cx);
        let stack = || div().flex().flex_col().gap_3().flex_shrink_0();
        let line = || div().flex().items_center().gap_2().flex_wrap();
        let card = || {
            stack()
                .p_4()
                .rounded(px(18.))
                .bg(color(s.surface_background))
                .border_1()
                .border_color(color(s.border))
        };
        let title = |name: &str| {
            div()
                .text_base()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(name.to_owned())
        };
        let caption = |name: &str| div().text_color(color(s.subtext)).child(name.to_owned());
        let header = line()
            .flex_shrink_0()
            .justify_between()
            .child(
                line()
                    .child(div().text_xl().child(self.model.title()))
                    .child(caption(&page.actions.title)),
            )
            .child(
                line()
                    .child(launch)
                    .children(page.actions.controls.iter().map(action)),
            );
        let workspace = card()
            .child(title(SettingsPage::WORKSPACE))
            .child(caption(self.model.field_label()))
            .child(self.input.clone())
            .child(caption(SettingsPage::SEARCH))
            .child(station)
            .child(caption(&page.stations.title))
            .children(page.stations.controls.iter().map(action));
        let mut geometry = card().child(title(SettingsPage::GEOMETRY));
        for group in [&page.radius, &page.spacing] {
            geometry = geometry
                .child(caption(&group.title))
                .child(line().children(group.controls.iter().map(action)));
        }
        let brands = card()
            .child(
                line()
                    .justify_between()
                    .child(title(&page.brands.title))
                    .child(action(&page.mode)),
            )
            .child(
                line().children(
                    page.brands
                        .controls
                        .iter()
                        .map(|c| div().w(px(111.)).child(action(c))),
                ),
            );
        let materials = card()
            .child(title(&page.materials.title))
            .child(
                line().children(
                    page.materials
                        .controls
                        .iter()
                        .map(|c| div().w(px(82.)).text_center().child(action(c))),
                ),
            )
            .child(
                line()
                    .p(px(f32::from(s.pad_px)))
                    .rounded(px(s.radius_px as f32))
                    .border_1()
                    .border_color(color(s.border))
                    .bg(color(s.canvas_background))
                    .child(caption("預覽"))
                    .child(preview),
            );
        let grid = div()
            .flex()
            .gap_4()
            .items_start()
            .when(!wide, |v| v.flex_col())
            .child(
                stack()
                    .when(wide, |v| v.w(px(first)))
                    .when(!wide, |v| v.w_full())
                    .child(workspace)
                    .child(geometry),
            )
            .child(
                stack()
                    .when(wide, |v| v.flex_1().min_w_0())
                    .when(!wide, |v| v.w_full())
                    .child(brands)
                    .child(materials),
            );
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_3()
            .text_sm()
            .child(header)
            .child(
                div()
                    .id("settings-content")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when(!self.model.notice.is_empty(), |v| {
                        v.child(div().pb_2().child(self.model.notice.clone()))
                    })
                    .child(grid),
            )
    }
}
