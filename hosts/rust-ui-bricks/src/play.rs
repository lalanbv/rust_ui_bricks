//! 資源、任務與敘事元件。資料、冷卻計時及分支內容由應用持有。
use crate::{
    Cover, Notices, OptionTile, View,
    components::*,
    feedback::tone_ink,
    skin::*,
    tokens::{ImageLayerSpec, MountId},
};
use egui::{Key, Rect, RichText, Sense, Shape, Stroke, StrokeKind, pos2, vec2};
use std::f32::consts::TAU;

/// <summary>共用稀有度名稱和強調色，避免僅以顏色區分。</summary>
fn grade(rarity: ItemRarity) -> (&'static str, Ink) {
    match rarity {
        ItemRarity::Common => ("普通", hex(0x7591ae)),
        ItemRarity::Rare => ("稀有", hex(0x2287eb)),
        ItemRarity::Epic => ("史詩", hex(0x9863df)),
        ItemRarity::Legendary => ("傳說", hex(0xe99024)),
        ItemRarity::Mythic => ("神話", hex(0xe34074)),
    }
}
/// <summary>對話推進與分支選取分開表達，應用不需猜測索引。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogueEvent {
    Continue,
    Choice(usize),
}

impl View<'_> {
    /// <summary>分段資源條。極端數值使用寬整數計算警示門檻，無上限時顯示空值。</summary>
    pub fn hud_bar(&mut self, spec: HudBarSpec<'_>) {
        let value = spec.current.min(spec.max);
        let critical = spec.max > 0
            && u64::from(value) * 100
                <= u64::from(spec.max) * u64::from(spec.critical_threshold_pct.min(100));
        let t = self.t;
        let color = if critical {
            t.danger
        } else {
            tone_ink(t, spec.tone)
        };
        let label = format!(
            "{}   {} / {}{}",
            spec.label,
            value,
            spec.max,
            if critical { "  ·  偏低" } else { "" }
        );
        self.ui.label(
            RichText::new(&label)
                .font(sized(self.ui, 14., true))
                .color(color),
        );
        let (rect, r) = self
            .ui
            .allocate_exact_size(vec2(self.ui.available_width(), 14.), Sense::hover());
        let ratio = value as f32 / spec.max.max(1) as f32;
        let count = usize::from(spec.segments).clamp(1, (rect.width() / 7.).max(1.) as usize);
        let width = (rect.width() + 3.) / count as f32;
        for i in 0..count {
            let mut piece = Rect::from_min_size(
                rect.min + vec2(width * i as f32, 0.),
                vec2((width - 3.).max(0.), rect.height()),
            );
            self.ui.painter().rect_filled(piece, 3, t.neutral);
            let partial = (ratio * count as f32 - i as f32).clamp(0., 1.);
            if partial > 0. {
                piece.set_width(piece.width() * partial);
                self.ui.painter().rect_filled(piece, 3, color);
            }
        }
        self.ui.ctx().accesskit_node_builder(r.id, |n| {
            n.set_role(egui::accesskit::Role::ProgressIndicator);
            n.set_label(label);
            n.set_numeric_value(value.into());
            n.set_min_numeric_value(0.);
            n.set_max_numeric_value(spec.max.into());
        });
    }
    /// <summary>將單位圓內的世界座標投影至雷達。北為負 Y，航向為順時針度數。掃描關閉時不安排更新。</summary>
    pub fn minimap_radar(&mut self, spec: MinimapRadarSpec<'_>, points: &[[f32; 2]]) {
        let t = self.t;
        let w = self.ui.available_width().max(1.);
        let (rect, r) = self
            .ui
            .allocate_exact_size(vec2(w, w.clamp(110., 236.)), Sense::hover());
        let center = rect.center();
        let radius = (rect.width().min(rect.height()) * 0.5 - 19.).max(1.);
        let heading = f32::from(spec.heading_deg % 360).to_radians();
        let ink = t.marked;
        let p = self
            .ui
            .painter()
            .with_clip_rect(rect.intersect(self.ui.clip_rect()));
        let signal = |angle: f32| vec2(angle.sin(), -angle.cos());
        p.rect_filled(rect, t.cards.control_radius(17), t.faint);
        let grid = Stroke::new(1_f32, ink.gamma_multiply(0.28));
        for n in 1..=4 {
            p.circle_stroke(center, radius * n as f32 / 4., grid);
        }
        for i in 0..36 {
            let d = signal(i as f32 * TAU / 36. - heading);
            p.line_segment(
                [
                    center + d * if i % 9 == 0 { 0. } else { radius - 4. },
                    center + d * radius,
                ],
                grid,
            );
        }
        p.text(
            center + signal(-heading) * (radius + 9.),
            C,
            "N",
            sized(self.ui, 11., true),
            ink,
        );
        if spec.sweep_enabled && self.ui.is_rect_visible(rect) {
            let theta = self.ui.input(|i| (i.time * 1.5 % f64::from(TAU)) as f32);
            for i in 0..30 {
                let angle = theta - i as f32 * 0.03;
                p.add(Shape::convex_polygon(
                    vec![
                        center,
                        center + signal(angle) * radius,
                        center + signal(angle - 0.03) * radius,
                    ],
                    ink.gamma_multiply((30 - i) as f32 / 106.),
                    Stroke::NONE,
                ));
            }
            p.line_segment(
                [center, center + signal(theta) * radius],
                Stroke::new(1.6_f32, ink),
            );
            self.ui
                .ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        let mut total = 0;
        for &[x, y] in points.iter().take(usize::from(spec.active_pings)) {
            if !x.is_finite() || !y.is_finite() || x.hypot(y) > 1. {
                continue;
            }
            total += 1;
            let (s, c) = heading.sin_cos();
            let pos = center + vec2(x * c + y * s, -x * s + y * c) * radius;
            p.circle_filled(pos, 8., ink.gamma_multiply(0.18));
            p.circle_filled(pos, 3., ink);
        }
        p.add(Shape::convex_polygon(
            vec![
                center - vec2(0., 8.),
                center + vec2(6., 6.),
                center + vec2(-6., 6.),
            ],
            t.text,
            Stroke::NONE,
        ));
        let caption = format!(
            "{} · 航向 {}° · {} 個訊號",
            spec.sector_label,
            spec.heading_deg % 360,
            total
        );
        self.ui.ctx().accesskit_node_builder(r.id, |n| {
            n.set_role(egui::accesskit::Role::Image);
            n.set_label(caption.as_str());
        });
        self.note(&caption);
    }

    /// <summary>冷卻中及零數量的裝備仍可查看，但不回報啟用。</summary>
    pub fn inventory_slot(&mut self, spec: InventorySlotSpec<'_>) -> bool {
        let (grade, accent) = grade(spec.rarity);
        let t = self.t;
        let allowed = spec.quantity > 0 && spec.cooldown_pct == 0;
        let state = if spec.equipped { "已裝備" } else { grade };
        let mut label = format!("{} × {}  ·  {state}", spec.item_name, spec.quantity);
        if let Some(key) = spec.hotkey {
            label.push_str(&format!("  [{key}]"));
        }
        if spec.cooldown_pct > 0 {
            label.push_str(&format!("  冷卻 {}%", spec.cooldown_pct.min(100)));
        }
        let r = self
            .ui
            .push_id(spec.mount, |ui| {
                ui.add_enabled(
                    allowed,
                    egui::Button::new(
                        RichText::new(&label)
                            .font(sized(ui, 14., true))
                            .color(t.text),
                    )
                    .min_size(vec2(ui.available_width(), 48.))
                    .wrap()
                    .corner_radius(t.cards.control_radius(12))
                    .fill(mix(
                        t.paper,
                        accent,
                        if spec.equipped { 0.18 } else { 0.07 },
                    ))
                    .stroke(Stroke::new(1.5_f32, accent)),
                )
            })
            .inner;
        if spec.cooldown_pct > 0 {
            let w = (r.rect.width() - 20.).max(1.) * f32::from(spec.cooldown_pct.min(100)) / 100.;
            self.ui.painter().rect_filled(
                Rect::from_min_size(r.rect.left_bottom() + vec2(10., -6.), vec2(w, 3.)),
                2,
                accent,
            );
        }
        r.clicked()
    }

    /// <summary>鍵盤快捷列使用 1 到 9。文字框、其他焦點、彈層、修飾鍵以及按鍵重複時都不觸發。</summary>
    pub fn skill_hotbar(&mut self, spec: SkillHotbarSpec<'_>) -> Option<usize> {
        let keys = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
        ];
        let n = spec.labels.len().min(keys.len());
        let names: Vec<_> = spec
            .labels
            .iter()
            .take(n)
            .enumerate()
            .map(|(i, text)| format!("{}  {text}", i + 1))
            .collect();
        let tiles: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, s)| {
                OptionTile::new(i, s, spec.active_slot == Some(i))
                    .disabled(spec.cooldown_mask & (1 << i) != 0)
            })
            .collect();
        if let Some(i) = self.option_grid(spec.mount, &tiles, 9) {
            return Some(i);
        }
        let ctx = self.ui.ctx();
        if !self.ui.is_enabled()
            || ctx.wants_keyboard_input()
            || egui::Popup::is_any_open(ctx)
            || !ctx.memory(|m| m.allows_interaction(self.ui.layer_id()))
        {
            return None;
        }
        ctx.input_mut(|input| {
            let picked = input.events.iter().find_map(|e| {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = e
                    && modifiers.is_none()
                {
                    keys[..n]
                        .iter()
                        .position(|k| k == key)
                        .filter(|i| spec.cooldown_mask & (1 << i) == 0)
                } else {
                    None
                }
            });
            if let Some(i) = picked {
                input.consume_key(egui::Modifiers::NONE, keys[i]);
            }
            picked
        })
    }
    /// <summary>任務追蹤以索引回報本次切換，由應用決定是否保存進度。</summary>
    pub fn quest_tracker(&mut self, spec: QuestTrackerSpec<'_>) -> Option<usize> {
        self.compact_card(spec.mount, |card| {
            card.title(spec.quest_title);
            let count = spec.objectives.iter().filter(|(_, done)| *done).count();
            card.note(&format!(
                "{}{} / {}   ·   {}",
                if spec.pinned { "已固定 · " } else { "" },
                count,
                spec.objectives.len(),
                spec.reward_summary
            ));
            card.progress(count as f32 / spec.objectives.len().max(1) as f32);
            let mut selected = None;
            for (i, &(label, done)) in spec.objectives.iter().enumerate() {
                let mut checked = if done { Checked::On } else { Checked::Off };
                if card.checkbox(label, &mut checked) {
                    selected = Some(i);
                }
            }
            selected
        })
    }
    /// <summary>保留從外部取得的排名次序。標亮名次從一開始，點選結果為零起算索引。</summary>
    pub fn leaderboard(&mut self, spec: LeaderboardSpec<'_>) -> Option<usize> {
        self.title(spec.season_title);
        let t = self.t;
        let mut hit = None;
        for (i, &(name, points, delta)) in spec.entries.iter().enumerate() {
            let rank = i + 1;
            let active = spec.highlight_rank == Some(rank);
            let label = format!("{rank:02}    {name}      {points} 分    {delta:+}");
            let r = self
                .ui
                .push_id((spec.mount, i), |ui| {
                    ui.add(
                        egui::Button::new(
                            RichText::new(&label)
                                .font(sized(ui, 14., active))
                                .color(if active { t.marked } else { t.text }),
                        )
                        .fill(if active { t.chosen } else { t.faint })
                        .min_size(vec2(ui.available_width(), 40.))
                        .stroke(Stroke::NONE)
                        .corner_radius(t.cards.control_radius(10))
                        .wrap(),
                    )
                })
                .inner;
            if r.clicked() {
                hit = Some(i);
            }
        }
        hit
    }
    /// <summary>成就加入共用通知佇列。僅在解鎖事件觸發時呼叫，於頁尾繪製通知。</summary>
    pub fn achievement_toast(&mut self, notices: &mut Notices, spec: AchievementToastSpec<'_>) {
        notices.push(format!(
            "{} · {} +{}  {}",
            grade(spec.rarity).0,
            spec.title,
            spec.points,
            spec.description
        ));
        self.ui.ctx().request_repaint();
    }
    /// <summary>低視窗只有在插圖欄夠寬時才採用橫幅，側欄和直向檢視保留原比例。</summary>
    fn wide_artwork(&self) -> bool {
        self.ui.ctx().content_rect().height() < 560. && self.ui.available_width() > 430.
    }
    /// <summary>敘事及角色卡重用獨立畫框與相同遮罩設定，接受宿主提供的紋理和來源比例。</summary>
    fn artwork(
        &mut self,
        mount: MountId,
        alt: &str,
        layer: Option<ImageLayerSpec>,
        image: Option<(Cover, f32)>,
        compact_aspect: [u8; 2],
    ) {
        if let (Some(layer), Some((cover, aspect))) = (layer, image) {
            // 低視窗的寬幅插圖留出角色資料與下方操作空間，原圖仍按圖層指定的方式取景。
            let [aspect_w, aspect_h] = if self.wide_artwork() {
                compact_aspect
            } else {
                [5, 2]
            };
            self.image_frame(
                ImageFrameSpec {
                    mount,
                    alt_text: alt,
                    caption: None,
                    layer,
                    aspect_w,
                    aspect_h,
                },
                cover,
                aspect,
            );
        }
    }
    /// <summary>角色頭像、等級、職能與稀有度可和資源條搭配使用。</summary>
    pub fn character_card(&mut self, spec: CharacterCardSpec<'_>, image: Option<(Cover, f32)>) {
        self.compact_card(spec.mount, |card| {
            card.artwork(spec.mount, spec.name, spec.artwork, image, [9, 2]);
            card.toolbar(|bar| {
                bar.avatar(AvatarSpec {
                    initials: spec.name,
                    online: true,
                    tone: SemanticTone::Info,
                });
                bar.title(spec.name);
                bar.badge(spec.role_tag);
            });
            card.note(&format!(
                "等級 {}  ·  {}  ·  {}",
                spec.level,
                grade(spec.rarity).0,
                spec.archetype.as_str()
            ));
        });
    }
    /// <summary>推進與分支互斥。內容尚未就緒時停用下一步。</summary>
    pub fn dialogue_box(
        &mut self,
        spec: DialogueBoxSpec<'_>,
        image: Option<(Cover, f32)>,
    ) -> Option<DialogueEvent> {
        self.compact_card(spec.mount, |card| {
            card.artwork(spec.mount, spec.speaker, spec.portrait, image, [5, 2]);
            card.toolbar(|bar| {
                bar.title(spec.speaker);
                if let Some(tag) = spec.title_badge {
                    bar.badge(tag);
                }
            });
            card.label(spec.text);
            if spec.choices.is_empty() {
                return card
                    .toolbar_button("繼續", 90., true, spec.can_advance)
                    .clicked()
                    .then_some(DialogueEvent::Continue);
            }
            let rows: Vec<_> = spec
                .choices
                .iter()
                .enumerate()
                .map(|(i, s)| OptionTile::new(i, s, false).disabled(!spec.can_advance))
                .collect();
            card.option_grid("choices", &rows, 2)
                .map(DialogueEvent::Choice)
        })
    }

    /// <summary>以網點分鏡和斜切裝飾強調旁白及音效字。插圖由應用傳入。</summary>
    pub fn comic_panel(&mut self, spec: ComicPanelSpec<'_>, image: Option<(Cover, f32)>) {
        let t = self.t;
        // 將音效列節省的高度還給分鏡。寬幅取景仍要保留前景與遠景。
        let strip = if self.wide_artwork() { 40. } else { 58. };
        let (b, _) = self
            .ui
            .allocate_exact_size(vec2(self.ui.available_width(), strip), Sense::hover());
        let p = self
            .ui
            .painter()
            .with_clip_rect(b.intersect(self.ui.clip_rect()));
        p.rect(
            b,
            4,
            t.chosen,
            Stroke::new(2_f32, t.text),
            StrokeKind::Inside,
        );
        for i in 1..(b.width() / 7.) as usize {
            for j in 1..(strip / 7.).round() as usize {
                p.circle_filled(
                    b.min + vec2(i as f32 * 7., j as f32 * 7.),
                    1.2,
                    mix(t.chosen, t.marked, 0.2),
                );
            }
        }
        let tilt = if spec.tilted { 12. } else { 0. };
        p.add(Shape::convex_polygon(
            vec![
                b.min,
                b.min + vec2(62. + tilt, 0.),
                b.left_bottom() + vec2(62. - tilt, 0.),
                b.left_bottom(),
            ],
            t.text,
            Stroke::NONE,
        ));
        p.text(
            b.left_center() + vec2(28., 0.),
            C,
            format!("{:02}", spec.panel_index),
            sized(self.ui, 21., true),
            t.paper,
        );
        if let Some(sound) = spec.sfx_text {
            p.text(
                pos2(b.right() - 16., b.center().y),
                R,
                sound,
                sized(self.ui, 23., true),
                t.marked,
            );
        }
        self.artwork(spec.mount, "分鏡插圖", spec.artwork, image, [16, 5]);
        if let Some(text) = spec.caption {
            self.label(text);
        }
    }
    /// <summary>氣泡高度跟隨實際換行。獨白使用圓點，其他語氣使用方向尾巴。</summary>
    pub fn speech_bubble(&mut self, spec: SpeechBubbleSpec<'_>) {
        let t = self.t;
        let (ink, scale) = match spec.kind {
            BubbleKind::Shout => (t.danger, 17.),
            BubbleKind::Whisper => (t.dim, 12.),
            BubbleKind::Thought => (t.marked, 14.),
            BubbleKind::Speech => (t.text, 14.),
        };
        let fill = mix(t.paper, ink, 0.09);
        let b = egui::Frame::NONE
            .fill(fill)
            .corner_radius(t.cards.control_radius(16))
            .inner_margin(13)
            .show(self.ui, |ui| {
                ui.set_width(ui.available_width().max(1.));
                ui.label(RichText::new(spec.speaker).size(12.).color(t.dim));
                ui.label(
                    RichText::new(spec.body)
                        .font(sized(ui, scale, spec.kind == BubbleKind::Shout))
                        .color(ink),
                );
            })
            .response
            .rect;
        let d = if spec.tail_end { -1. } else { 1. };
        let root = if spec.tail_end {
            b.right_bottom()
        } else {
            b.left_bottom()
        } + vec2(d * 28., -2.);
        if spec.kind == BubbleKind::Thought {
            self.ui
                .painter()
                .circle_filled(root + vec2(0., 6.), 4., fill);
            self.ui
                .painter()
                .circle_filled(root + vec2(-d * 6., 13.), 2.5, fill);
        } else {
            self.ui.painter().add(Shape::convex_polygon(
                vec![
                    root - vec2(d * 7., 0.),
                    root + vec2(d * 12., 0.),
                    root + vec2(-d * 9., 13.),
                ],
                fill,
                Stroke::NONE,
            ));
        }
        self.ui.add_space(13.);
    }
}
