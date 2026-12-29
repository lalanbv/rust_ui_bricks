//! 玻璃材質以背景、折射、底色、反光分層合成，最後才由原生控制項繪製內容。
mod backdrop;
mod optics;
use crate::{
    GlassStyle, View,
    skin::{Ink, Palette, mix},
    tokens::{SurfaceStyle, ThemeMode},
};
use backdrop::Backdrop;
use egui::{
    ColorImage, Context, Frame, Margin, Rect, Shape, Stroke, StrokeKind, Ui, UiBuilder,
    UiStackInfo, epaint::Shadow,
};
use std::{hash::Hash, sync::Arc};

const BACKDROP: &str = "rust-ui-bricks.glass.backdrop";

impl Palette {
    /// <summary>主頁、設定、紀錄和固定座標展廳共用背景。在玻璃模式才建立紋理，背景固定在捲動區下方。</summary>
    pub fn central_panel<R>(
        self,
        ctx: &Context,
        margin: impl Into<Margin>,
        draw: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let area = ctx.available_rect();
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(self.bg).inner_margin(margin))
            .show(ctx, |ui| {
                // 無論材質都保留同一層級，切換玻璃不會重設捲動位置或鍵盤焦點。
                let mut info = UiStackInfo::default();
                if self.cards.material == SurfaceStyle::Glass
                    && !self.uses_opaque_glass()
                    && area.is_positive()
                {
                    let source = Backdrop::built_in(ctx, area, self.mode == ThemeMode::Dark, false);
                    ui.painter().add(source.shape(0));
                    // 標記只在這個原生面板的子樹內有效，次視窗、彈層和其他面板不會誤用背景。
                    info = info.with_tag_value(BACKDROP, source);
                }
                ui.scope_builder(UiBuilder::new().ui_stack_info(info), draw)
                    .inner
            })
            .inner
    }

    /// <summary>高對比與系統的降低透明度要求優先，不變更應用保存的樣式。</summary>
    pub fn uses_opaque_glass(self) -> bool {
        #[cfg(feature = "settings")]
        if self
            .published
            .is_some_and(|p| p.environment.forced_colors || p.environment.high_contrast)
        {
            return true;
        }
        #[cfg(target_os = "macos")]
        {
            let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
            if workspace.accessibilityDisplayShouldReduceTransparency()
                || workspace.accessibilityDisplayShouldIncreaseContrast()
            {
                return true;
            }
        }
        self.glass.reduce_transparency
    }

    /// <summary>自動排版卡片與固定座標卡片使用同一組光學參數。純色宿主仍可透出底色與顯示反光。</summary>
    pub(crate) fn glass_shape(self, ui: &Ui, rect: Rect, zoom: f32, radius: u8) -> Shape {
        let source = ui
            .stack()
            .iter()
            .find_map(|node| node.tags().get_downcast::<Backdrop>(BACKDROP));
        self.composite(ui, rect, zoom, radius, source)
    }

    /// <summary>只替換背景圖層。中心保留未偏移的背景、品牌染色和固定的前景對比。</summary>
    fn composite(
        self,
        ui: &Ui,
        rect: Rect,
        zoom: f32,
        radius: u8,
        source: Option<&Backdrop>,
    ) -> Shape {
        if !rect.is_positive() || !rect.is_finite() || !zoom.is_finite() || zoom <= 0. {
            return Shape::Noop;
        }
        let style = self.glass.normalized();
        let r = f32::from(radius).min(rect.size().min_elem() * 0.5);
        let solid = self.uses_opaque_glass();
        let mut layers = Vec::with_capacity(6);
        if !solid {
            let shadow = Shadow {
                offset: [0, (5. * zoom) as i8],
                blur: (18. * zoom) as u8,
                spread: 0,
                color: Ink::from_black_alpha(if self.mode == ThemeMode::Dark { 48 } else { 27 }),
            };
            layers.push(shadow.as_shape(rect, radius).into());
            if let Some(source) = source
                && style.opacity < 100
                && ui.is_rect_visible(rect)
            {
                let blurred = source.blurred(ui.ctx(), style.blur);
                layers.push(optics::lens(source, &blurred, rect, r, zoom, style));
            }
        }
        let tint = mix(self.paper, self.blue, f32::from(style.tint) * 0.003);
        let fill = if solid {
            self.paper
        } else {
            tint.gamma_multiply(f32::from(style.opacity) / 100.)
        };
        layers.push(Shape::rect_filled(rect, radius, fill));
        let edge = if solid {
            self.edge
        } else {
            self.text.gamma_multiply(0.18)
        };
        layers.push(Shape::rect_stroke(
            rect,
            radius,
            Stroke::new(zoom, edge),
            StrokeKind::Inside,
        ));
        if !solid && style.highlight > 0 && ui.is_rect_visible(rect) {
            let pointer =
                if ui.is_enabled() && ui.style().animation_time > 0. && !self.reduced_motion() {
                    ui.input(|input| input.pointer.hover_pos())
                        .filter(|p| rect.contains(*p) && ui.clip_rect().contains(*p))
                } else {
                    None
                };
            layers.push(optics::reflection(rect, r, zoom, style.highlight, pointer));
        }
        Shape::Vec(layers)
    }
}

impl View<'_> {
    /// <summary>將任意原生內容放在圖片上的玻璃面板。傳入可跨幀重用的圖片，省略或圖片無效時使用內建色帶。</summary>
    pub fn glass_panel<R>(
        &mut self,
        id: impl Hash,
        style: GlassStyle,
        image: Option<Arc<ColorImage>>,
        content: impl FnOnce(&mut View<'_>) -> R,
    ) -> R {
        let t = self.t.with_glass(style);
        let theme = &mut *self.theme;
        self.ui
            .push_id(id, |ui| {
                let w = ui.available_width();
                let x = (w * 0.10).clamp(10., 96.) as i8;
                let y = (w * 0.09).clamp(22., 48.) as i8;
                let bg = ui.painter().add(Shape::Noop);
                let glass = ui.painter().add(Shape::Noop);
                // 預留兩個繪製位置，最後按子元件量得的高度回填。回呼只執行一次。
                let panel = Frame::NONE
                    .inner_margin(Margin::symmetric(x, y))
                    .show(ui, |ui| {
                        Frame::NONE.inner_margin(t.cards.inset()).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            content(&mut View { ui, theme, t })
                        })
                    });
                let rect = panel.response.rect;
                if rect.is_positive() && ui.is_rect_visible(rect) {
                    let source = image
                        .and_then(|image| Backdrop::custom(ui.ctx(), rect, image))
                        .unwrap_or_else(|| {
                            Backdrop::built_in(ui.ctx(), rect, t.mode == ThemeMode::Dark, true)
                        });
                    let radius = t.cards.corner_radius();
                    ui.painter().set(bg, source.shape(radius));
                    ui.painter().set(
                        glass,
                        t.composite(ui, panel.inner.response.rect, 1., radius, Some(&source)),
                    );
                }
                panel.inner.inner
            })
            .inner
    }

    /// <summary>即時調節呼叫端持有的玻璃值。套用預設不會解除減少透明度，回傳是否有實際變更。</summary>
    pub fn glass_editor(&mut self, style: &mut GlassStyle) -> bool {
        let initial = *style;
        *style = style.normalized();
        let presets = [GlassStyle::REGULAR, GlassStyle::CLEAR, GlassStyle::FROSTED];
        let mut current = presets
            .iter()
            .position(|preset| {
                GlassStyle {
                    reduce_transparency: style.reduce_transparency,
                    ..*preset
                } == *style
            })
            .unwrap_or(presets.len());
        if self.segments(&["標準玻璃", "清透玻璃", "霧面玻璃"], &mut current) {
            *style = GlassStyle {
                reduce_transparency: style.reduce_transparency,
                ..presets[current]
            };
        }
        self.switch("減少透明度", &mut style.reduce_transparency);
        if style.reduce_transparency {
            self.note("已改用不透明底色，保留目前的玻璃參數。");
        } else {
            if self.t.with_glass(*style).uses_opaque_glass() {
                self.note("系統或主題已要求不透明底色。仍可編輯並保留玻璃參數。");
            }
            let mut fields = [
                ("不透明度", &mut style.opacity),
                ("背景模糊", &mut style.blur),
                ("邊緣折射", &mut style.refraction),
                ("品牌染色", &mut style.tint),
                ("高光強度", &mut style.highlight),
            ];
            self.weighted_grid("glass-sliders", &[1; 5], 116, |i, ui| {
                let (label, field) = &mut fields[i];
                let mut value = i32::from(**field);
                if ui.slider(label, &mut value, 0..=100, 1) {
                    **field = value as u8;
                }
            });
        }
        if *style != initial {
            self.ui.ctx().request_repaint();
        }
        *style != initial
    }
}
