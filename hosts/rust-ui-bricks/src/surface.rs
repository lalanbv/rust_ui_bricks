//! 同一個材質描述可用於自動排版、固定座標卡片和設定預覽。所有尺寸皆為邏輯點。
use crate::Theme;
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
    /// <summary>保持展廳的背景與層次，只覆寫會跟隨應用品牌的語義色。</summary>
    pub fn brand(brand: BrandPreset, mode: ThemeMode) -> Self {
        let mut t = match (mode, brand) {
            (ThemeMode::Dark, _) => Theme::Midnight,
            (_, BrandPreset::Nordic) => Theme::Nordic,
            (_, BrandPreset::Plum) => Theme::Plum,
            _ => Theme::Frost,
        }
        .palette();
        let p = SemanticPalette::preset(brand, mode);
        t.blue = color(p.accent);
        t.on = color(p.on_accent);
        t.chosen = mix(
            t.paper,
            t.blue,
            if mode == ThemeMode::Dark { 0.21 } else { 0.11 },
        );
        t.marked = color(p.marked);
        t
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
    pub(crate) fn card_shape(self, rect: Rect, zoom: f32) -> Shape {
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
            Glass => {
                shadow(0, 4, 12, self.blue.gamma_multiply(0.12));
                fill = mix(self.paper, self.blue, 0.05).gamma_multiply(0.86);
                line = mix(self.paper, self.blue, 0.31);
            }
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
                shadow(0, 10, 26, Ink::from_rgba_unmultiplied(17, 24, 39, 11));
                shadow(0, 2, 4, Ink::from_rgba_unmultiplied(17, 24, 39, 7));
                line = mix(self.line, self.paper, 0.25);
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
            if matches!(material, Glass | Cel | Hud) && rect.width() > 2. * r + 12. * zoom {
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
