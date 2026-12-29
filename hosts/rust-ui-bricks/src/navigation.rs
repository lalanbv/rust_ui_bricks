//! 可收合的原生頁首。視窗寬度不足時同一份導覽項目改由選單提供。
use crate::{Icon, View, skin::*};
use egui::{Sense, vec2};

/// <summary>應用提供文字與圖示，索引始終依宣告順序。</summary>
#[derive(Clone, Copy, Debug)]
pub struct NavItem<'a> {
    pub label: &'a str,
    pub icon: Icon,
}
impl<'a> NavItem<'a> {
    /// <summary>建立一項可供工具列和窄窗選單共用的目的地。</summary>
    pub const fn new(icon: Icon, label: &'a str) -> Self {
        Self { icon, label }
    }
}
/// <summary>回報頁首意圖，不在元件內改動應用的頁面或資料。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavAction {
    Home,
    Section(usize),
    Commands,
    Account,
}
/// <summary>借用每幀的標題與頁籤。未設定命令和帳戶時，不保留空的按鈕區域。</summary>
#[derive(Clone, Copy)]
pub struct NavBar<'a> {
    brand: &'a str,
    items: &'a [NavItem<'a>],
    current: usize,
    account: Option<&'a str>,
    commands: bool,
    disabled: &'a [usize],
}
impl<'a> NavBar<'a> {
    /// <summary>由外部控制當前的頁籤索引，超出範圍時不標示選取。</summary>
    pub const fn new(brand: &'a str, items: &'a [NavItem<'a>], current: usize) -> Self {
        Self {
            brand,
            items,
            current,
            account: None,
            commands: false,
            disabled: &[],
        }
    }
    /// <summary>停用指定索引的動作。寬版與折疊選單都保留位置，並向輔助介面標記停用。</summary>
    pub const fn disabled(mut self, disabled: &'a [usize]) -> Self {
        self.disabled = disabled;
        self
    }
    /// <summary>加入帳戶或組織入口。</summary>
    pub const fn account(mut self, label: &'a str) -> Self {
        self.account = Some(label);
        self
    }
    /// <summary>加入命令入口，應用收到事件後開啟自己的命令面板。</summary>
    pub const fn commands(mut self) -> Self {
        self.commands = true;
        self
    }
}
impl Sheet<'_> {
    /// <summary>工作區入口由導覽列和單獨按鈕共用，窄版保留完整的輔助名稱。</summary>
    fn account_button(&self, b: Box2, name: &str) -> bool {
        let (right, y, size, _) = b;
        let t = self.t;
        self.tile(b, 16, t.faint, t.line);
        Icon::Office.draw(self, right + 18, y + 16, t.dim);
        if size > 47 {
            self.leading((right + 35, y, size - 42, 32), name, 12.6, true, t.dim);
        }

        self.click(b, name)
    }

    /// <summary>沿用資產目錄的淺底或深底獨立標誌，品牌文字由應用指定。</summary>
    fn bricks_mark(&self, x: i32, y: i32) {
        let dark = self.t.paper.g() < 128;
        crate::brand_mark(dark).animate(self.ui, self.rect((x - 3, y - 3, 34, 34)));
    }

    /// <summary>以實際使用的字體量測文字，回傳設計座標中的寬度。</summary>
    fn nav_width(&self, label: &str, size: f32) -> i32 {
        let galley = self.ui.painter().layout_no_wrap(
            label.to_owned(),
            sized(self.ui, size * self.zoom, true),
            self.t.text,
        );
        (galley.size().x / self.zoom).ceil() as i32
    }
    /// <summary>固定導覽列。窄視窗保留品牌與命令入口，其他目的地可由命令或選單選取。</summary>
    pub fn navigation(&self, w: i32, bar: NavBar<'_>) -> Option<NavAction> {
        let t = self.t;
        let mut action = None;
        let full = self.ui.max_rect();
        self.ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(full.left(), self.origin.y),
                vec2(full.width(), 65. * self.zoom),
            ),
            0,
            mix(t.paper, t.bg, 0.15),
        );
        self.path(&[(0, 64), (w, 64)], 1., t.line);
        if w < 150 {
            return None;
        }
        let inset = if w >= 700 { 32 } else { 12 };
        let mut right = w - inset;
        let compact = w < 540;
        if let Some(name) = bar.account {
            let size = if compact {
                36
            } else {
                (self.nav_width(name, 12.6) + 49).clamp(78, 186)
            };
            right -= size;
            let b = (right, 16, size, 32);
            if self.account_button(b, name) {
                action = Some(NavAction::Account);
            }
            right -= 8;
        }
        if bar.commands {
            let size = if compact { 36 } else { 131 };
            right -= size;
            let b = if compact {
                (right, 12, size, 40)
            } else {
                (right, 14, size, 36)
            };
            self.tile(b, t.cards.control_radius(12), t.faint, t.border);
            if compact {
                Icon::Search.draw(self, right + 18, 32, t.dim);
            } else {
                let mac = cfg!(target_os = "macos");
                if mac {
                    self.text((right + 12, 32), L, "⌘", 14., false, t.dim);
                } else {
                    Icon::Search.draw(self, right + 17, 32, t.dim);
                }
                self.text((right + 32, 32), L, "快速命令", 12.5, true, t.dim);
                let keys = if mac { "⌘K" } else { "Ctrl K" };
                let width = if mac { 26 } else { 36 };
                let x = right + 120 - width;
                self.tile((x, 23, width, 19), 4, CLEAR, t.edge);
                self.text((x + width / 2, 32), C, keys, 10., false, t.dim);
            }
            if self.click(b, "快速命令") {
                action = Some(NavAction::Commands);
            }
            right -= 12;
        }
        // 先預留操作區和選單按鈕，再裁切品牌，長名稱不會與頁籤的命中範圍重疊。
        let menu_space = if bar.items.is_empty() { 0 } else { 48 };
        let brand_w = (self.nav_width(bar.brand, 18.5) + 43)
            .clamp(72, 230)
            .min((right - inset - menu_space).max(0));
        if brand_w >= 28 {
            self.bricks_mark(inset, 18);
            if brand_w > 47 {
                self.leading(
                    (inset + 36, 5, brand_w - 36, 54),
                    bar.brand,
                    18.5,
                    true,
                    t.text,
                );
            }
            if self.click((inset, 6, brand_w, 52), bar.brand) {
                action = Some(NavAction::Home);
            }
        }
        if bar.items.is_empty() {
            return action;
        }
        let start = inset + brand_w + if compact { 8 } else { 23 };
        let width = |item: &NavItem<'_>| {
            self.nav_width(item.label, 13.7)
                .saturating_add(30)
                .clamp(50, 225)
        };
        let needed = bar
            .items
            .iter()
            .fold(-18i32, |sum, i| sum.saturating_add(width(i) + 18));
        if needed <= right - start {
            let mut x = start;
            for (i, item) in bar.items.iter().enumerate() {
                let span = width(item);
                let selected = i == bar.current;
                let disabled = bar.disabled.contains(&i);
                let c = if disabled {
                    mix(t.dim, t.paper, 0.55)
                } else if selected {
                    t.blue
                } else {
                    t.dim
                };
                if selected && !disabled {
                    self.tile(
                        (x - 6, 13, span + 12, 38),
                        t.cards.control_radius(11),
                        t.chosen,
                        CLEAR,
                    );
                }
                item.icon.draw(self, x + 10, 32, c);
                self.leading((x + 27, 6, span - 27, 52), item.label, 13.7, true, c);
                if selected {
                    self.tile((x, 62, span, 3), 2, t.blue, CLEAR);
                }
                if disabled {
                    let id = self.ui.id().with((self.key, "inactive", i));
                    let r = self
                        .ui
                        .interact(self.rect((x, 6, span, 52)), id, Sense::hover());
                    r.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, false, item.label)
                    });
                    self.ui.ctx().accesskit_node_builder(id, |node| {
                        node.set_role(egui::accesskit::Role::Button);
                        node.set_label(item.label);
                        node.set_disabled();
                    });
                } else {
                    let b = (x, 6, span, 52);
                    let target = self.hit_with_id(
                        b,
                        item.label,
                        Sense::click(),
                        self.ui.id().with((self.key, "section", i)),
                    );
                    self.ui.ctx().accesskit_node_builder(target.id, |node| {
                        node.set_selected(selected);
                    });
                    if target.hovered() {
                        let alpha = if target.is_pointer_button_down_on() {
                            0.16
                        } else {
                            0.07
                        };
                        self.tile(
                            (x - 6, 13, span + 12, 38),
                            t.cards.control_radius(11),
                            t.blue.gamma_multiply(alpha),
                            CLEAR,
                        );
                    }
                    if target.clicked() {
                        action = Some(NavAction::Section(i));
                    }
                }
                x += span + 18;
            }
        } else {
            let x = start.min(right - 36);
            let span = (right - x).clamp(36, 172);
            let b = (x, 14, span, 36);
            let selected = bar.items.get(bar.current).map_or("導覽", |i| i.label);
            self.tile(b, 12, t.chosen, CLEAR);
            Icon::Menu.draw(self, x + 18, 32, t.blue);
            if span >= 76 {
                self.leading((x + 34, 14, span - 39, 36), selected, 13., true, t.marked);
            }
            let trigger = self.hit(b, &format!("導覽選單，{selected}"), Sense::click());
            // 選單在獨立圖層繪製，沿用當前配色以免深色主題出現白底白字。
            egui::Popup::menu(&trigger)
                .frame(
                    egui::Frame::popup(self.ui.style())
                        .fill(t.paper)
                        .stroke(egui::Stroke::new(1_f32, t.line)),
                )
                .show(|ui| {
                    ui.style_mut().visuals = self.ui.visuals().clone();
                    ui.visuals_mut().selection.bg_fill = t.chosen;
                    ui.visuals_mut().selection.stroke.color = t.marked;
                    ui.set_width((ui.ctx().content_rect().width() - 48.).clamp(100., 224.));
                    ui.spacing_mut().item_spacing = vec2(4., 5.);
                    ui.visuals_mut().override_text_color = Some(t.text);
                    egui::ScrollArea::vertical()
                        .max_height((ui.ctx().content_rect().height() - 130.).clamp(48., 396.))
                        .show(ui, |ui| {
                            for (index, item) in bar.items.iter().enumerate() {
                                let entry =
                                    egui::Button::selectable(index == bar.current, item.label)
                                        .min_size(vec2(ui.available_width(), 34.))
                                        .truncate();
                                if ui
                                    .add_enabled(!bar.disabled.contains(&index), entry)
                                    .clicked()
                                {
                                    action = Some(NavAction::Section(index));
                                    ui.close();
                                }
                            }
                        });
                });
        }
        action
    }
}
impl View<'_> {
    /// <summary>單獨掛載組織或帳戶入口，回傳點擊意圖，帳戶資料與選單由應用持有。</summary>
    pub fn account_button(&mut self, name: &str) -> bool {
        self.block("account", 0., 32., |s, w| {
            let width = (s.nav_width(name, 12.6) + 49).clamp(78, 186).min(w);
            s.account_button((0, 0, width, 32), name)
        })
    }
    /// <summary>內嵌導覽只占用卡片內的範圍，不會蓋住所在視窗的固定導覽列。</summary>
    pub fn navigation(&mut self, bar: NavBar<'_>) -> Option<NavAction> {
        let width = self.ui.available_width();
        let (rect, _) = self
            .ui
            .allocate_exact_size(vec2(width, 65.), Sense::hover());
        let mut inner = self.ui.new_child(egui::UiBuilder::new().max_rect(rect));
        inner.shrink_clip_rect(rect);
        let sheet = Sheet {
            ui: &mut inner,
            origin: rect.min,
            zoom: 1.,
            t: self.t,
            key: "inline-nav",
        };
        sheet.navigation(width.floor() as i32, bar)
    }
    /// <summary>在根頁面最先呼叫。工具列固定在視窗頂端，捲動內容及其命中區都裁切在工具列下方。</summary>
    pub fn top_bar(&mut self, bar: NavBar<'_>) -> Option<NavAction> {
        let t = self.palette();
        let ui = self.native();
        let context = ui.ctx().content_rect();
        let rect = egui::Rect::from_min_size(context.min, vec2(context.width(), 65.));
        let mut top = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("bricks-header")
                .max_rect(rect),
        );
        top.set_clip_rect(rect);
        let sheet = Sheet {
            ui: &mut top,
            origin: rect.min,
            zoom: 1.,
            t,
            key: "header",
        };
        let result = sheet.navigation(rect.width().floor() as i32, bar);
        // 以獨立子區域固定表頭，不把表頭的實際位置算入捲動內容高度。
        ui.add_space(65.);
        let mut visible = ui.clip_rect();
        visible.min.y = visible.min.y.max(rect.bottom());
        ui.set_clip_rect(visible);
        result
    }
}

impl View<'_> {
    /// <summary>回到目前捲動頁面的起點，供導覽頁籤或搜尋結果切換內容時使用。</summary>
    pub fn scroll_to_top(&mut self) {
        let ui = self.native();
        ui.scroll_to_rect(
            egui::Rect::from_min_size(ui.max_rect().min, vec2(1., 1.)),
            Some(egui::Align::TOP),
        );
    }
}
