//! 命令搜尋與選取。自訂面板可單獨使用搜尋內容，也可由 View 建立搜尋列和對話框。
use crate::{
    behavior::{CommandItemRef, CommandPaletteEngine, RankedCommand},
    skin::*,
    tokens::CommandId,
};
use egui::{Key, Modifiers, Ui};

/// <summary>命令可附搜尋別名，停用項保留在列表但不接收操作。</summary>
#[derive(Clone, Copy)]
pub struct Command<'a> {
    pub label: &'a str,
    pub keywords: &'a str,
    pub disabled: bool,
}
impl<'a> From<&'a str> for Command<'a> {
    /// <summary>只提供標題時建立可用的命令。</summary>
    fn from(label: &'a str) -> Self {
        Self {
            label,
            keywords: "",
            disabled: false,
        }
    }
}

#[derive(Default)]
pub struct CommandPalette {
    engine: CommandPaletteEngine<1>,
    query: String,
    focus: bool,
    composition: crate::controls::Composition,
    ranked: Vec<RankedCommand>,
    selected: Option<Selection>,
    // 僅用於核對關閉當幀的組字位置歸屬。相鄰命令面板可能共用一個視口。
    search_field: Option<egui::Id>,
    close_button: Option<egui::Id>,
    restore: Option<CommandOrigin>,
}
/// <summary>來源索引、標題與實際按鈕共同識別目前命令，不把排名位置當作焦點身分。</summary>
struct Selection {
    index: usize,
    title: String,
    button: egui::Id,
}

/// <summary>常用命令借用本輪的固定空間，超過容量才建立完整陣列。兩條路徑均以來源次序編號，不截短搜尋結果。</summary>
fn command_items<'a, 's, T: Copy + Into<Command<'a>>>(
    commands: &[T],
    inline: &'s mut [CommandItemRef<'a>],
    overflow: &'s mut Vec<CommandItemRef<'a>>,
) -> &'s [CommandItemRef<'a>] {
    let mut items = commands.iter().copied().enumerate().map(|(i, c)| {
        let c = c.into();
        CommandItemRef {
            id: CommandId::from_raw(i as u64 + 1).unwrap_or(CommandId::INVALID),
            page_id: 0,
            group_id: 0,
            label: c.label,
            keywords: c.keywords,
            disabled: c.disabled,
        }
    });
    if commands.len() > inline.len() {
        overflow.clear();
        overflow.extend(items);
        return overflow;
    }
    let used = &mut inline[..commands.len()];
    for (slot, item) in used.iter_mut().zip(&mut items) {
        *slot = item;
    }
    used
}
/// <summary>以視口和圖層限定鍵盤來源，關閉只可交接至下一次繪製。</summary>
struct CommandOrigin {
    viewport: egui::ViewportId,
    layer: egui::LayerId,
    id: egui::Id,
    returning: Option<(u64, egui::LayerId)>,
}
impl CommandPalette {
    /// <summary>開始新的搜尋回合，不沿用上次的文字或游標。</summary>
    pub fn open(&mut self) {
        self.engine.open();
        self.restore = None;
        self.focus = true;
        self.selected = None;
        self.search_field = None;
        self.close_button = None;
        self.query.clear();
        self.composition = Default::default();
    }
    /// <summary>讓自訂面板與內建面板採用相同的快捷鍵和鍵盤來源。已由其他模態或選單接管時不消耗輸入。</summary>
    pub fn open_shortcut(&mut self, ctx: &egui::Context) -> bool {
        let shortcut = |event: &egui::Event| {
            matches!(event, egui::Event::Key {
                key: Key::K, pressed: true, repeat: false, modifiers, ..
            } if modifiers.matches_exact(Modifiers::COMMAND))
        };
        if self.is_open()
            || !ctx.input(|i| i.focused && i.events.iter().any(shortcut))
            || ctx.memory(|m| m.top_modal_layer().is_some())
            || egui::Popup::is_any_open(ctx)
        {
            return false;
        }
        // consume_key 會忽略部分額外修飾鍵。同一批事件中的其他快捷鍵要留給原本的接收者。
        ctx.input_mut(|i| i.events.retain(|event| !shortcut(event)));
        self.open_from(ctx);
        true
    }
    /// <summary>僅保留一次開啟的焦點來源，切頁、強制關閉及下次開啟都會捨棄。</summary>
    fn open_from(&mut self, ctx: &egui::Context) {
        self.open();
        if let Some(id) = ctx.memory(|m| m.focused())
            && let Some(source) = ctx.read_response(id)
        {
            self.restore = Some(CommandOrigin {
                viewport: ctx.viewport_id(),
                layer: source.layer_id,
                id,
                returning: None,
            });
        }
    }
    /// <summary>取消命令後，僅在目前視口的同一模態仍掌握焦點時交還來源。選取跳頁或卸載應呼叫 close。</summary>
    pub fn dismiss(&mut self, ctx: &egui::Context, owner: egui::LayerId) {
        let restore = self.restore.take();
        // 退出時文字欄位已畫完，宿主會先讀本幀輸出。其他圖層已接手時不得清掉它的候選窗。
        if let Some(search) = self.search_field
            && ctx.memory(|m| m.has_focus(search) && m.top_modal_layer() == Some(owner))
            && ctx
                .read_response(search)
                .is_some_and(|r| r.layer_id == owner)
        {
            ctx.output_mut(|out| out.ime = None);
        }
        self.close();
        if let Some(mut source) = restore
            && source.returning.is_none()
            && ctx.viewport_id() == source.viewport
            && ctx.input(|i| i.focused)
            && ctx.memory(|m| m.top_modal_layer() == Some(owner))
        {
            // 輔助技術或應用若已把焦點交給其他區域，不得追回焦點。
            let focused = ctx.memory(|m| m.focused());
            if focused.is_none_or(|target| {
                ctx.read_response(target)
                    .is_some_and(|r| r.layer_id == owner)
            }) {
                source.returning = Some((ctx.cumulative_frame_nr(), owner));
                self.restore = Some(source);
            }
        }
        ctx.request_repaint();
    }
    /// <summary>自訂命令面板收起後，在下一輪背景元件繪製完成時呼叫。略過整幀、失焦或其他操作接管即失效。</summary>
    pub fn restore_focus(&mut self, ctx: &egui::Context) {
        let Some((closed, owner)) = self.restore.as_ref().and_then(|r| r.returning) else {
            return;
        };
        let frame = ctx.cumulative_frame_nr();
        if frame == closed {
            return;
        }
        // 上輪的遮罩仍會封鎖繪製中的來源。等來源註冊完畢才移交，避免在退出當幀搶焦點。
        if let Some(origin) = self.restore.take()
            && closed.checked_add(1) == Some(frame)
            && ctx.viewport_id() == origin.viewport
            && ctx.input(|i| i.focused && !i.pointer.any_pressed() && !i.key_pressed(Key::Tab))
            && ctx.memory(|m| {
                m.top_modal_layer().is_none_or(|layer| layer == owner) && m.focused().is_none()
            })
            && !egui::Popup::is_any_open(ctx)
            && let Some(source) = ctx.read_response(origin.id)
            && source.layer_id == origin.layer
            && source.enabled()
            && source.sense.is_focusable()
            && source.interact_rect.is_positive()
            && ctx.content_rect().intersects(source.interact_rect)
        {
            source.request_focus();
            ctx.request_repaint();
        }
    }
    /// <summary>目前對話框是否已開啟。</summary>
    pub fn is_open(&self) -> bool {
        self.engine.is_open()
    }
    /// <summary>取出目前正式搜尋文字。</summary>
    pub fn query(&self) -> &str {
        &self.query
    }
    /// <summary>關閉並清除組字及選取狀態。</summary>
    pub fn close(&mut self) {
        self.engine.close();
        self.selected = None;
        self.search_field = None;
        self.close_button = None;
        self.composition = Default::default();
        self.restore = None;
        self.focus = false;
    }
    /// <summary>完整命令面板使用三個具名焦點。傳回執行的來源索引及關閉按鈕是否被按下。外層仍負責取消、切頁與復焦。</summary>
    pub fn content_with_close<'a, T: Copy + Into<Command<'a>>>(
        &mut self,
        ui: &mut Ui,
        hint: &str,
        commands: &[T],
        close_label: &str,
    ) -> (Option<usize>, bool) {
        if !self.is_open() {
            return (None, false);
        }
        let search = ui.make_persistent_id("command_search");
        let prior = ui.memory(|m| m.focused());
        // 框架在建立元件時已會移動焦點。先接住本層的切換，再依本次排名略過捲軸和停用項。
        let mut cycle = if ui.is_enabled()
            && ui.memory(|m| m.top_modal_layer() == Some(ui.layer_id()))
            && ui.input(|i| i.focused && i.key_pressed(Key::Tab) && !i.pointer.any_pressed())
            && prior.is_some_and(|id| {
                (id == search
                    || Some(id) == self.close_button
                    || self.selected.as_ref().is_some_and(|s| s.button == id))
                    && ui
                        .ctx()
                        .read_response(id)
                        .is_some_and(|r| r.layer_id == ui.layer_id())
            }) {
            ui.input_mut(|i| {
                let mut direction = None;
                i.events.retain(|event| {
                    if let egui::Event::Key {
                        key: Key::Tab,
                        pressed: true,
                        modifiers,
                        ..
                    } = event
                        && !modifiers.alt
                        && !modifiers.command
                        && !modifiers.ctrl
                        && !modifiers.mac_cmd
                    {
                        direction = Some(modifiers.shift);
                        return false;
                    }
                    true
                });
                direction
            })
        } else {
            None
        };
        if cycle.is_some() {
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            // 部分輸入法用定位鍵選字，從預編輯到提交的整輪都應留在原搜尋欄。
            if prior == Some(search)
                && (self.composition.check_focus(ui.ctx()) == Some(search)
                    || ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Ime(_)))))
            {
                cycle = None;
            }
        }
        // 繪製前預判、排名後確認，兩次必須使用同一個順序。無可執行結果就略過該站。
        let next = |back: bool, close: egui::Id, current: Option<egui::Id>| {
            if prior == Some(search) {
                if back {
                    close
                } else {
                    current.unwrap_or(close)
                }
            } else if prior == Some(close) {
                if back {
                    current.unwrap_or(search)
                } else {
                    search
                }
            } else if back {
                search
            } else {
                close
            }
        };
        // 焦點回到搜尋欄時，讓文字元件在這一輪就計算正確的候選窗位置。
        // 來源按鈕同批送來的組字、輸入或其他操作不能轉交給剛取得焦點的搜尋欄。
        if let Some(back) = cycle
            && let Some(close) = self.close_button
            && next(back, close, self.selected.as_ref().map(|s| s.button)) == search
            && ui.input(|i| {
                i.events.iter().all(|e| {
                    matches!(
                        e,
                        egui::Event::Key { pressed: false, .. }
                            | egui::Event::PointerMoved(_)
                            | egui::Event::MouseMoved(_)
                    )
                })
            })
        {
            ui.memory_mut(|m| m.request_focus(search));
        }
        let action = self.content(ui, hint, commands);
        ui.separator();
        let close = ui.button(close_label);
        self.close_button = Some(close.id);
        if let Some(back) = cycle
            && action.is_none()
            && !close.clicked()
        {
            let current = self.selected.as_ref().map(|s| s.button);
            let target = next(back, close.id, current);
            // 搜尋欄先於結果列繪製。焦點離開時同步撤回已寫入的組字位置，不能等下一次重繪。
            if target != search && ui.memory(|m| m.has_focus(search)) {
                ui.ctx().output_mut(|out| out.ime = None);
            }
            ui.memory_mut(|m| m.request_focus(target));
            ui.ctx().request_repaint();
        }
        (action, close.clicked())
    }
    /// <summary>搜尋已註冊的目的地和動作，按上下鍵選擇，確認鍵執行。回傳來源清單索引。</summary>
    pub fn content<'a, T: Copy + Into<Command<'a>>>(
        &mut self,
        ui: &mut Ui,
        hint: &str,
        commands: &[T],
    ) -> Option<usize> {
        if !self.is_open() {
            return None;
        }
        // 組字只畫在副本。選候選字用的確認鍵不能同時執行命令。
        let id = ui.make_persistent_id("command_search");
        self.search_field = Some(id);
        let ctx = ui.ctx().clone();
        let composing = self.composition.begin(&ctx, &[(id, &self.query)]);
        let edit = self.composition.edit(&ctx, id, &mut self.query, |text| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .id(id)
                    .hint_text(hint)
                    .desired_width(f32::INFINITY),
            )
        });
        self.composition.check_focus(&ctx);
        if self.focus {
            edit.request_focus();
            self.focus = false;
        }
        // 內建的十九項及常見短清單只借用堆疊。借用不跨繪製回合，避免在面板保留應用的文字。
        let mut inline = [CommandItemRef {
            id: CommandId::INVALID,
            page_id: 0,
            group_id: 0,
            label: "",
            keywords: "",
            disabled: true,
        }; 32];
        let mut overflow = Vec::new();
        let items = command_items(commands, &mut inline, &mut overflow);
        self.ranked.resize(items.len(), RankedCommand::EMPTY);
        let count = self
            .engine
            .filter_and_rank(&self.query, items, &mut self.ranked);
        let ranks = &self.ranked[..count];
        let on_result = self
            .selected
            .as_ref()
            .is_some_and(|s| ctx.memory(|m| m.has_focus(s.button)));
        if count == 0 {
            self.selected = None;
            if on_result || (edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                edit.request_focus();
            }
            ctx.accesskit_node_builder(id, |node| {
                node.set_label(hint);
                node.set_description("沒有符合的項目");
            });
            ui.label("沒有符合的項目");
            return None;
        }
        // 重新排名後按來源與文字找回選項，已被替換或停用的項目不能收到舊的確認。
        let mut stale = false;
        if !edit.changed()
            && let Some(selection) = &self.selected
        {
            if let Some(i) = ranks.iter().position(|r| {
                r.item_index == selection.index
                    && items[r.item_index].label == selection.title
                    && !items[r.item_index].disabled
            }) {
                self.engine.move_to_page(ranks, items, i..i + 1);
            } else {
                stale = true;
            }
        }
        let keys = ui.is_enabled()
            && ctx.input(|i| i.focused)
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && (edit.has_focus() || edit.lost_focus() || on_result)
            && !composing;
        let mut moved = false;
        if keys && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            self.engine.move_next(ranks, items);
            moved = true;
        }
        if keys && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            self.engine.move_prev(ranks, items);
            moved = true;
        }
        if moved {
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        let selected = self.engine.active_result_index();
        if selected.is_none() {
            self.selected = None;
        }
        if on_result && (stale || selected.is_none()) {
            edit.request_focus();
        }
        // 即使焦點留在輸入框，輔助技術仍能取得目前結果及位置，不把提示字當成搜尋內容。
        ctx.accesskit_node_builder(id, |node| {
            node.set_label(hint);
            if let Some(i) = selected {
                node.set_description(format!(
                    "第 {} 項，共 {count} 項，{}",
                    i + 1,
                    items[ranks[i].item_index].label
                ));
            } else {
                node.set_description("沒有可執行的命令");
            }
        });
        let mut action = None;
        if keys
            && !stale
            && ui.input(|i| i.key_pressed(Key::Enter))
            && self.engine.confirm_active(ranks, items).is_some()
        {
            action = selected.map(|i| ranks[i].item_index);
        }
        // 以一列與間隔為單位取整，避免短視窗只露出下一筆文字的上緣。捲動仍可逐點進行。
        let budget = (ui.ctx().content_rect().height() - 202.).clamp(54., 285.);
        let gap = ui.spacing().item_spacing.y;
        let row = ui.spacing().interact_size.y.max(32.).max(
            ui.text_style_height(&egui::TextStyle::Button) + 2. * ui.spacing().button_padding.y,
        );
        let stride = row + gap;
        let height = (((budget + gap) / stride).floor() * stride - gap).max(row);
        egui::ScrollArea::vertical()
            .max_height(height)
            .show(ui, |ui| {
                for (i, rank) in ranks.iter().enumerate() {
                    let item = &items[rank.item_index];
                    let active = selected == Some(i);
                    let r = ui
                        .push_id((rank.item_index, item.label), |ui| {
                            ui.add_enabled(
                                !item.disabled,
                                egui::Button::selectable(active, item.label)
                                    .truncate()
                                    .min_size(egui::vec2(ui.available_width(), row)),
                            )
                        })
                        .inner;
                    ctx.accesskit_node_builder(r.id, |node| {
                        node.set_selected(active);
                        if active {
                            node.set_description("目前命令");
                        }
                    });
                    if active {
                        let selection = self.selected.get_or_insert_with(|| Selection {
                            index: rank.item_index,
                            title: String::new(),
                            button: r.id,
                        });
                        selection.index = rank.item_index;
                        selection.button = r.id;
                        if selection.title != item.label {
                            item.label.clone_into(&mut selection.title);
                        }
                        ctx.accesskit_node_builder(id, |node| {
                            node.set_active_descendant(egui::accesskit::NodeId(r.id.value()));
                        });
                        if on_result && moved && !stale {
                            r.request_focus();
                        }
                    }
                    if r.clicked() && !(on_result && stale) {
                        action = Some(rank.item_index);
                    }
                    if active && (moved || edit.changed() || r.gained_focus()) {
                        r.scroll_to_me(None);
                    }
                }
            });
        if action.is_none() && keys && ui.input(|i| i.key_pressed(Key::Enter)) {
            edit.request_focus();
        }
        if action.is_some() {
            // 外層可能直接切頁，不一定經過 dismiss。僅撤回自己的編輯器輸出。
            if edit.has_focus() {
                ctx.output_mut(|out| out.ime = None);
            }
            self.engine.close();
        }
        action
    }
    /// <summary>顯示對話框與鍵盤捷徑。結束後把焦點交還原先的控制項。</summary>
    pub(crate) fn modal<'a, T: Copy + Into<Command<'a>>>(
        &mut self,
        ui: &Ui,
        id: egui::Id,
        t: Palette,
        hint: &str,
        commands: &[T],
        trigger: bool,
    ) -> Option<usize> {
        let ctx = ui.ctx();
        self.restore_focus(ctx);
        if !self.is_open() && ui.is_enabled() && ctx.memory(|m| m.allows_interaction(ui.layer_id()))
        {
            if trigger {
                self.open_from(ctx);
            } else {
                self.open_shortcut(ctx);
            }
        }
        if !self.is_open() {
            return None;
        }
        let mut action = None;
        let mut close = false;
        let inherited = ui.style().animation_time <= 0.;
        let response = egui::Modal::new(id)
            .area(t.modal_area_in(id, inherited))
            .frame(
                egui::Frame::popup(ui.style())
                    .fill(t.paper)
                    .corner_radius(18)
                    .inner_margin(20),
            )
            .show(ctx, |body| {
                crate::modal_access(body, "快速命令");
                body.set_width((ctx.content_rect().width() - 84.).clamp(160., 460.));
                if inherited {
                    body.style_mut().animation_time = 0.;
                }
                body.style_mut().visuals = ui.visuals().clone();
                body.spacing_mut().item_spacing = egui::vec2(8., 8.);
                body.heading("快速命令");
                (action, close) = self.content_with_close(body, hint, commands, "關閉");
            });
        if close || action.is_some() || response.should_close() {
            self.dismiss(ctx, response.response.layer_id);
        }
        action
    }
}
impl Sheet<'_> {
    /// <summary>繪製與展廳一致的搜尋入口。窄欄會保留按鍵圖示並省略過長的提示。</summary>
    pub fn command_trigger(&self, b: Box2, hint: &str) -> bool {
        let (x, y, w, h) = b;
        let t = self.t;
        self.card(b);
        let cy = y + h / 2;
        crate::Icon::Search.draw(self, x + 26, cy, t.dim);
        self.leading((x + 45, y, w - 102, h), hint, 13.5, true, t.dim);
        let mac = cfg!(target_os = "macos");
        let keys = if mac { "⌘K" } else { "Ctrl K" };
        let width = if mac { 26 } else { 38 };
        self.tile((x + w - 17 - width, cy - 10, width, 19), 4, CLEAR, t.edge);
        self.text((x + w - 17 - width / 2, cy - 1), C, keys, 10., false, t.dim);
        self.click(b, hint)
    }
}
