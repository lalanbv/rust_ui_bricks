//! 同一個材質描述可用於自動排版、固定座標卡片和設定預覽。所有尺寸皆為邏輯點。
use crate::skin::{Ink, Palette, hex, mix};
use bricks_egui::color;
use bricks_tokens::{BrandPreset, SemanticPalette, ThemeMode};
use bricks_tokens::{Density, RadiusScale, RadiusTokens, SpacingTokens, SurfaceStyle};
use egui::{Rect, Shape, Stroke, StrokeKind, Vec2, epaint::Shadow, pos2, vec2};

/// <summary>元件外觀只含可複製的選項。切換時不修改已掛載的元件身分。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardStyle {
    pub material: SurfaceStyle,
    pub radius: RadiusScale,
    pub density: Density,
}

impl Default for CardStyle {
    /// <summary>未指定工作區時保留展廳的 20 點圓角與 16 點欄距。</summary>
    fn default() -> Self {
        Self {
            material: SurfaceStyle::Bento,
            radius: RadiusScale::Soft,
            density: Density::Normal,
        }
    }
}
impl CardStyle {
    /// <summary>使用與核心表面解析器相同的材質限制。</summary>
    pub const fn corner_radius(self) -> u8 {
        self.material
            .card_radius(RadiusTokens::for_scale(self.radius)) as u8
    }
    /// <summary>讓原生表單和圖示按鈕跟隨圓角，保留小型控制項的尺寸上限。</summary>
    pub const fn control_radius(self, max: u8) -> u8 {
        let radius = match self.material {
            SurfaceStyle::Pixel | SurfaceStyle::Comic => self.corner_radius(),
            _ => RadiusTokens::for_scale(self.radius).md as u8,
        };
        if radius < max { radius } else { max }
    }
    /// <summary>參考版的垂直間距比欄距小四點，兩者同時跟隨密度。</summary>
    pub fn spacing(self) -> Vec2 {
        let gap = f32::from(SpacingTokens::for_density(self.density).gap);
        vec2(gap, gap - 4.)
    }
    /// <summary>保留展廳內容相對邊界的 19 點預設距離，按密度同步增減。</summary>
    pub fn inset(self) -> i8 {
        SpacingTokens::for_density(self.density).pad as i8 - 5
    }
}

impl Palette {
    /// <summary>由品牌及明暗模式一次解析整套語義色，涵蓋畫布、表面、文字、選取與狀態。</summary>
    pub fn brand(brand: BrandPreset, mode: ThemeMode) -> Self {
        let p = SemanticPalette::preset(brand, mode);
        Self::from_semantic(brand, mode, &p)
    }

    /// <summary>同一份語義色盤投影供預設外觀和主題檔共用。</summary>
    fn from_semantic(brand: BrandPreset, mode: ThemeMode, p: &SemanticPalette) -> Self {
        Self {
            brand,
            mode,
            #[cfg(feature = "settings")]
            published: None,
            cards: CardStyle::default(),
            glass: Default::default(),
            bg: color(p.paper),
            paper: color(p.surface),
            text: color(p.text),
            dim: color(p.sub),
            line: color(p.line),
            border: color(p.line_strong),
            edge: color(p.edge),
            faint: color(p.surface_subtle),
            neutral: color(p.neutral),
            sold: color(p.neutral_strong),
            blue: color(p.accent),
            chosen: color(p.chosen),
            marked: color(p.marked),
            danger: color(p.danger),
            ok: color(p.ok),
            on: color(p.on_accent),
        }
    }

    /// <summary>在發布或作用域變更時建立一次，可直接交給 show_styled 和 View::styled。失效作用域不會退回根配色。</summary>
    #[cfg(feature = "settings")]
    pub fn published(
        theme: &crate::theme::PublishedTheme,
        id: Option<bricks_tokens::ScopeId>,
    ) -> Result<Self, bricks_tokens::BricksError> {
        use crate::theme::{ComponentVariant, StyleQuery};
        use bricks_tokens::BricksError;
        let scope = match id {
            None => &theme.snapshot.root,
            Some(id) => theme
                .snapshot
                .try_scope(id)
                .ok_or_else(|| BricksError::stale("theme.unknown_scope"))?,
        };
        let env = theme.appearance;
        let p = scope.palette(env.mode);
        let mut t = Self::from_semantic(scope.brand, env.mode, p);
        t.cards = CardStyle {
            material: if env.forced_colors {
                SurfaceStyle::Clean
            } else {
                scope.surface
            },
            radius: RadiusScale::ALL
                .into_iter()
                .find(|&s| RadiusTokens::for_scale(s) == scope.radius)
                .ok_or_else(|| BricksError::capability("theme.radius"))?,
            density: Density::ALL
                .into_iter()
                .find(|&s| SpacingTokens::for_density(s) == scope.spacing)
                .ok_or_else(|| BricksError::capability("theme.density"))?,
        };
        let styles = scope.styles(env);
        let buttons = [ComponentVariant::Primary, ComponentVariant::Secondary].map(|variant| {
            std::array::from_fn(|i| {
                let mut q = StyleQuery::button(variant);
                q.hovered = i & 1 != 0;
                q.pressed = i & 2 != 0;
                q.disabled = i == 4;
                let b = styles.button(q);
                (
                    color(b.background),
                    color(b.foreground),
                    b.border.map_or(crate::skin::CLEAR, color),
                )
            })
        });
        let mut focus = StyleQuery::button(ComponentVariant::Primary);
        focus.focus_visible = true;
        t.published = Some(crate::skin::PublishedColors {
            environment: env,
            buttons,
            hover: p.accent_hover,
            press: p.accent_press,
            focus: styles.button(focus).focus_ring.map_or(t.blue, color),
        });
        Ok(t)
    }

    /// <summary>將局部覆寫同步回表單適配器，未覆寫的懸停、按下及提示色一律沿用本品牌。</summary>
    pub fn semantic(self) -> SemanticPalette {
        let rgb = |c: Ink| bricks_tokens::Color::rgb(c.r(), c.g(), c.b());
        let base = SemanticPalette::preset(self.brand, self.mode);
        SemanticPalette {
            #[cfg(feature = "settings")]
            accent_hover: self.published.map_or(base.accent_hover, |p| p.hover),
            #[cfg(feature = "settings")]
            accent_press: self.published.map_or(base.accent_press, |p| p.press),
            paper: rgb(self.bg),
            surface: rgb(self.paper),
            surface_subtle: rgb(self.faint),
            line: rgb(self.line),
            line_strong: rgb(self.border),
            text: rgb(self.text),
            sub: rgb(self.dim),
            edge: rgb(self.edge),
            neutral: rgb(self.neutral),
            neutral_strong: rgb(self.sold),
            accent: rgb(self.blue),
            on_accent: rgb(self.on),
            chosen: rgb(self.chosen),
            marked: rgb(self.marked),
            danger: rgb(self.danger),
            ok: rgb(self.ok),
            ..base
        }
    }

    /// <summary>產生只含外觀選項的 Rust 表達式，不攜帶工作區名稱、路徑或表單內容。</summary>
    pub fn preset_code(self) -> String {
        let mut code = format!(
            "Palette::brand(BrandPreset::{:?}, ThemeMode::{:?})\n        .with_surface(SurfaceStyle::{:?}, RadiusScale::{:?}, Density::{:?})",
            self.brand, self.mode, self.cards.material, self.cards.radius, self.cards.density
        );
        if self.cards.material == SurfaceStyle::Glass {
            code.push_str(&format!(
                "\n        .with_glass({:?})",
                self.glass.normalized()
            ));
        }
        code
    }

    /// <summary>啟用玻璃並保留目前品牌、明暗、圓角與密度。局部樣式可直接交給 View::styled。</summary>
    pub fn with_glass(mut self, style: crate::GlassStyle) -> Self {
        self.cards.material = SurfaceStyle::Glass;
        self.glass = style.normalized();
        self
    }

    /// <summary>在任何預設色盤上指定材質和間距。不依賴設定檔或工作台。</summary>
    pub fn with_surface(
        mut self,
        material: SurfaceStyle,
        radius: RadiusScale,
        density: Density,
    ) -> Self {
        self.cards = CardStyle {
            material,
            radius,
            density,
        };
        self
    }

    /// <summary>用同一個繪製函式處理已知大小和事後量測的卡片。裝飾不參與命中測試。</summary>
    pub(crate) fn card_shape(self, ui: &egui::Ui, rect: Rect, zoom: f32) -> Shape {
        use SurfaceStyle::*;
        let material = self.cards.material;
        let radius = (f32::from(self.cards.corner_radius()) * zoom).round() as u8;
        let mut shapes = Vec::with_capacity(5);
        let mut shadow = |x, y, blur, color| {
            shapes.push(
                Shadow {
                    offset: [x, y],
                    blur,
                    spread: 0,
                    color,
                }
                .as_shape(rect, radius)
                .into(),
            );
        };
        let mut fill = self.paper;
        let mut line = self.line;
        let mut width = 1.;
        let gold = if self.paper.g() < 128 {
            hex(0xe1b969)
        } else {
            hex(0xac7b2d)
        };
        match material {
            Clean => {}
            Elevated => {
                shadow(0, 6, 16, Ink::from_black_alpha(33));
                shadow(0, 1, 4, Ink::from_black_alpha(19));
            }
            Flat => {
                line = self.paper;
            }
            Glass => return self.glass_shape(ui, rect, zoom, radius),
            Outlined => {
                line = self.edge;
            }
            Neon => {
                shadow(0, 0, 14, self.blue.gamma_multiply(0.38));
                line = self.blue;
                fill = mix(self.paper, self.blue, 0.04);
            }
            Cel => {
                shadow(0, 4, 0, mix(self.paper, self.blue, 0.48));
                line = self.blue;
                width = 1.5;
            }
            Comic => {
                shadow(4, 4, 0, self.text);
                line = self.text;
                width = 2.;
            }
            Pixel => {
                shadow(3, 3, 0, self.edge);
                line = self.border;
                width = 2.;
            }
            Hud => {
                line = mix(self.blue, self.border, 0.45);
                fill = mix(self.paper, self.blue, 0.045);
            }
            Gilded => {
                shadow(0, 3, 12, gold.gamma_multiply(0.18));
                line = gold;
            }
            Bento => {
                // 深底用較清楚的邊界和短陰影，淺底以柔和的環境陰影和接觸陰影區分相鄰卡片。
                if self.mode == ThemeMode::Dark {
                    shadow(0, 5, 14, Ink::from_black_alpha(46));
                    shadow(0, 1, 3, Ink::from_black_alpha(34));
                    line = mix(self.line, self.border, 0.55);
                } else {
                    shadow(0, 6, 18, Ink::from_rgba_unmultiplied(24, 43, 74, 14));
                    shadow(0, 1, 3, Ink::from_rgba_unmultiplied(24, 43, 74, 9));
                    line = mix(self.line, self.border, 0.18);
                }
            }
        }
        // 在封閉輪廓內側畫邊緣，同一張卡改變描邊厚度也不會把相鄰欄位推開。
        let edge = Stroke::new(width * zoom, line);
        let r = f32::from(radius).min(rect.width().min(rect.height()) * 0.5);
        if material == Hud {
            let l = rect.left();
            let t = rect.top();
            let b = rect.bottom();
            let x = rect.right();
            shapes.push(Shape::convex_polygon(
                vec![
                    pos2(l + r, t),
                    pos2(x, t),
                    pos2(x, b - r),
                    pos2(x - r, b),
                    pos2(l, b),
                    pos2(l, t + r),
                ],
                fill,
                edge,
            ));
        } else {
            shapes.push(Shape::rect_filled(rect, radius, fill));
            shapes.push(Shape::rect_stroke(rect, radius, edge, StrokeKind::Inside));
        }
        // 短卡和狹窄視窗仍保留完整內容，不讓裝飾線穿越卡片。
        if rect.width().min(rect.height()) > 12. * zoom {
            if material == Gilded {
                shapes.push(Shape::rect_stroke(
                    rect.shrink(4. * zoom),
                    (r - 4. * zoom).max(0.),
                    Stroke::new(zoom, gold.gamma_multiply(0.46)),
                    StrokeKind::Inside,
                ));
            }
            if matches!(material, Cel | Hud) && rect.width() > 2. * r + 12. * zoom {
                let x = rect.left() + r + 3. * zoom;
                let y = rect.top() + 3. * zoom;
                let end = (rect.right() - r - 3. * zoom)
                    .min(x + if material == Hud { 36. } else { 96. } * zoom);
                let ink = if material == Hud {
                    self.blue
                } else {
                    mix(self.paper, self.blue, 0.24)
                };
                shapes.push(Shape::line_segment(
                    [pos2(x, y), pos2(end, y)],
                    Stroke::new(1.5 * zoom, ink),
                ));
            }
        }
        Shape::Vec(shapes)
    }
}
