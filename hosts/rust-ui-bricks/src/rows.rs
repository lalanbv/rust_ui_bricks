//! 可受控選取與查閱的資料列。由呼叫端持有穩定鍵、顯示內容和選取狀態。
use crate::{View, skin::*};
use egui::{Id, Response, Sense, Ui, WidgetInfo, WidgetType, vec2};
use std::{borrow::Cow, hash::Hash};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListEvent {
    Toggle(bool),
    Open,
}

/// <summary>列標題、說明、狀態和尾端操作可借用應用自己的字串。禁止勾選不影響查閱。</summary>
#[derive(Debug, Clone, Copy)]
pub struct ListRow<'a> {
    title: &'a str,
    caption: &'a str,
    status: &'a str,
    action: &'a str,
    selected: bool,
    selectable: bool,
    semantics: Option<crate::list::RowSemantics>,
}

impl<'a> ListRow<'a> {
    /// <summary>建立一個可勾選並檢視明細的資料列。</summary>
    pub fn new(title: &'a str, selected: bool) -> Self {
        Self {
            title,
            selected,
            caption: "",
            status: "",
            action: "明細",
            selectable: true,
            semantics: None,
        }
    }
    /// <summary>補充可搜尋的編號、聯絡人或時間。</summary>
    pub fn caption(mut self, caption: &'a str) -> Self {
        self.caption = caption;
        self
    }
    /// <summary>窄欄把狀態文字併入說明，不與查閱按鈕重疊。</summary>
    pub fn status(mut self, status: &'a str) -> Self {
        self.status = status;
        self
    }
    /// <summary>設定尾端操作的顯示名稱。</summary>
    pub fn action(mut self, action: &'a str) -> Self {
        self.action = action;
        self
    }
    /// <summary>停用時維持原有的受控值和明細按鈕。</summary>
    pub fn selectable(mut self, value: bool) -> Self {
        self.selectable = value;
        self
    }

    /// <summary>把列表核心的完整位置、勾選與焦點同時交給繪製和輔助樹。停用不會清掉既有勾選。</summary>
    pub fn semantics(mut self, state: crate::list::RowSemantics) -> Self {
        self.selected = state.selected;
        self.selectable = !state.disabled;
        self.semantics = Some(state);
        self
    }

    /// <summary>鍵盤和輔助技術可直接啟動。指標按下後若列已移位，放開位置也必須在同一控制項內。</summary>
    pub fn activated(response: &Response) -> bool {
        response.clicked()
            && (!response.clicked_by(egui::PointerButton::Primary)
                || response
                    .interact_pointer_pos()
                    .is_some_and(|pos| response.interact_rect.contains(pos)))
    }

    /// <summary>原生整合入口。兩個回應分別提供鍵盤、焦點與輔助技術的穩定目標。</summary>
    pub fn show(self, ui: &mut Ui, key: Id, t: Palette) -> (Response, Response) {
        let w = ui.available_width().floor().max(1.) as i32;
        let action_w = (16 + self.action.chars().count().min(6) as i32 * 14)
            .clamp(48, 100)
            .min(w / 2);
        let badge = !self.status.is_empty() && w >= action_w + 284;
        let inline = w >= action_w + 370;
        let subtitle: Cow<str> = if badge || self.status.is_empty() {
            self.caption.into()
        } else if self.caption.is_empty() {
            self.status.into()
        } else {
            format!("{} · {}", self.status, self.caption).into()
        };
        let two_lines = !inline && !subtitle.is_empty();
        let h = if two_lines {
            54
        } else {
            (ui.spacing().interact_size.y.ceil() as i32).max(34)
        };
        let rtl = ui.layout().prefer_right_to_left();
        let mirror = |(x, y, width, height): Box2| {
            if rtl {
                (w - x - width, y, width, height)
            } else {
                (x, y, width, height)
            }
        };
        let point = |x: i32| if rtl { w - x } else { x };
        let (rect, _) = ui.allocate_exact_size(vec2(w as f32, h as f32), Sense::hover());
        let s = Sheet {
            ui,
            t,
            origin: rect.min,
            zoom: 1.,
            key: "list-row",
        };
        let main = mirror((0, 0, (w - action_w - 5).max(1), h));
        let button = mirror((w - action_w, (h - 30) / 2, action_w, 30));
        // 兩個點擊區域使用資料鍵。排序後仍是同一列，文字相同的另一列不會取走焦點。
        let check = if self.selectable {
            s.ui.interact(s.rect(main), key, Sense::click())
        } else {
            let mut disabled = s.ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(s.rect(main))
                    .id(key.with("locked")),
            );
            disabled.disable();
            disabled.interact(s.rect(main), key, Sense::click())
        };
        let open =
            s.ui.interact(s.rect(button), key.with("open"), Sense::click());
        let label = || {
            [self.title, self.caption, self.status]
                .into_iter()
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        };
        check.widget_info(|| {
            WidgetInfo::selected(
                WidgetType::Checkbox,
                check.enabled(),
                self.selected,
                label(),
            )
        });
        open.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Button,
                open.enabled(),
                format!("{} · {}", self.action, label()),
            )
        });
        let focused = check.has_focus() || self.semantics.is_some_and(|s| s.focused);
        let mixed = self.semantics.is_some_and(|s| s.mixed);
        if let Some(state) = self.semantics {
            s.ui.ctx().accesskit_node_builder(key, |node| {
                if state.position > 0 && state.position <= state.total {
                    node.set_position_in_set(state.position);
                    node.set_size_of_set(state.total);
                }
                if mixed {
                    node.set_toggled(egui::accesskit::Toggled::Mixed);
                }
                if state.loading {
                    node.set_busy();
                }
                let mut description = String::new();
                for (enabled, name) in [
                    (state.active, "目前操作列"),
                    (state.focused, "導覽焦點"),
                    (state.incomplete, "資料未完整"),
                    (state.loading, "載入中"),
                    (state.error, "載入失敗"),
                ] {
                    if enabled {
                        if !description.is_empty() {
                            description.push('，');
                        }
                        description.push_str(name);
                    }
                }
                if !description.is_empty() {
                    node.set_description(description);
                }
            });
        }
        let active = check.enabled();
        let radius = t.cards.control_radius(10);
        if check.hovered() || focused || self.semantics.is_some_and(|s| s.selected) {
            s.tile(
                main,
                radius,
                if self.semantics.is_some_and(|s| s.selected) {
                    t.chosen
                } else {
                    t.faint
                },
                if focused { t.blue } else { CLEAR },
            );
        }
        let mid = h / 2;
        if self.semantics.is_some_and(|state| state.active) {
            s.path(&[(point(2), mid - 6), (point(2), mid + 6)], 2., t.marked);
        }
        let box_color = if !active {
            t.neutral
        } else if self.selected {
            t.blue
        } else {
            t.paper
        };
        let edge = if self.selected && active {
            t.blue
        } else {
            t.border
        };
        if w >= 68 {
            s.tile(
                mirror((4, mid - 8, 16, 16)),
                t.cards.control_radius(5),
                box_color,
                edge,
            );
            if mixed {
                s.path(
                    &[(point(8), mid), (point(16), mid)],
                    2.,
                    if self.selected && active {
                        t.on
                    } else {
                        t.text
                    },
                );
            } else if self.selected {
                s.path(
                    &[(point(8), mid), (point(11), mid + 3), (point(16), mid - 3)],
                    1.7,
                    if active { t.on } else { t.dim },
                );
            }
        }
        let end = main.2 - if badge { 74 } else { 6 };
        let ink = if active { t.text } else { t.dim };
        if two_lines {
            s.leading(mirror((30, 4, end - 30, 23)), self.title, 13.5, true, ink);
            s.leading(mirror((30, 27, end - 30, 22)), &subtitle, 12., false, t.dim);
        } else if inline && !subtitle.is_empty() {
            let split = (end + 30) / 2;
            s.leading(mirror((30, 0, split - 38, h)), self.title, 13.5, true, ink);
            s.leading(
                mirror((split, 0, end - split, h)),
                &subtitle,
                12.5,
                false,
                t.dim,
            );
        } else {
            s.leading(mirror((30, 0, end - 30, h)), self.title, 13.5, true, ink);
        }
        if badge {
            let b = mirror((end, mid - 11, 64, 22));
            s.tile(
                b,
                t.cards.control_radius(10),
                if active { t.chosen } else { t.neutral },
                CLEAR,
            );
            s.fitted(
                b,
                self.status,
                11.5,
                true,
                if active { t.marked } else { t.dim },
            );
        }
        s.tile(
            button,
            radius,
            if open.hovered() { t.chosen } else { t.faint },
            if open.has_focus() || open.hovered() {
                t.blue
            } else {
                t.border
            },
        );
        s.fitted(button, self.action, 12.5, true, t.blue);
        (check, open)
    }
}

impl View<'_> {
    /// <summary>在任意卡片或分欄呈現業務資料。只回報本次動作，資料由應用自行提交。</summary>
    pub fn list_row(&mut self, key: impl Hash, item: ListRow<'_>) -> Option<ListEvent> {
        let id = self.ui.make_persistent_id(("record-row", key));
        let (check, open) = item.show(self.ui, id, self.t);
        if ListRow::activated(&open) {
            Some(ListEvent::Open)
        } else if ListRow::activated(&check) {
            Some(ListEvent::Toggle(!item.selected))
        } else {
            None
        }
    }
}
