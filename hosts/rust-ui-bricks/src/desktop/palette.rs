//! 快速命令以獨立輸入緩衝接收預編輯，只有已完成文字才改變排名。
use bricks_egui::{BricksUi, Composition, color};
use bricks_workbench::{Palette, PaletteInput, PaletteKey as Nav, PaletteStamp};
use egui::{Context, Event, Id, Key};

#[derive(Default)]
pub(super) struct Search {
    pub(super) origin: Option<Id>,
    stamp: Option<PaletteStamp>,
    text: String,
    composition: Composition,
}

impl Search {
    /// <summary>先於單行編輯器擷取實體命令鍵。長按或組字的同一批輸入都不能開啟。</summary>
    pub(super) fn shortcut(ctx: &Context) -> bool {
        ctx.input_mut(|i| {
            let mut open = false;
            let ime = i.events.iter().any(|e| matches!(e, Event::Ime(_)));
            i.events.retain(|e| {
                if let Event::Key {
                    key: Key::K,
                    modifiers: m,
                    pressed: true,
                    repeat,
                    ..
                } = e
                    && (m.command || m.ctrl)
                    && !m.shift
                    && !m.alt
                {
                    open |= !*repeat && !ime;
                    return false;
                }
                true
            });
            open
        })
    }

    /// <summary>可見的命令按鈕與鍵盤導覽共用同一版次，當輪文字變更優先於確認。</summary>
    pub(super) fn draw(
        &mut self,
        ctx: &Context,
        view: &BricksUi<'_>,
        panel: &Palette,
    ) -> Option<PaletteInput> {
        let stamp = panel.stamp();
        let changed = self.stamp != Some(stamp);
        let fresh = self.stamp.is_none_or(|old| !old.same_open(stamp));
        if fresh {
            self.composition = Composition::default();
        }
        self.text.clear();
        self.text.push_str(panel.spec().query);
        self.stamp = Some(stamp);
        let id = Id::new("quick-commands");
        let query_id = id.with("query");
        let guard = self.composition.begin(ctx, &[(query_id, &self.text)]);
        let mut key = None;
        ctx.input_mut(|i| {
            i.events.retain(|e| {
                let Event::Key {
                    key: k,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } = e
                else {
                    return true;
                };
                if guard {
                    return true;
                }
                let v = match k {
                    Key::ArrowDown => Nav::Next,
                    Key::ArrowUp => Nav::Previous,
                    Key::Tab if modifiers.shift => Nav::Previous,
                    Key::Tab => Nav::Next,
                    Key::PageDown => Nav::PageNext,
                    Key::PageUp => Nav::PagePrevious,
                    Key::Enter => Nav::Confirm,
                    Key::Escape => Nav::Cancel,
                    Key::Backspace if self.text.is_empty() => Nav::Back,
                    Key::Home if self.text.is_empty() => Nav::Home,
                    Key::End if self.text.is_empty() => Nav::End,
                    _ => return true,
                };
                if !(*repeat && matches!(v, Nav::Confirm | Nav::Cancel | Nav::Back)) {
                    key.get_or_insert(v);
                }
                false
            });
        });
        let o = view.tokens.overlay;
        egui::Modal::new(id)
            .frame(
                egui::Frame::new()
                    .fill(color(o.panel_background))
                    .inner_margin(o.pad_px as f32)
                    .corner_radius(o.radius_px as f32)
                    .stroke(egui::Stroke::new(1_f32, color(o.border))),
            )
            .backdrop_color(color(o.backdrop))
            .show(ctx, |ui| {
                view.dialog(ui, |ui| {
                    ui.set_width((ctx.content_rect().width() - 64.).clamp(190., 470.));
                    ctx.accesskit_node_builder(ui.id(), |n| {
                        n.set_role(egui::accesskit::Role::Dialog);
                        n.set_modal();
                        n.set_label("快速命令");
                        n.set_description(panel.status());
                    });
                    let path = panel.path().items;
                    ui.horizontal_wrapped(|ui| {
                        if path.len() > 1 {
                            if ui.link(path[0]).clicked() {
                                key = Some(Nav::Root);
                            }
                            ui.label("›");
                        }
                        ui.heading(path[path.len() - 1]);
                        if ui.button("關閉  Esc").clicked() {
                            key = Some(Nav::Cancel);
                        }
                    });
                    let field = self
                        .composition
                        .edit(ctx, query_id, &mut self.text, |text| {
                            ui.add(
                                egui::TextEdit::singleline(text)
                                    .id(query_id)
                                    .hint_text("搜尋命令")
                                    .margin(egui::Margin::symmetric(10, 7))
                                    .desired_width(f32::INFINITY),
                            )
                        });
                    ctx.accesskit_node_builder(field.id, |n| n.set_label("搜尋命令"));
                    field.request_focus();
                    ctx.memory_mut(|m| {
                        m.set_focus_lock_filter(
                            field.id,
                            egui::EventFilter {
                                tab: true,
                                escape: true,
                                vertical_arrows: true,
                                ..Default::default()
                            },
                        )
                    });
                    ui.label(panel.status());
                    let compact = ui.available_width() < 340.;
                    // 窄窗保留完整一行說明。使用實際標題與查詢欄高度，分組名稱換行也不能擠出頁尾。
                    let used = ui.min_rect().height();
                    let footer = if compact { 86. } else { 59. };
                    let available =
                        ctx.content_rect().height() - used - 2. * o.pad_px as f32 - footer - 24.;
                    egui::ScrollArea::vertical()
                        .max_height(available.max(50.))
                        .show(ui, |ui| {
                            for r in panel.rows() {
                                let resp = ui
                                    .push_id((stamp, r.id), |ui| {
                                        ui.add_enabled(
                                            !r.disabled,
                                            egui::Button::selectable(r.active, r.caption())
                                                .min_size(egui::vec2(ui.available_width(), 31.)),
                                        )
                                    })
                                    .inner;
                                if changed && r.active && !ui.clip_rect().contains_rect(resp.rect) {
                                    resp.scroll_to_me(None);
                                }
                                if resp.clicked() {
                                    key = Some(Nav::Pick(r.id));
                                }
                            }
                        });
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(panel.range().start > 0, egui::Button::new("上一頁"))
                            .clicked()
                        {
                            key = Some(Nav::PagePrevious);
                        }
                        if ui
                            .add_enabled(
                                panel.range().end < panel.spec().matched_count,
                                egui::Button::new("下一頁"),
                            )
                            .clicked()
                        {
                            key = Some(Nav::PageNext);
                        }
                        if compact {
                            ui.end_row();
                        }
                        ui.small("↑ ↓ 選擇   Enter 執行");
                    });
                })
            });
        self.composition.check_focus(ctx);
        if self.text != panel.spec().query {
            return Some(PaletteInput::Edit(stamp, self.text.clone()));
        }
        key.filter(|k| !guard || *k == Nav::Cancel)
            .map(|k| PaletteInput::Key(stamp, k))
    }
}
