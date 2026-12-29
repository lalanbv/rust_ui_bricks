//! 從現有規格繪製的資訊卡。手動定位的展廳和自動重排的應用共用樣式、焦點與事件。
use crate::{
    ContextMenuSpec, CurrencySwapSpec, Icon, PriceTrendCardSpec, SemanticTone, View,
    WeatherCardSpec, skin::*,
};
use egui::{Align2, FontId, Sense, WidgetInfo, WidgetType};

/// <summary>天氣符號由資料提供者選定。未提供預報符號的日子只顯示日期與溫度。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeatherIcon {
    Sun,
    Cloud,
    Rain,
    Snow,
}
impl WeatherIcon {
    /// <summary>給輔助節點使用的完整狀態文字。</summary>
    fn label(self) -> &'static str {
        match self {
            Self::Sun => "晴",
            Self::Cloud => "多雲",
            Self::Rain => "雨",
            Self::Snow => "雪",
        }
    }
    /// <summary>以原生筆畫繪製兩種圖示大小，避免因平台字型缺少符號而出現方塊。</summary>
    fn draw(self, s: &Sheet<'_>, x: i32, y: i32, large: bool) {
        let size = if large { 12. } else { 6. };
        let ink = if !large {
            s.t.text
        } else if self == Self::Sun {
            hex(0xf59e0b)
        } else {
            s.t.blue
        };
        let width = if large { 1.9 } else { 1.2 };
        let pt = |a: f32, b: f32| (x + (size * a).round() as i32, y + (size * b).round() as i32);
        match self {
            Self::Sun | Self::Snow => {
                if self == Self::Sun {
                    s.dot(x, y, size * 0.5, ink);
                }
                for j in 0..8 {
                    let a = j as f32 * std::f32::consts::FRAC_PI_4;
                    let ray = |r: f32| pt(r * a.cos(), r * a.sin());
                    s.path(
                        &[ray(if self == Self::Sun { 0.75 } else { 0. }), ray(1.)],
                        width,
                        ink,
                    );
                }
            }
            Self::Cloud | Self::Rain => {
                for (dx, dy, r) in [
                    (-0.55, -0.1, 0.4),
                    (-0.06, -0.38, 0.53),
                    (0.48, -0.14, 0.44),
                    (0., 0., 0.3),
                ] {
                    let (x, y) = pt(dx, dy);
                    s.dot(x, y, size * r, ink);
                }
                if self == Self::Rain {
                    for dx in [-0.44, 0., 0.44] {
                        s.path(&[pt(dx, 0.56), pt(dx - 0.15, 0.93)], width, ink);
                    }
                }
            }
        }
    }
}

/// <summary>最少一欄。按實際空間決定每列容量，保證完整顯示後續預報。</summary>
fn forecast_layout(w: i32, days: usize) -> (usize, i32) {
    let columns = ((w - 30) / 56).clamp(1, 7) as usize;
    let rows = days.div_ceil(columns) as i32;
    (columns, if days == 0 { 66 } else { 77 + 84 * rows })
}
/// <summary>首個危險動作之前插入分隔線，後續連續危險動作共用。</summary>
fn separate(items: &[(&str, SemanticTone)], i: usize) -> bool {
    i > 0 && items[i].1 == SemanticTone::Danger && items[i - 1].1 != SemanticTone::Danger
}
/// <summary>繪製與預留空間共用同一套列距。</summary>
fn menu_height(menu: &ContextMenuSpec<'_>) -> i32 {
    let separators = (0..menu.items.len())
        .filter(|&i| separate(menu.items, i))
        .count();
    20 + menu.items.len() as i32 * 45 + separators as i32 * 10
}

impl Sheet<'_> {
    /// <summary>以等寬數字對齊左右兩側，值過長時限制在自己的區域，完整內容由控制項標籤提供。</summary>
    fn card_number(&self, b: Box2, align: Align2, value: &str, size: f32, ink: Ink) {
        self.bounded(b, value, FontId::monospace(size * self.zoom), ink, align);
    }
    /// <summary>顯示目前天氣並依卡片寬度換行預報。傳回按下的原始預報索引。</summary>
    pub fn weather_card(
        &self,
        at: (i32, i32),
        width: i32,
        spec: &WeatherCardSpec<'_>,
        current: WeatherIcon,
        icons: &[WeatherIcon],
    ) -> Option<usize> {
        let (x, y) = at;
        let t = self.t;
        let count = spec.forecast_days.len();
        let (columns, h) = forecast_layout(width, count);
        self.card((x, y, width, h));
        current.draw(self, x + 33, y + 33, true);
        let source = spec.temperature_text;
        let available = (width - 129).max(40);
        let digits = (source.chars().count() as i32 * 16 + 4).clamp(36, available);
        self.card_number((x + 57, y + 11, digits, 44), L, source, 27., t.text);
        self.leading(
            (x + 64 + digits, y + 10, width - 83 - digits, 46),
            spec.location_summary,
            13.,
            true,
            t.dim,
        );
        let heading = self.ui.interact(
            self.rect((x, y, width, 58)),
            self.ui.id().with((self.key, x, y, "weather")),
            Sense::hover(),
        );
        heading.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Label,
                true,
                format!("{} {} {}", spec.location_summary, source, current.label()),
            )
        });
        if count == 0 {
            return None;
        }
        self.path(&[(x + 19, y + 59), (x + width - 19, y + 59)], 1., t.line);
        let mut result = None;
        for (i, &(day, temp)) in spec.forecast_days.iter().enumerate() {
            let row = i / columns;
            let slots = columns.min(count - row * columns) as i32;
            let col = (i % columns) as i32;
            let start = x + 15 + (width - 30) * col / slots;
            let end = x + 15 + (width - 30) * (col + 1) / slots;
            let top = y + 66 + 84 * row as i32;
            let symbol = icons.get(i).copied();
            let b = (start + 2, top, end - start - 4, 76);
            let label = format!("{day} {} {temp}", symbol.map_or("", WeatherIcon::label));
            let response = self.hit_with_id(b, &label, Sense::click(), heading.id.with(i));
            if response.hovered() {
                self.tile(b, 12, t.faint, CLEAR);
            }
            if response.clicked() {
                response.request_focus();
                result = Some(i);
            }
            self.fitted((start, top + 3, end - start, 22), day, 12., false, t.dim);
            if let Some(icon) = symbol {
                icon.draw(self, (start + end) / 2, top + 40, false);
            }
            self.card_number(
                (
                    start,
                    top + if symbol.is_some() { 54 } else { 35 },
                    end - start,
                    22,
                ),
                C,
                temp,
                13.,
                t.text,
            );
        }
        result
    }
    /// <summary>互換兩端的顯示位置，兩個數值始終由應用提供。無效掛載只讀。</summary>
    pub fn currency_swap(&self, at: (i32, i32), w: i32, spec: &mut CurrencySwapSpec<'_>) -> bool {
        let (x, y) = at;
        let mid = x + w / 2;
        let t = self.t;
        self.card((x, y, w, 85));
        let b = (mid - 21, y + 22, 42, 42);
        let mut changed = false;
        if spec.mount.is_valid() {
            let [(a, v), (bname, u)] = spec.sides();
            let label = format!("切換換算貨幣方向，{a} {v}，{bname} {u}");
            let r = self.hit_with_id(
                b,
                &label,
                Sense::click(),
                self.ui.id().with((self.key, "swap", spec.mount)),
            );
            changed = r.clicked();
            if changed {
                // 按下後可立刻改用空白鍵，換欄也沿用掛載識別。
                r.request_focus();
                spec.swapped = !spec.swapped;
            }
            self.dot(
                mid,
                y + 43,
                18.,
                if r.hovered() {
                    mix(t.chosen, t.blue, 0.12)
                } else {
                    t.chosen
                },
            );
        } else {
            self.dot(mid, y + 43, 18., t.neutral);
        }
        Icon::Swap.draw(
            self,
            mid,
            y + 43,
            if spec.mount.is_valid() {
                t.blue
            } else {
                t.edge
            },
        );
        for (i, (title, value)) in spec.sides().into_iter().enumerate() {
            let left = i == 0;
            // 窄卡保留中央 42 點切換區，讓貨幣名稱使用兩側剩餘空間。
            let inset = if w < 270 { 12 } else { 19 };
            let start = if left { x + inset } else { mid + 23 };
            let span = w / 2 - 23 - inset;
            let hdr = (start, y + 16, span, 24);
            self.bounded(
                hdr,
                title,
                sized(self.ui, 12.3 * self.zoom, false),
                t.dim,
                if left { L } else { R },
            );
            self.card_number(
                (start, y + 36, span, 32),
                if left { L } else { R },
                value,
                17.,
                t.text,
            );
        }
        changed
    }
    /// <summary>把折線卡的標題、數值、變化與選點合為一個元件。傳回原始索引，無資料時不建立命中區。</summary>
    pub fn price_trend_card(
        &self,
        at: (i32, i32),
        w: i32,
        spec: &mut PriceTrendCardSpec<'_>,
    ) -> Option<usize> {
        let (x, y) = at;
        let t = self.t;
        self.card((x, y, w, 160));
        // 價格需連同日期和末位數字一起閱讀。按字寬保留數值欄，兩欄放不下時改用三行表頭。
        let measure = |label: &str, font| {
            (self
                .ui
                .painter()
                .layout_no_wrap(label.to_owned(), font, t.text)
                .size()
                .x
                / self.zoom)
                .ceil() as i32
                + 2
        };
        let title_width = measure(spec.title, sized(self.ui, 12.3 * self.zoom, false));
        let value_width = measure(spec.current_value, FontId::monospace(14. * self.zoom));
        let stacked = !spec.points.is_empty() && title_width + value_width > w - 44;
        let split = ((w - 44) * 45 / 100)
            .min(w - 44 - value_width)
            .max(title_width);
        let title = if stacked {
            (x + 19, y + 6, w - 38, 20)
        } else {
            (x + 19, y + 16, split.min(w - 38), 28)
        };
        self.leading(title, spec.title, 12.3, false, t.dim);
        if spec.points.is_empty() {
            self.fitted((x + 16, y + 52, w - 32, 72), "尚無資料", 13., false, t.dim);
            return None;
        }
        self.card_number(
            if stacked {
                (x + 19, y + 25, w - 38, 21)
            } else {
                (x + 25 + split, y + 15, w - 44 - split, 30)
            },
            if stacked { L } else { R },
            spec.current_value,
            14.,
            t.blue,
        );
        if !spec.delta_label.is_empty() {
            self.leading(
                (x + 19, y + if stacked { 46 } else { 42 }, w - 38, 20),
                spec.delta_label,
                11.5,
                false,
                t.dim,
            );
        }
        let pad = (w / 9).min(45);
        let label = format!(
            "{} {} {}，選擇趨勢資料點",
            spec.title, spec.current_value, spec.delta_label
        );
        spec.highlight_index = spec.highlight_index.min(spec.points.len() - 1);
        let picked = self.trend_series(
            (x + pad, y + 69, w - pad * 2 - 1, 50),
            spec.points,
            spec.highlight_index,
            &label,
        );
        if let Some(i) = picked {
            spec.highlight_index = i;
        }
        picked
    }
    /// <summary>操作清單沿用核心的色調和選取索引。只回傳使用者意圖，危險操作由應用確認。</summary>
    pub fn context_menu_card(
        &self,
        at: (i32, i32),
        w: i32,
        menu: &ContextMenuSpec<'_>,
        icons: &[Icon],
    ) -> Option<usize> {
        if menu.items.is_empty() {
            return None;
        }
        let (x, y) = at;
        let t = self.t;
        self.card((x, y, w, menu_height(menu)));
        let mut cy = y + 31;
        let mut result = None;
        for (i, &(label, tone)) in menu.items.iter().enumerate() {
            if separate(menu.items, i) {
                cy += 10;
                self.path(&[(x + 19, cy - 27), (x + w - 19, cy - 27)], 1., t.line);
            }
            let b = (x + 14, cy - 19, w - 28, 38);
            let mut ink = match tone {
                SemanticTone::Danger => t.danger,
                SemanticTone::Success => t.ok,
                SemanticTone::Accent | SemanticTone::Info => t.blue,
                SemanticTone::Warning => {
                    if t.paper.g() < 128 {
                        hex(0xfbbf24)
                    } else {
                        hex(0x984d07)
                    }
                }
                SemanticTone::Neutral => t.text,
            };
            if menu.active_index == Some(i) {
                self.tile(b, 10, t.chosen, CLEAR);
            }
            if menu.mount.is_valid() {
                let id = self.ui.id().with((self.key, "menu", menu.mount, i));
                let r = self.hit_with_id(b, label, Sense::click(), id);
                if r.hovered() {
                    self.tile(b, 10, mix(t.chosen, t.paper, 0.5), CLEAR);
                }
                if r.clicked() {
                    result = Some(i);
                }
            } else {
                ink = t.edge;
            }
            let offset = if let Some(icon) = icons.get(i) {
                icon.draw(self, x + 32, cy - 1, ink);
                51
            } else {
                23
            };
            self.leading(
                (x + offset, cy - 18, w - offset - 18, 36),
                label,
                13.6,
                true,
                ink,
            );
            cy += 45;
        }
        result
    }
}

impl View<'_> {
    /// <summary>在目前欄寬顯示天氣與可點選的預報。圖示可少於預報數目。</summary>
    pub fn weather_card(
        &mut self,
        spec: &WeatherCardSpec<'_>,
        current: WeatherIcon,
        icons: &[WeatherIcon],
    ) -> Option<usize> {
        let w = self.ui.available_width().max(210.);
        let (_, h) = forecast_layout(w.floor() as i32, spec.forecast_days.len());
        self.block("weather", w, h as f32, |s, w| {
            s.weather_card((0, 0), w, spec, current, icons)
        })
    }
    /// <summary>自動配置換算卡片，回傳本幀是否切換方向。</summary>
    pub fn currency_swap(&mut self, spec: &mut CurrencySwapSpec<'_>) -> bool {
        self.block(
            "currency",
            self.ui.available_width().max(210.),
            85.,
            |s, w| s.currency_swap((0, 0), w, spec),
        )
    }
    /// <summary>自動配置折線卡。選點後，以新的索引更新卡片文案。</summary>
    pub fn price_trend_card(&mut self, spec: &mut PriceTrendCardSpec<'_>) -> Option<usize> {
        self.block(
            "price-trend",
            self.ui.available_width().max(210.),
            160.,
            |s, w| s.price_trend_card((0, 0), w, spec),
        )
    }
    /// <summary>自動配置操作清單。圖示由呼叫端選配，無項目時不預留空白卡片。</summary>
    pub fn context_menu_card(
        &mut self,
        menu: &ContextMenuSpec<'_>,
        icons: &[Icon],
    ) -> Option<usize> {
        if menu.items.is_empty() {
            return None;
        }
        self.block(
            "menu-card",
            self.ui.available_width().max(150.),
            menu_height(menu) as f32,
            |s, w| s.context_menu_card((0, 0), w, menu, icons),
        )
    }
}
