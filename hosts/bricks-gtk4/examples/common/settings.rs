//! 設定頁只有命令區隨草稿重建。編輯器、輸入法和頁首保持原生掛載。
use super::*;
use bricks_workbench::{Group, SettingsPage};

pub(super) struct Settings {
    actions: Container,
    stations: Container,
    geometry: Container,
    appearance: Container,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Area {
    Records,
    Actions,
    Stations,
    Geometry,
    Brands,
    Materials,
}

impl Settings {
    /// <summary>頁首固定在捲動區外，兩欄交給原生流式容器依可用寬度折行。兩個輸入框只建立一次。</summary>
    pub(super) fn mount(
        header: &Container,
        inner: &Container,
        caption: &Label,
        field: &Entry,
        parts: &mut Vec<Widget>,
    ) -> (Self, Entry) {
        let actions = Container::new(Orientation::Horizontal, 8);
        header.append(&actions);
        let columns = gtk4::FlowBox::builder()
            .min_children_per_line(1)
            .max_children_per_line(2)
            .row_spacing(12)
            .column_spacing(12)
            .homogeneous(true)
            .selection_mode(gtk4::SelectionMode::None)
            .build();
        let left = Container::new(Orientation::Vertical, 12);
        let appearance = Container::new(Orientation::Vertical, 12);
        for column in [&left, &appearance] {
            column.set_width_request(268);
            column.set_valign(gtk4::Align::Start);
            columns.insert(column, -1);
        }
        let workspace = Container::new(Orientation::Vertical, 8);
        let geometry = Container::new(Orientation::Vertical, 8);
        let stations = Container::new(Orientation::Vertical, 8);
        let name = label(SettingsPage::WORKSPACE);
        name.add_css_class("title-3");
        let search = label(SettingsPage::SEARCH);
        let station = entry("", &search);
        station.set_placeholder_text(Some(SettingsPage::HINT));
        workspace.append(&name);
        workspace.append(caption);
        workspace.append(field);
        workspace.append(&search);
        workspace.append(&station);
        workspace.append(&stations);
        for card in [&workspace, &geometry] {
            card.add_css_class("bricks-card");
            left.append(card);
            parts.push(card.clone().upcast());
        }
        parts.extend([name.upcast(), search.upcast(), station.clone().upcast()]);
        inner.append(&columns);
        (
            Self {
                actions,
                stations,
                geometry,
                appearance,
            },
            station,
        )
    }

    /// <summary>重繪只卸下本輪的動態內容。保留兩個單選群組各自的原生錨點。</summary>
    pub(super) fn update(
        &self,
        mut page: SettingsPage,
        parts: &mut Vec<Widget>,
    ) -> [(Group, &Container, Area); 6] {
        for slot in [
            &self.actions,
            &self.stations,
            &self.geometry,
            &self.appearance,
        ] {
            while let Some(child) = slot.first_child() {
                slot.remove(&child);
            }
        }
        let title = label(SettingsPage::GEOMETRY);
        title.add_css_class("title-3");
        self.geometry.append(&title);
        parts.push(title.upcast());
        page.brands.controls.insert(0, page.mode);
        [
            (page.actions, &self.actions, Area::Actions),
            (page.stations, &self.stations, Area::Stations),
            (page.radius, &self.geometry, Area::Geometry),
            (page.spacing, &self.geometry, Area::Geometry),
            (page.brands, &self.appearance, Area::Brands),
            (page.materials, &self.appearance, Area::Materials),
        ]
    }
}

/// <summary>色票以原生繪圖區繪製，保留按鈕名稱供輔助技術和焦點導覽使用。</summary>
pub(super) fn swatch(button: &gtk4::Button, name: &str, ink: bricks_tokens::Color) {
    let dot = gtk4::DrawingArea::builder()
        .content_width(12)
        .content_height(12)
        .build();
    dot.set_draw_func(move |_, ctx, width, height| {
        ctx.set_source_rgb(
            f64::from(ink.r) / 255.,
            f64::from(ink.g) / 255.,
            f64::from(ink.b) / 255.,
        );
        ctx.arc(
            f64::from(width) / 2.,
            f64::from(height) / 2.,
            5.,
            0.,
            std::f64::consts::TAU,
        );
        let _ = ctx.fill();
    });
    let line = Container::new(Orientation::Horizontal, 6);
    line.append(&dot);
    let caption = Label::new(Some(name));
    caption.set_mnemonic_widget(Some(button));
    line.append(&caption);
    button.set_child(Some(&line));
}
