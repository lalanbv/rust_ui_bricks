//! 與展廳共用設定頁快照，原生編輯器、單選和快捷鍵由本視窗持有。
use super::*;
use bricks_workbench::{Control, Group, SettingsPage};
use iced::{
    Alignment, Background, Border, Font,
    widget::{Row, column, responsive},
};

/// <summary>依視窗實際可用寬度重排，捲動區只包含卡片。儲存及還原永遠留在頁首。</summary>
pub(super) fn view(state: &View) -> Element<'_, Input> {
    responsive(move |size| {
        let style = BricksStyle::new(&state.adapter, state.app.theme(), None);
        let page = state.app.settings_page();
        let view = Settings { state, style };
        view.content(page, size.width)
    })
    .into()
}

struct Settings<'a> {
    state: &'a View,
    style: BricksStyle<'a>,
}

const BOLD: Font = Font {
    weight: iced::font::Weight::Semibold,
    ..Font::DEFAULT
};

impl<'a> Settings<'a> {
    /// <summary>原生按鈕攜帶掛載對應的動作或單選意圖。色票只標示品牌，停用時不安裝點擊。</summary>
    fn tile(&self, c: &Control) -> Element<'static, Input> {
        let model = &self.state.app;
        let focus = self.state.focus == Some(c.key);
        let look = self.style.button(c.spec(), focus);
        let draft = &model.settings.draft;
        let palette = bricks_tokens::SemanticPalette::preset(draft.brand, draft.mode);
        let selected = c.selected_in(draft);
        let label = text(c.label.clone()).size(13).font(BOLD);
        let inner: Element<'static, Input> = if let Some(ink) = c.swatch(model.settings.draft.mode)
        {
            let dot = container(iced::widget::space())
                .width(12)
                .height(12)
                .style(move |_| container::Style {
                    background: Some(Background::Color(color(ink))),
                    border: Border {
                        radius: 6.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });
            row![dot, label]
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
        } else {
            label.width(Fill).center().into()
        };
        let event = if c.choice(model).is_some() {
            // 已選的單選項仍可持有焦點。相同值沒有新意圖，不應畫成停用。
            c.enabled.then(|| Input::Choose(c.intent(model)))
        } else {
            c.enabled.then_some(Input::Press(c.action))
        };
        let enabled = c.enabled;
        let primary = c.action == Action::Save;
        let edge = self.style.tokens.surface.border;
        button(inner)
            .width(Fill)
            .padding([9, 8])
            .style(move |theme, status| {
                let mut face = look(theme, status);
                if selected && enabled {
                    face.background = Some(Background::Color(color(palette.chosen)));
                    face.text_color = color(palette.marked);
                    face.border.color = color(palette.accent);
                    face.border.width = if focus { 2. } else { 1. };
                } else if enabled && !focus && !primary && status == button::Status::Active {
                    face.border.color = color(edge);
                }
                face.border.radius = 12.into();
                face
            })
            .on_press_maybe(event)
            .into()
    }

    /// <summary>末行保留空格與上行對齊。每個選項由實際文字決定高度，長站名可以換行。</summary>
    fn tiles(&self, group: &Group, columns: usize) -> Column<'static, Input> {
        let mut grid = Column::new().spacing(7);
        for chunk in group.controls.chunks(columns) {
            let mut line = Row::new().spacing(7);
            for c in chunk {
                line = line.push(self.tile(c));
            }
            for _ in chunk.len()..columns {
                line = line.push(iced::widget::space().width(Fill));
            }
            grid = grid.push(line);
        }
        grid
    }

    /// <summary>工具列依寬度折行，窄窗省略快捷鍵文字，保留完整的操作名稱。</summary>
    fn header(&self, actions: &Group, width: f32) -> Element<'static, Input> {
        let s = self.style.tokens.surface;
        let title = row![
            text(self.state.app.title()).size(19).font(BOLD),
            text(actions.title.clone()).size(12).color(color(s.subtext))
        ]
        .align_y(Alignment::Center)
        .spacing(10)
        .width(Fill);
        let label = if width < 410. {
            "快速命令".into()
        } else {
            Palette::launcher()
        };
        let launch = button(text(label).size(13).font(BOLD).center().width(Fill))
            .style(move |_, status| button::Style {
                background: Some(Background::Color(color(
                    if status == button::Status::Active {
                        s.canvas_background
                    } else {
                        s.surface_background
                    },
                ))),
                text_color: color(s.text),
                border: Border {
                    color: color(s.border),
                    width: 1.,
                    radius: 12.into(),
                },
                ..Default::default()
            })
            .padding([9, 6])
            .width(if width < 410. { 80 } else { 124 })
            .on_press(Input::Palette(PaletteInput::Open));
        let mut bar = row![launch].align_y(Alignment::Center).spacing(8);
        for control in &actions.controls {
            bar = bar.push(container(self.tile(control)).width(if width < 410. { 80 } else { 94 }));
        }
        let line: Element<'static, Input> = if width < 610. {
            column![title, bar.wrap()].spacing(8).into()
        } else {
            row![title, bar].align_y(Alignment::Center).into()
        };
        container(line)
            .width(Fill)
            .padding([12, 16])
            .style(move |_| container::Style {
                background: Some(Background::Color(color(s.surface_background))),
                ..Default::default()
            })
            .into()
    }

    /// <summary>外層卡片採固定留白，預覽使用草稿發布的圓角、邊線和間距。</summary>
    fn card(&self, body: Column<'a, Input>) -> Element<'a, Input> {
        let mut card = self.style.card();
        card.border.radius = 18.into();
        card.border.width = 1.;
        container(body.spacing(10))
            .width(Fill)
            .padding(16)
            .style(move |_| card)
            .into()
    }

    /// <summary>兩個編輯器沿用原生識別，搜尋與確認分離。更改選項不會重建草稿。</summary>
    fn content(&self, page: SettingsPage, width: f32) -> Element<'a, Input> {
        let model = &self.state.app;
        let s = self.style.tokens.surface;
        let caption = |name: &str| text(name.to_owned()).size(13).color(color(s.subtext));
        let header = self.header(&page.actions, width);
        let name = text_input("輸入工作區名稱", model.text())
            .id("main-field")
            .on_input(Input::Edit)
            .size(14)
            .padding(11)
            .style(self.style.field(model.error));
        let search = text_input(SettingsPage::HINT, model.station_query())
            .id("station-field")
            .on_input(Input::Station)
            .on_submit(Input::ConfirmStation)
            .size(14)
            .padding(11)
            .style(self.style.field(false));
        let workspace = self.card(column![
            text(SettingsPage::WORKSPACE).size(16).font(BOLD),
            caption(model.field_label()),
            name,
            caption(SettingsPage::SEARCH),
            search,
            caption(&page.stations.title),
            self.tiles(&page.stations, 1)
        ]);
        let geometry = self.card(column![
            text(SettingsPage::GEOMETRY).size(16).font(BOLD),
            caption(&page.radius.title),
            self.tiles(&page.radius, 3),
            caption(&page.spacing.title),
            self.tiles(&page.spacing, 3)
        ]);
        let mut heading = row![
            text(page.brands.title.clone())
                .size(16)
                .font(BOLD)
                .width(Fill)
        ]
        .align_y(Alignment::Center);
        if let Some(spec) = page.mode.choice(model) {
            heading = heading.push(bricks_iced::choice(
                spec,
                self.state.focus == Some(page.mode.key),
                Input::Choose(page.mode.intent(model)),
            ));
        }
        let columns = SettingsPage::columns(width);
        let inset = if width < 500. { 12 } else { 20 };
        let inner = width - 2. * f32::from(inset);
        let available = columns.map_or(inner, |(_, right)| right) - 32.;
        let brands = self.card(column![
            heading,
            self.tiles(
                &page.brands,
                ((available + 7.) / 105.).clamp(1., 4.) as usize
            )
        ]);
        let preview = self.style.card();
        let draft = &model.settings.draft;
        let palette = bricks_tokens::SemanticPalette::preset(draft.brand, draft.mode);
        let badge = container(text("Aa 文字").size(12).font(BOLD))
            .padding([3, 8])
            .style(move |_| container::Style {
                background: Some(Background::Color(color(palette.accent))),
                text_color: Some(color(palette.on_accent)),
                border: iced::border::rounded(s.radius_px.min(11) as f32),
                ..Default::default()
            });
        let sample = container(
            row![
                caption("預覽"),
                text(page.preview).size(13).font(BOLD).width(Fill),
                badge
            ]
            .align_y(Alignment::Center)
            .spacing(8),
        )
        .width(Fill)
        .padding(s.pad_px)
        .style(move |_| preview);
        let material = self.card(column![
            text(page.materials.title.clone()).size(16).font(BOLD),
            self.tiles(
                &page.materials,
                ((available + 7.) / 82.).clamp(1., 4.) as usize
            ),
            sample
        ]);
        // 固定樹的層級與順序。只改欄寬、交給同一排折行，避免跨越分欄寬度時卸載文字編輯器。
        let (left, right) = columns.unwrap_or((inner, inner));
        let first = column![workspace, geometry].spacing(14).width(left);
        let second = column![brands, material].spacing(14).width(right);
        let grid = row![first, second].spacing(16).width(Fill).wrap();
        // 提示出現或收起時保留其位置，正在修改超長名稱的使用者可以直接繼續輸入。
        let mut feedback = Column::new().width(Fill);
        if !model.notice.is_empty() {
            feedback = feedback
                .push(text(&model.notice).size(14))
                .padding(iced::Padding::default().bottom(12));
        }
        let body = column![feedback, grid].padding(inset).width(Fill);
        container(column![header, scrollable(body).height(Fill)])
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(color(s.canvas_background))),
                text_color: Some(color(s.text)),
                ..Default::default()
            })
            .into()
    }
}
