//! GTK4 原生樣式安裝與控制項。每份安裝都有獨立標記，不依賴視窗內部的發布號全域唯一。
pub mod dialog;
mod number_stepper;
pub use number_stepper::number_stepper;
mod style_tag;
mod tooltip;
pub use tooltip::Tooltip;
mod window;
use bricks_adapters::gtk4::Gtk4Adapter;
use bricks_resolve::{ComponentVariant, PublishedTheme, StyleQuery};
use bricks_tokens::{BricksError, PublicationId, ScopeId};
use gtk4::{Button, CssProvider, Entry, Widget, gdk::Display, glib, prelude::*};
use std::{cell::Cell, fmt::Write, rc::Rc};
pub use window::prepare_window;

use style_tag::Tag;

/// <summary>持有顯示裝置註冊與控制項弱參考，不延長視窗存活期。</summary>
pub struct Sheet {
    display: Display,
    provider: CssProvider,
    theme: PublishedTheme,
    scope: Option<ScopeId>,
    tag: Tag,
    failed: Rc<Cell<bool>>,
    widgets: Vec<glib::WeakRef<Widget>>,
}

impl Sheet {
    /// <summary>產生只匹配本批明確標記控制項的規則，解析失敗時保留既有樣式。</summary>
    pub fn prepare(
        display: &Display,
        theme: &PublishedTheme,
        scope: Option<ScopeId>,
    ) -> Result<Self, BricksError> {
        let tag = Tag::acquire(theme.publication_id, scope)?;
        let provider = CssProvider::new();
        let failed = Rc::new(Cell::new(false));
        let diagnostic = failed.clone();
        provider.connect_parsing_error(move |_, _, error| {
            diagnostic.set(true);
            eprintln!("樣式解析失敗 {error}");
        });
        provider.load_from_data(&css(&tag, theme, scope));
        if failed.get() {
            return Err(BricksError::host_failure("gtk4.invalid_style"));
        }
        gtk4::style_context_add_provider_for_display(
            display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        Ok(Self {
            display: display.clone(),
            provider,
            theme: theme.clone(),
            scope,
            tag,
            failed,
            widgets: Vec::new(),
        })
    }

    /// <summary>只對仍在使用的樣式檢查延後診斷。</summary>
    pub fn healthy(&self) -> bool {
        !self.failed.get()
    }

    /// <summary>取得此刻仍由樣式管理的節點。宿主在提交前保留它們，並凍結通知直到模型完成換版。</summary>
    pub fn targets(&self) -> Vec<Widget> {
        self.widgets.iter().filter_map(|w| w.upgrade()).collect()
    }

    /// <summary>讀回控制項上的鏽磚樣式標記，僅供當下診斷。應用請保留 rust-ui-bricks-sheet- 前綴給本庫。</summary>
    pub fn style_markers(widget: &impl IsA<Widget>) -> Vec<(PublicationId, Option<ScopeId>)> {
        widget
            .css_classes()
            .iter()
            .filter_map(|name| Tag::identify(name))
            .collect()
    }

    /// <summary>在任何寫入前拒絕接管外部同名類別。重新繫結時允許保留原有目標。</summary>
    fn check_classes(&self, widgets: &[Widget], old: &[Widget]) -> Result<(), BricksError> {
        if widgets
            .iter()
            .any(|widget| widget.has_css_class(&self.tag) && !old.contains(widget))
        {
            return Err(BricksError::host_failure("gtk4.class_in_use"));
        }
        Ok(())
    }

    /// <summary>同一發布重新建立動態控制項時沿用原提供器。跨發布或跨來源必須重新準備。</summary>
    pub fn rebind(
        &mut self,
        theme: &PublishedTheme,
        scope: Option<ScopeId>,
        widgets: &[Widget],
    ) -> Result<(), BricksError> {
        if self.scope != scope
            || self.theme.publication_id != theme.publication_id
            || self.theme.appearance != theme.appearance
            || !std::sync::Arc::ptr_eq(&self.theme.snapshot, &theme.snapshot)
        {
            return Err(BricksError::stale("gtk4.wrong_publication"));
        }
        if !self.healthy() {
            return Err(BricksError::host_failure("gtk4.deferred_css"));
        }
        let old = self.targets();
        self.check_classes(widgets, &old)?;
        let guards: Vec<_> = old
            .iter()
            .chain(widgets)
            .map(|w| w.freeze_notify())
            .collect();
        for widget in old {
            if !widgets.contains(&widget) {
                widget.remove_css_class(&self.tag);
            }
        }
        self.widgets.clear();
        for widget in widgets {
            widget.add_css_class(&self.tag);
            self.widgets.push(widget.downgrade());
        }
        drop(guards);
        Ok(())
    }

    /// <summary>凍結整批通知後替換標記，保留應用自己的類別。守衛離開才恢復通知。</summary>
    pub fn install(
        mut self,
        widgets: &[Widget],
        previous: &mut Option<Self>,
    ) -> Result<(), BricksError> {
        if !self.healthy() {
            return Err(BricksError::host_failure("gtk4.deferred_css"));
        }
        self.check_classes(widgets, &[])?;
        let mut all = widgets.to_vec();
        if let Some(sheet) = previous.as_ref() {
            for old in sheet.widgets.iter().filter_map(|w| w.upgrade()) {
                if !all.contains(&old) {
                    all.push(old);
                }
            }
        }
        let guards: Vec<_> = all.iter().map(|w| w.freeze_notify()).collect();
        for widget in widgets {
            widget.add_css_class(&self.tag);
            self.widgets.push(widget.downgrade());
        }
        drop(previous.replace(self));
        drop(guards);
        Ok(())
    }
}

impl Drop for Sheet {
    /// <summary>只移除自身標記與提供器，其他視窗即使發布號相同仍可繼續使用。</summary>
    fn drop(&mut self) {
        for widget in self.widgets.iter().filter_map(|w| w.upgrade()) {
            widget.remove_css_class(&self.tag);
        }
        gtk4::style_context_remove_provider_for_display(&self.display, &self.provider);
    }
}

/// <summary>建立原生按鈕，鍵盤與輔助啟動沿用宿主的點擊訊號。</summary>
pub fn button(label: &str, variant: ComponentVariant, enabled: bool) -> Button {
    let b = Button::with_label(label);
    b.add_css_class(class(variant));
    b.set_sensitive(enabled);
    b
}

/// <summary>建立可持續跨發布使用的文字編輯器。</summary>
pub fn entry(text: &str, label: &gtk4::Label) -> Entry {
    let entry = Entry::new();
    entry.set_text(text);
    entry.add_css_class("bricks-field");
    label.set_mnemonic_widget(Some(&entry));
    entry
}

/// <summary>只使用封閉變體作為類別來源。</summary>
fn class(variant: ComponentVariant) -> &'static str {
    match variant {
        ComponentVariant::Primary => "bricks-primary",
        ComponentVariant::Secondary => "bricks-secondary",
        ComponentVariant::Soft => "bricks-soft",
        ComponentVariant::Quiet => "bricks-quiet",
        ComponentVariant::Danger => "bricks-danger",
    }
}

/// <summary>同一節點直接匹配標記與角色，不使用祖先選擇器，避免巢狀品牌外洩。</summary>
fn css(tag: &str, theme: &PublishedTheme, scope: Option<ScopeId>) -> String {
    let t = Gtk4Adapter::<1>::new().project_universal(theme, scope, StyleQuery::text_field());
    let s = t.surface;
    let f = t.field;
    let mut css = format!(
        ".{tag}.bricks-canvas {{ background-color: {}; }}
         .{tag}.bricks-label {{ color: {}; font-size: {}px; }}
         .{tag}.bricks-card {{ background-color: {}; border: {}px solid {}; border-radius: {}px; padding: {}px; }}
         .{tag}.bricks-field {{ background-color: {}; color: {}; border: 1px solid {}; min-height: {}px; }}
         .{tag}:focus-visible, .{tag}.bricks-field:focus-within {{ outline: 2px solid {}; outline-offset: 2px; }}\n",
        s.canvas_background,s.text,t.body_text.base.size_px,s.surface_background,
        s.border_width_px,s.border,s.radius_px,s.pad_px,f.background,f.foreground,f.border,f.min_height_px,t.control.active_fill);
    use bricks_tokens::SemanticTone;
    for (class, tone) in [
        ("bricks-count-empty", SemanticTone::Neutral),
        ("bricks-count", SemanticTone::Accent),
        ("bricks-stat-success", SemanticTone::Success),
        ("bricks-warning", SemanticTone::Warning),
    ] {
        let badge = t.badge(tone);
        let _ = writeln!(
            css,
            ".{tag}.{class} {{ background-color: {}; color: {}; padding: 4px 10px; border-radius: 10px; }}",
            badge.background, badge.foreground
        );
    }
    for (class, tone) in [
        ("bricks-progress", SemanticTone::Accent),
        ("bricks-full", SemanticTone::Success),
    ] {
        let bar = t.badge(tone);
        let _ = writeln!(
            css,
            ".{tag}.{class} > trough {{ background-color: {}; }} .{tag}.{class} > trough > progress {{ background-color: {}; }}",
            bar.background, bar.foreground
        );
    }
    for variant in [
        ComponentVariant::Primary,
        ComponentVariant::Secondary,
        ComponentVariant::Soft,
        ComponentVariant::Quiet,
        ComponentVariant::Danger,
    ] {
        for state in ["", ":hover", ":active", ":disabled"] {
            let b = theme.query_button(StyleQuery {
                scope,
                hovered: state == ":hover",
                pressed: state == ":active",
                disabled: state == ":disabled",
                ..StyleQuery::button(variant)
            });
            let border = b.border.unwrap_or(b.background);
            let _ = writeln!(
                css,
                ".{tag}.{}{state} {{ background-image: none; background-color: {}; color: {}; border: 1px solid {}; border-radius: {}px; min-height: {}px; }}",
                class(variant),
                b.background,
                b.foreground,
                border,
                b.radius_px,
                b.min_height_px
            );
        }
    }
    let _ = writeln!(
        css,
        ".{tag}.bricks-chip {{border-radius: 20px; padding: 2px 12px;}}"
    );
    css
}

/// <summary>預編輯只傳遞起迄狀態，正式文字由持有欄位的宿主讀取。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryEvent {
    Composing,
    Finished { edited: bool },
    Changed,
}

/// <summary>將兩條原生訊號綁定到同一掛載。釋放守衛即解除訂閱，避免殘留回呼。</summary>
pub struct EntryWatch {
    entry: glib::WeakRef<Entry>,
    editor: glib::WeakRef<gtk4::Text>,
    changed: Option<glib::SignalHandlerId>,
    preedit: Option<glib::SignalHandlerId>,
    composing: Rc<Cell<bool>>,
}

impl EntryWatch {
    /// <summary>從公開的可編輯代理取得組字訊號。合成中若收到正式值變更，延至組字結束一次交付。</summary>
    pub fn attach(
        entry: &Entry,
        handler: impl Fn(&Entry, EntryEvent) + 'static,
    ) -> Result<Self, BricksError> {
        let editor = entry
            .delegate()
            .and_then(|delegate| delegate.downcast::<gtk4::Text>().ok())
            .ok_or_else(|| BricksError::capability("gtk4.entry_delegate"))?;
        let composing = Rc::new(Cell::new(false));
        let dirty = Rc::new(Cell::new(false));
        let handler = Rc::new(handler);
        let changed = {
            let active = composing.clone();
            let dirty = dirty.clone();
            let handler = handler.clone();
            entry.connect_changed(move |field| {
                if active.get() {
                    dirty.set(true);
                } else {
                    handler(field, EntryEvent::Changed);
                }
            })
        };
        let active = composing.clone();
        let weak = entry.downgrade();
        let preedit = editor.connect_preedit_changed(move |_, value| {
            let entered = !value.is_empty();
            if active.replace(entered) == entered {
                return;
            }
            if let Some(field) = weak.upgrade() {
                let event = if entered {
                    EntryEvent::Composing
                } else {
                    EntryEvent::Finished {
                        edited: dirty.replace(false),
                    }
                };
                handler(&field, event);
            }
        });
        Ok(Self {
            entry: entry.downgrade(),
            editor: editor.downgrade(),
            changed: Some(changed),
            preedit: Some(preedit),
            composing,
        })
    }

    /// <summary>查詢原生欄位是否仍持有待確認的組字。</summary>
    pub fn is_composing(&self) -> bool {
        self.composing.get()
    }
}

impl Drop for EntryWatch {
    /// <summary>僅移除本次掛載的訂閱，不移除應用其餘監聽器。</summary>
    fn drop(&mut self) {
        if let (Some(entry), Some(handler)) = (self.entry.upgrade(), self.changed.take()) {
            entry.disconnect(handler);
        }
        if let (Some(editor), Some(handler)) = (self.editor.upgrade(), self.preedit.take()) {
            editor.disconnect(handler);
        }
    }
}

/// <summary>複合控制項的根節點與實際接收鍵盤焦點的控制項可能不同。</summary>
pub struct ChoiceWidget {
    pub root: Widget,
    pub input: Widget,
}

/// <summary>開關與文字建立可存取名稱，單選群組沿用原生方向鍵。初始化完成後才掛接使用者訊號。</summary>
pub fn choice(
    spec: bricks_components::ChoiceSpec<'_>,
    radio_anchor: Option<&gtk4::CheckButton>,
    changed: impl Fn(bricks_components::ChoiceChange) + 'static,
) -> ChoiceWidget {
    use bricks_components::{Checked, ChoiceKind};
    let event = spec.activate();
    if spec.kind == ChoiceKind::Switch {
        let widget = gtk4::Switch::new();
        widget.set_active(spec.checked());
        widget.set_sensitive(!spec.disabled);
        widget.set_valign(gtk4::Align::Center);
        widget.set_tooltip_text(Some(spec.label));
        let label = gtk4::Label::new(Some(spec.label));
        label.set_mnemonic_widget(Some(&widget));
        let line = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        line.append(&widget);
        line.append(&label);
        line.add_css_class("bricks-label");
        widget.connect_active_notify(move |input| {
            if let Some(change) = event
                && input.is_active() == change.desired
            {
                changed(change);
            }
        });
        return ChoiceWidget {
            root: line.upcast(),
            input: widget.upcast(),
        };
    }
    let check = gtk4::CheckButton::with_label(spec.label);
    check.add_css_class("bricks-label");
    if matches!(spec.kind, ChoiceKind::Radio { .. }) {
        check.set_group(radio_anchor);
    }
    check.set_sensitive(!spec.disabled);
    check.set_active(spec.checked());
    check.set_inconsistent(spec.state == Checked::Mixed);
    check.connect_toggled(move |input| {
        if let Some(change) = event
            && input.is_active() == change.desired
        {
            changed(change);
        }
    });
    let input: Widget = check.upcast();
    ChoiceWidget {
        root: input.clone(),
        input,
    }
}

/// <summary>原生標籤與進度條都標記為當前視窗的成員，保持主題替換和釋放的邊界。</summary>
pub fn record_summary(
    summary: bricks_components::RecordSummary,
    parts: &mut Vec<Widget>,
) -> gtk4::Box {
    let block = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    block.add_css_class("bricks-card");
    let line = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    let badge = gtk4::Label::new(Some(&summary.badge_text()));
    badge.add_css_class(if summary.badge.count == Some(0) {
        "bricks-count-empty"
    } else {
        "bricks-count"
    });
    let description = gtk4::Label::new(Some(&summary.page_text()));
    description.add_css_class("bricks-label");
    description.set_wrap(true);
    line.append(&badge);
    line.append(&description);
    block.append(&line);
    parts.push(badge.upcast());
    parts.push(description.upcast());
    if let Some(p) = summary.progress {
        let bar = gtk4::ProgressBar::new();
        bar.set_fraction(f64::from(p.percent) / 100.);
        bar.set_tooltip_text(Some(&summary.page_text()));
        bar.add_css_class(if p.percent == 100 {
            "bricks-full"
        } else {
            "bricks-progress"
        });
        block.append(&bar);
        parts.push(bar.upcast());
    }
    if let Some(empty) = summary.empty {
        for caption in [empty.title, empty.description] {
            let label = gtk4::Label::new(Some(caption));
            label.add_css_class("bricks-label");
            label.set_xalign(0.);
            label.set_wrap(true);
            block.append(&label);
            parts.push(label.upcast());
        }
    }
    parts.push(block.clone().upcast());
    block
}

/// <summary>用同一個主題安裝批次處理所有數值和標題，避免換色後還留著舊卡片。</summary>
pub fn filter_details(
    counts: bricks_components::RecordScope,
    expanded: bool,
    parts: &mut Vec<Widget>,
) -> gtk4::Box {
    use bricks_tokens::SemanticTone;
    let block = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    if expanded {
        let line = gtk4::FlowBox::new();
        line.set_selection_mode(gtk4::SelectionMode::None);
        line.set_min_children_per_line(1);
        line.set_max_children_per_line(3);
        line.set_column_spacing(8);
        line.set_row_spacing(8);
        line.set_homogeneous(true);
        for card in counts.cards() {
            let spec = card.spec();
            let item = gtk4::Label::new(Some(&format!(
                "{}\n{}\n{}",
                spec.label, spec.value, spec.trend
            )));
            item.set_xalign(0.);
            item.add_css_class(match spec.tone {
                SemanticTone::Success => "bricks-stat-success",
                SemanticTone::Accent => "bricks-count",
                _ => "bricks-count-empty",
            });
            line.insert(&item, -1);
            parts.push(item.upcast());
        }
        block.append(&line);
    }
    if let Some(warning) = counts.warning() {
        let label = gtk4::Label::new(Some(&format!(
            "{}\n{}",
            counts.warning_title(warning.title),
            warning.body
        )));
        label.set_xalign(0.);
        label.set_wrap(true);
        label.add_css_class("bricks-warning");
        block.append(&label);
        parts.push(label.upcast());
    }
    block
}
