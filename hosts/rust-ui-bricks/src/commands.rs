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
    selected: Option<(usize, String)>,
    restore: Option<egui::Id>,
}
impl CommandPalette {
    /// <summary>開始新的搜尋回合，不沿用上次的文字或游標。</summary>
    pub fn open(&mut self) {
        self.engine.open();
        self.focus = true;
        self.selected = None;
        self.query.clear();
        self.composition = Default::default();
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
        self.composition = Default::default();
        self.restore = None;
        self.focus = false;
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
        let items: Vec<_> = commands
            .iter()
            .copied()
            .enumerate()
            .map(|(i, c)| {
                let c = c.into();
                CommandItemRef {
                    id: CommandId::from_raw(i as u64 + 1).unwrap_or(CommandId::INVALID),
                    page_id: 0,
                    group_id: 0,
                    label: c.label,
                    keywords: c.keywords,
                    disabled: c.disabled,
                }
            })
            .collect();
        self.ranked.resize(items.len(), RankedCommand::EMPTY);
        let count = self
            .engine
            .filter_and_rank(&self.query, &items, &mut self.ranked);
        let ranks = &self.ranked[..count];
        if count == 0 {
            self.selected = None;
            if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                edit.request_focus();
            }
            ui.label("沒有符合的項目");
            return None;
        }
        // 重新排名後按來源與文字找回選項，已被替換或停用的項目不能收到舊的確認。
        let mut stale = false;
        if !edit.changed()
            && let Some((idx, title)) = &self.selected
        {
            if let Some(i) = ranks.iter().position(|r| {
                r.item_index == *idx && items[*idx].label == title && !items[*idx].disabled
            }) {
                self.engine.move_to_page(ranks, &items, i..i + 1);
            } else {
                stale = true;
            }
        }
        let keys = ui.is_enabled() && (edit.has_focus() || edit.lost_focus()) && !composing;
        let mut moved = false;
        if keys && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            self.engine.move_next(ranks, &items);
            moved = true;
        }
        if keys && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            self.engine.move_prev(ranks, &items);
            moved = true;
        }
        if moved {
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        let selected = self.engine.active_result_index();
        self.selected = selected.map(|i| {
            let ix = ranks[i].item_index;
            (ix, items[ix].label.to_owned())
        });
        let mut action = None;
        if keys
            && !stale
            && ui.input(|i| i.key_pressed(Key::Enter))
            && self.engine.confirm_active(ranks, &items).is_some()
        {
            action = selected.map(|i| ranks[i].item_index);
        }
        egui::ScrollArea::vertical()
            .max_height((ui.ctx().content_rect().height() - 202.).clamp(54., 285.))
            .show(ui, |ui| {
                for (i, rank) in ranks.iter().enumerate() {
                    let item = &items[rank.item_index];
                    let active = selected == Some(i);
                    let r = ui.add_enabled(
                        !item.disabled,
                        egui::Button::selectable(active, item.label)
                            .truncate()
                            .min_size(egui::vec2(ui.available_width(), 32.)),
                    );
                    if r.clicked() {
                        action = Some(rank.item_index);
                    }
                    if active && (moved || edit.changed()) {
                        r.scroll_to_me(None);
                    }
                }
            });
        if action.is_none() && keys && ui.input(|i| i.key_pressed(Key::Enter)) {
            edit.request_focus();
        }
        if action.is_some() {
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
        if !self.is_open()
            && ui.is_enabled()
            && ctx.memory(|m| m.allows_interaction(ui.layer_id()))
            && (trigger || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)))
        {
            self.open();
            self.restore = ctx.memory(|m| m.focused());
        }
        if !self.is_open() {
            return None;
        }
        let mut action = None;
        let mut close = false;
        let response = egui::Modal::new(id)
            .frame(
                egui::Frame::popup(ui.style())
                    .fill(t.paper)
                    .corner_radius(18)
                    .inner_margin(20),
            )
            .show(ctx, |body| {
                body.set_width((ctx.content_rect().width() - 84.).clamp(160., 460.));
                body.style_mut().visuals = ui.visuals().clone();
                body.spacing_mut().item_spacing = egui::vec2(8., 8.);
                body.heading("快速命令");
                action = self.content(body, hint, commands);
                body.separator();
                close = body.button("關閉").clicked();
            });
        if close || action.is_some() || response.should_close() {
            if let Some(previous) = self.restore.take() {
                ctx.memory_mut(|m| m.request_focus(previous));
            }
            self.close();
            ctx.request_repaint();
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
