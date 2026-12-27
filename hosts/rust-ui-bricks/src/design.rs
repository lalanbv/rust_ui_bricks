//! 共用配色、圖片和可固定區塊。資源由宿主持有，不從檔名或網路隱式載入。
use crate::{
    Cover, OptionTile, View,
    components::ImageFrameSpec,
    skin::*,
    tokens::{
        BackgroundSpec, Color, ContrastThreshold, ImageAnchor, ImageFit, PatternKind,
        auto_foreground,
    },
};
use egui::{Pos2, Rect, Sense, TextureHandle, TextureOptions, pos2, vec2};
use std::hash::Hash;

/// <summary>色彩權杖使用非預乘通道，繪製前僅轉換一次。</summary>
fn ink(c: Color) -> Ink {
    Ink::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// <summary>依焦點裁切正規化紋理座標。原始比例由實際圖檔提供，避免把直式照片硬拉成橫幅。</summary>
fn fit(bounds: Rect, aspect: f32, spec: crate::tokens::ImageLayerSpec) -> (Rect, Rect) {
    let target = bounds.aspect_ratio();
    let mut uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
    let mut frame = bounds;
    let x = match spec.anchor {
        ImageAnchor::Left => 0.,
        ImageAnchor::Right => 1.,
        _ => f32::from(spec.focal_x_pct) / 100.,
    };
    let y = match spec.anchor {
        ImageAnchor::Top => 0.,
        ImageAnchor::Bottom => 1.,
        _ => f32::from(spec.focal_y_pct) / 100.,
    };
    match spec.fit {
        ImageFit::Cover => {
            let w = (target / aspect).min(1.);
            let h = (aspect / target).min(1.);
            uv = Rect::from_min_size(pos2((1. - w) * x, (1. - h) * y), vec2(w, h));
        }
        ImageFit::Contain => {
            let w = bounds.width().min(bounds.height() * aspect);
            let h = bounds.height().min(bounds.width() / aspect);
            frame = Rect::from_min_size(
                bounds.min + vec2((bounds.width() - w) * x, (bounds.height() - h) * y),
                vec2(w, h),
            );
        }
        ImageFit::Fill | ImageFit::Tile => {}
    }
    (frame, uv)
}
/// <summary>以有界尺寸生成漸層和紋理預覽，重設時覆寫同一快取鍵。圖片走獨立紋理路徑。</summary>
fn pixel(bg: BackgroundSpec, x: f32, y: f32) -> Ink {
    match bg {
        BackgroundSpec::Solid(c) => ink(c),
        BackgroundSpec::LinearGradient {
            start,
            end,
            angle_deg,
        } => {
            let (s, c) = f32::from(angle_deg).to_radians().sin_cos();
            mix(
                ink(start),
                ink(end),
                0.5 + ((x - 0.5) * c + (y - 0.5) * s) / (c.abs() + s.abs()),
            )
        }
        BackgroundSpec::RadialGlow {
            center_x_pct,
            center_y_pct,
            primary,
            secondary,
        } => {
            let dx = x - f32::from(center_x_pct) * 0.01;
            let dy = y - f32::from(center_y_pct) * 0.01;
            mix(ink(primary), ink(secondary), (dx.hypot(dy) * 1.45).min(1.))
        }
        BackgroundSpec::Pattern {
            kind,
            base,
            ink: detail,
            opacity_pct,
            cell_px,
        } => {
            let step = f32::from(cell_px);
            let u = (x * 420. / step).fract() - 0.5;
            let v = (y * 132. / step).fract() - 0.5;
            let mark = match kind {
                PatternKind::None => false,
                PatternKind::DotGrid => u.hypot(v) < 0.115,
                PatternKind::PixelGrid => u.abs().max(v.abs()) > 0.46,
                PatternKind::ComicHalftone => u.hypot(v) < 0.1 + 0.37 * x,
                PatternKind::CyberScanlines => v.abs() < 0.08,
                PatternKind::ParchmentGrain => {
                    ((x * 2089. + y * 5971.).sin() * 3948.).fract() > 0.7
                }
                PatternKind::SakuraPetals => u.hypot(v) < 0.24 + 0.13 * (5. * u.atan2(v)).cos(),
                PatternKind::HexMesh => {
                    (u.abs().max(0.5 * u.abs() + 0.866 * v.abs()) - 0.4).abs() < 0.04
                }
            };
            if mark {
                mix(ink(base), ink(detail), f32::from(opacity_pct) / 100.)
            } else {
                ink(base)
            }
        }
        BackgroundSpec::Image(_) => CLEAR,
    }
}

impl View<'_> {
    /// <summary>列出目前色盤的角色和色碼。每個色票可單獨複製，窄窗依實際寬度換行。</summary>
    pub fn palette_strip(&mut self) {
        let t = self.t;
        self.ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8., 6.);
            for (name, ink) in [
                ("背景", t.bg),
                ("卡片", t.paper),
                ("正文", t.text),
                ("次要", t.dim),
                ("主色", t.blue),
                ("反白", t.on),
                ("選取", t.chosen),
                ("成功", t.ok),
                ("危險", t.danger),
            ] {
                let code = format!("#{:02X}{:02X}{:02X}", ink.r(), ink.g(), ink.b());
                let text = format!("{name}  {code}");
                let fg = auto_foreground(
                    Color::rgb(ink.r(), ink.g(), ink.b()),
                    ContrastThreshold::Text,
                )
                .unwrap_or(Color::BLACK);
                let response = ui.add(
                    egui::Button::new(
                        egui::RichText::new(text)
                            .font(sized(ui, 12., true))
                            .color(bricks_egui::color(fg)),
                    )
                    .min_size(vec2(108., 30.))
                    .fill(ink)
                    .stroke(egui::Stroke::new(1_f32, t.border)),
                );
                if response.on_hover_text("複製色碼").clicked() {
                    ui.ctx().copy_text(code);
                }
            }
        });
    }

    /// <summary>色票、原生色盤和文字對比值綁定同一色彩。回報使用者是否變更了值。</summary>
    pub fn color_picker(&mut self, key: impl Hash, label: &str, value: &mut Color) -> bool {
        let before = *value;
        let id = self.ui.make_persistent_id(("color", key));
        let choices = [
            ("冰川", 0x225ce3),
            ("松林", 0x13745f),
            ("紫韻", 0x8053c9),
            ("陶土", 0xb74e34),
        ];
        let entries = choices.map(|(name, c)| {
            OptionTile::new(c, name, *value == Color::hex(c))
                .swatch(hex(c))
                .group(label)
        });
        if let Some(i) = self.option_grid(id, &entries, 4) {
            *value = Color::hex(choices[i].1);
        }
        self.ui.push_id(id, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(label).size(13.).color(self.t.dim));
                let mut rgb = [value.r, value.g, value.b];
                let r = ui.color_edit_button_srgb(&mut rgb);
                ui.ctx()
                    .accesskit_node_builder(r.id, |n| n.set_label(label));
                if r.changed() {
                    *value = Color::rgba(rgb[0], rgb[1], rgb[2], value.a);
                }
                let paper = self.t.paper;
                let bg = value
                    .composite_over(Color::rgb(paper.r(), paper.g(), paper.b()))
                    .unwrap_or(Color::WHITE);
                let fg = auto_foreground(bg, ContrastThreshold::Text).unwrap_or(Color::BLACK);
                ui.label(
                    egui::RichText::new(format!("  {value}  "))
                        .background_color(ink(bg))
                        .color(ink(fg))
                        .size(15.),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "文字對比 {:.2} 倍",
                        fg.contrast_ratio(bg).unwrap_or_default()
                    ))
                    .size(13.)
                    .color(self.t.dim),
                );
            });
        });
        before != *value
    }

    /// <summary>讓應用從純色、漸層、光暈和紋理切換。傳入圖片背景時保留圖片，顯示遮罩強度控制。</summary>
    pub fn background_editor(&mut self, key: impl Hash, bg: &mut BackgroundSpec) -> bool {
        let before = *bg;
        let id = self.ui.make_persistent_id(("background", key));
        let (mut start, mut end, mut mode) = match *bg {
            BackgroundSpec::Solid(c) => (c, Color::hex(0xc8eaff), 0),
            BackgroundSpec::LinearGradient { start, end, .. } => (start, end, 1),
            BackgroundSpec::RadialGlow {
                primary, secondary, ..
            } => (primary, secondary, 2),
            BackgroundSpec::Pattern { base, ink, .. } => (base, ink, 3),
            BackgroundSpec::Image(mut image) => {
                let mut pct = i32::from(image.scrim_opacity_pct);
                self.slider("遮罩強度", &mut pct, 0..=100, 1);
                image.scrim_opacity_pct = pct as u8;
                *bg = BackgroundSpec::Image(image);
                return *bg != before;
            }
        };
        self.ui.push_id(id, |ui| {
            let mut panel = View {
                ui,
                t: self.t,
                theme: self.theme,
            };
            panel.segments(&["純色", "漸層", "光暈", "紋理"], &mut mode);
            panel.color_picker("base", "底色", &mut start);
            if mode > 0 {
                panel.color_picker("end", "第二色", &mut end);
            }
            *bg = match mode {
                0 => BackgroundSpec::Solid(start),
                1 => {
                    let mut angle = if let BackgroundSpec::LinearGradient { angle_deg, .. } = before
                    {
                        i32::from(angle_deg)
                    } else {
                        25
                    };
                    panel.slider("角度", &mut angle, 0..=359, 1);
                    BackgroundSpec::LinearGradient {
                        angle_deg: angle as u16,
                        start,
                        end,
                    }
                }
                2 => {
                    let (mut x, mut y) = if let BackgroundSpec::RadialGlow {
                        center_x_pct,
                        center_y_pct,
                        ..
                    } = before
                    {
                        (i32::from(center_x_pct), i32::from(center_y_pct))
                    } else {
                        (24, 28)
                    };
                    panel.slider("水平中心", &mut x, 0..=100, 1);
                    panel.slider("垂直中心", &mut y, 0..=100, 1);
                    BackgroundSpec::RadialGlow {
                        primary: start,
                        secondary: end,
                        center_x_pct: x as u8,
                        center_y_pct: y as u8,
                    }
                }
                _ => {
                    let (mut kind, mut cell, mut opacity) = if let BackgroundSpec::Pattern {
                        kind,
                        cell_px,
                        opacity_pct,
                        ..
                    } = before
                    {
                        (kind, i32::from(cell_px), opacity_pct)
                    } else {
                        (PatternKind::DotGrid, 18, 60)
                    };
                    let styles = [
                        ("圓點", PatternKind::DotGrid),
                        ("網格", PatternKind::PixelGrid),
                        ("網點", PatternKind::ComicHalftone),
                        ("花瓣", PatternKind::SakuraPetals),
                    ];
                    let names = styles.map(|(s, k)| OptionTile::new(k, s, k == kind));
                    if let Some(i) = panel.option_grid("pattern", &names, 4) {
                        kind = styles[i].1;
                    }
                    panel.slider("間距", &mut cell, 4..=128, 1);
                    let mut pct = i32::from(opacity);
                    panel.slider("濃度", &mut pct, 0..=100, 1);
                    opacity = pct as u8;
                    BackgroundSpec::Pattern {
                        base: start,
                        ink: end,
                        kind,
                        cell_px: cell as u8,
                        opacity_pct: opacity,
                    }
                }
            };
        });
        if bg.validate().is_err() {
            self.note("背景色需為不透明色");
            return *bg != before;
        }
        let ctx = self.ui.ctx();
        let cached = ctx.data(|d| d.get_temp::<(BackgroundSpec, TextureHandle)>(id));
        let texture = if let Some((old, tex)) = cached
            && old == *bg
        {
            tex
        } else {
            let mut img = egui::ColorImage::filled([420, 132], CLEAR);
            for y in 0..132 {
                for x in 0..420 {
                    img[(x, y)] = pixel(*bg, x as f32 / 420., y as f32 / 132.);
                }
            }
            let tex = ctx.load_texture("背景", img, TextureOptions::LINEAR);
            ctx.data_mut(|m| m.insert_temp(id, (*bg, tex.clone())));
            tex
        };
        let size = vec2(self.ui.available_width(), 132.);
        self.ui.add(
            egui::Image::new((texture.id(), size))
                .corner_radius(self.t.cards.control_radius(14))
                .alt_text("自訂背景預覽"),
        );
        *bg != before
    }
    /// <summary>使用指定來源比例與焦點構圖。模糊與混合模式由宿主預先處理，畫框負責裁切、透明度和遮罩。</summary>
    pub fn image_frame(&mut self, spec: ImageFrameSpec<'_>, cover: Cover, aspect: f32) {
        if spec.aspect_w == 0
            || spec.aspect_h == 0
            || !aspect.is_finite()
            || aspect <= 0.
            || spec.layer.validate().is_err()
        {
            self.note(spec.alt_text);
            return;
        }
        let ratio = f32::from(spec.aspect_w) / f32::from(spec.aspect_h);
        let w = self.ui.available_width().clamp(1., (ratio * 520.).max(1.));
        let (rect, r) = self
            .ui
            .allocate_exact_size(vec2(w, w / ratio), Sense::hover());
        self.ui.ctx().accesskit_node_builder(r.id, |n| {
            n.set_role(egui::accesskit::Role::Image);
            n.set_label(spec.alt_text);
        });
        if self.ui.is_rect_visible(rect) {
            let texture = cover.texture(self.ui.ctx());
            let (frame, uv) = fit(rect, aspect, spec.layer);
            let radius = self.t.cards.control_radius(13);
            let p = self
                .ui
                .painter()
                .with_clip_rect(rect.intersect(self.ui.clip_rect()));
            p.rect_filled(rect, radius, self.t.neutral);
            let opacity = f32::from(spec.layer.opacity_pct) / 100.;
            let paint = |area: Rect| {
                egui::Image::new((texture, area.size()))
                    .uv(uv)
                    .tint(WHITE.gamma_multiply(opacity))
                    .corner_radius(radius)
                    .paint_at(self.ui, area)
            };
            if spec.layer.fit == ImageFit::Tile {
                let step = vec2((aspect * 72.).clamp(24., 288.), 72.);
                for y in 0..(frame.height() / step.y).ceil() as usize {
                    for x in 0..(frame.width() / step.x).ceil() as usize {
                        let tile =
                            Rect::from_min_size(frame.min + step * vec2(x as f32, y as f32), step);
                        p.image(texture, tile, uv, WHITE.gamma_multiply(opacity));
                    }
                }
            } else {
                paint(frame);
            }
            p.rect_filled(
                rect,
                radius,
                ink(spec.layer.scrim_color)
                    .gamma_multiply(f32::from(spec.layer.scrim_opacity_pct) / 100.),
            );
        }
        if let Some(text) = spec.caption {
            self.note(text);
        }
    }
    /// <summary>可固定的獨立區塊。排序策略由應用保留，固定鍵與內容鍵互不影響。</summary>
    pub fn block_widget<R>(
        &mut self,
        key: impl Hash,
        title: &str,
        pinned: &mut bool,
        body: impl FnOnce(&mut View<'_>) -> R,
    ) -> R {
        self.card(key, |card| {
            card.toolbar(|bar| {
                bar.title(title);
                bar.filter_chip("固定", pinned);
            });
            body(card)
        })
    }
}
