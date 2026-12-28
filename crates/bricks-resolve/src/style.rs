//! 固定大小的作用域和部位樣式。純值入口可在沒有標準庫、配置器和主題檔的宿主中使用。
use bricks_tokens::{
    AppearanceInput, BackgroundSpec, BrandPreset, Color, Density, MotionPreset, MotionSpec,
    RadiusScale, RadiusTokens, ScopeId, SemanticPalette, SemanticTone, SpacingTokens,
    StyleArchetype, SurfaceStyle, TextRoleSpec, ThemeMode, TypographyRole,
};

/// <summary>已解析完成的單一作用域明暗快照（固定佈局 Copy，0GC）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedScope {
    pub scope_id: Option<ScopeId>,
    pub archetype: StyleArchetype,
    pub brand: BrandPreset,
    pub surface: SurfaceStyle,
    pub radius: RadiusTokens,
    pub spacing: SpacingTokens,
    pub background: Option<BackgroundSpec>,
    pub border_width_px: u8,
    pub shadow_offset_px: u8,
    pub glow_intensity_pct: u8,
    pub light: SemanticPalette,
    pub dark: SemanticPalette,
    /// 完整主題讀取器在發布前展平的明暗與懸停色。輕量套件不攜帶此表。
    #[cfg(feature = "full")]
    pub button_parts: crate::ButtonPaints,
}

impl ResolvedScope {
    /// <summary>直接建立內建品牌的明暗樣式。建議在換品牌時建立一次，繪製時共用。</summary>
    pub fn preset(brand: BrandPreset) -> Self {
        Self {
            scope_id: None,
            archetype: StyleArchetype::Standard,
            brand,
            surface: SurfaceStyle::Clean,
            radius: RadiusTokens::for_scale(RadiusScale::Rounded),
            spacing: SpacingTokens::for_density(Density::Normal),
            background: None,
            border_width_px: 1,
            shadow_offset_px: 0,
            glow_intensity_pct: 0,
            light: SemanticPalette::preset(brand, ThemeMode::Light),
            dark: SemanticPalette::preset(brand, ThemeMode::Dark),
            #[cfg(feature = "full")]
            button_parts: Default::default(),
        }
    }

    /// <summary>固定本輪的作用域和環境。此後各部位查詢均不再搜尋作用域樹。</summary>
    pub const fn styles(&self, appearance: AppearanceInput) -> Styles<'_> {
        Styles {
            scope: self,
            appearance,
        }
    }

    /// <summary>只借用所選明暗模式的語義色盤。</summary>
    pub const fn palette(&self, mode: ThemeMode) -> &SemanticPalette {
        match mode {
            ThemeMode::Light => &self.light,
            ThemeMode::Dark => &self.dark,
        }
    }
}

/// <summary>宿主可複製的樣式查詢入口。作用域已由呼叫端選定，查詢內的 scope 只供完整快照路由。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Styles<'a> {
    pub scope: &'a ResolvedScope,
    pub appearance: AppearanceInput,
}

impl Styles<'_> {
    /// <summary>輕量 0GC 單一按鈕樣式查詢（支援 forced_colors 強制邊框、high_contrast、selected/busy/pressed/hovered）。</summary>
    pub fn button(self, q: StyleQuery) -> AssembledButtonStyle {
        let result = self.button_recipe(q);
        #[cfg(feature = "full")]
        let result = self.scope.button_parts.paint(self.appearance, q, result);
        result
    }

    /// <summary>先組裝內建配方，再由已驗證的部位表套用主題指定值。</summary>
    fn button_recipe(self, q: StyleQuery) -> AssembledButtonStyle {
        let Self { scope, appearance } = self;
        let pal = scope.palette(appearance.mode);
        let focus_ring = if q.focus_visible {
            Some(if appearance.high_contrast || appearance.forced_colors {
                pal.text
            } else {
                pal.accent
            })
        } else {
            None
        };
        let forced_border = if appearance.forced_colors {
            Some(if q.disabled { pal.edge } else { pal.text })
        } else if appearance.high_contrast {
            Some(pal.edge)
        } else {
            None
        };

        match q.variant {
            ComponentVariant::Primary => {
                let bg = if q.disabled {
                    pal.neutral
                } else if q.busy || q.pressed {
                    pal.accent_press
                } else if q.hovered || q.selected {
                    pal.accent_hover
                } else {
                    pal.accent
                };
                let fg = if q.disabled { pal.sub } else { pal.on_accent };
                AssembledButtonStyle {
                    background: bg,
                    foreground: fg,
                    border: forced_border,
                    focus_ring,
                    radius_px: scope.radius.md,
                    min_height_px: scope.spacing.min_tap,
                }
            }
            ComponentVariant::Soft => {
                let bg = if q.disabled {
                    pal.neutral
                } else if q.pressed || q.busy || q.hovered || q.selected {
                    pal.chosen
                } else {
                    pal.chosen_subtle
                };
                AssembledButtonStyle {
                    background: bg,
                    foreground: if q.disabled { pal.sub } else { pal.marked },
                    border: forced_border.or(if q.selected && !q.disabled {
                        Some(pal.accent)
                    } else {
                        None
                    }),
                    focus_ring,
                    radius_px: scope.radius.md,
                    min_height_px: scope.spacing.min_tap,
                }
            }
            ComponentVariant::Secondary => AssembledButtonStyle {
                background: if q.disabled {
                    pal.neutral
                } else if q.pressed || q.busy || q.selected {
                    pal.chosen
                } else if q.hovered {
                    pal.neutral
                } else {
                    pal.surface
                },
                foreground: if q.disabled {
                    pal.sub
                } else if q.selected {
                    pal.marked
                } else {
                    pal.text
                },
                border: if q.disabled {
                    forced_border
                } else if q.selected {
                    Some(pal.accent)
                } else {
                    Some(if appearance.high_contrast || appearance.forced_colors {
                        pal.text
                    } else {
                        pal.edge
                    })
                },
                focus_ring,
                radius_px: scope.radius.md,
                min_height_px: scope.spacing.min_tap,
            },
            ComponentVariant::Quiet => AssembledButtonStyle {
                background: if q.disabled {
                    Color::TRANSPARENT
                } else if q.pressed || q.busy || q.selected {
                    pal.chosen_subtle
                } else if q.hovered {
                    pal.neutral
                } else {
                    Color::TRANSPARENT
                },
                foreground: if q.disabled {
                    pal.sub
                } else if q.selected {
                    pal.marked
                } else if q.hovered || q.pressed {
                    pal.text
                } else {
                    pal.sub
                },
                border: forced_border,
                focus_ring,
                radius_px: scope.radius.md,
                min_height_px: scope.spacing.min_tap,
            },
            ComponentVariant::Danger => AssembledButtonStyle {
                background: if q.disabled {
                    pal.neutral
                } else if q.pressed || q.busy {
                    pal.danger_press
                } else if q.hovered {
                    pal.danger_hover
                } else {
                    pal.danger
                },
                foreground: if q.disabled { pal.sub } else { pal.on_danger },
                border: forced_border,
                focus_ring,
                radius_px: scope.radius.md,
                min_height_px: scope.spacing.min_tap,
            },
        }
    }

    /// <summary>輕量 0GC 單一輸入欄位樣式查詢。</summary>
    pub fn field(self, q: StyleQuery) -> AssembledFieldStyle {
        let Self { scope, appearance } = self;
        let pal = scope.palette(appearance.mode);
        AssembledFieldStyle {
            background: if q.disabled { pal.neutral } else { pal.surface },
            foreground: if q.disabled { pal.sub } else { pal.text },
            border: if q.invalid {
                pal.danger
            } else if appearance.forced_colors
                || appearance.high_contrast
                || (q.hovered && !q.disabled)
            {
                pal.text
            } else {
                pal.edge
            },
            error_inner_border: if q.invalid { Some(pal.danger) } else { None },
            focus_ring: if q.focus_visible {
                Some(if appearance.high_contrast || appearance.forced_colors {
                    pal.text
                } else {
                    pal.accent
                })
            } else {
                None
            },
            radius_px: scope.radius.md,
            min_height_px: scope.spacing.min_tap.max(40),
        }
    }

    /// <summary>熱路徑 0GC 排版角色查詢（依 `appearance.scale_percent` 縮放）。</summary>
    pub fn typography(role: TypographyRole, appearance: AppearanceInput) -> TextRoleSpec {
        TextRoleSpec::for_role(role).scaled(appearance.normalized_scale_percent())
    }

    /// <summary>熱路徑 0GC 動效契約查詢（依 `appearance.reduced_motion` 收斂時長）。</summary>
    pub fn motion(preset: MotionPreset, appearance: AppearanceInput) -> MotionSpec {
        let mut spec = MotionSpec::for_preset(preset);
        spec.duration_ms = spec.effective_duration_ms(appearance.reduced_motion);
        if appearance.reduced_motion {
            spec.delay_ms = 0;
        }
        spec
    }

    /// <summary>熱路徑 0GC 卡片／容器表面樣式查詢（自動套用強制色降級，供 Bento／卡片／面板共用）。</summary>
    pub fn surface(self) -> AssembledSurfaceStyle {
        self.surface_with(self.scope.surface)
    }

    /// <summary>卡片可單獨指定材質。強制色仍優先，且不複製或修改整份作用域。</summary>
    pub fn surface_with(self, surface: SurfaceStyle) -> AssembledSurfaceStyle {
        let Self { scope, appearance } = self;
        let pal = scope.palette(appearance.mode);
        let effective_surface = if appearance.forced_colors {
            SurfaceStyle::Flat
        } else {
            surface
        };
        let radius_px = effective_surface.card_radius(scope.radius);
        let (border_color, base_bw) = match effective_surface {
            SurfaceStyle::Bento => (pal.line, 1),
            SurfaceStyle::Comic => (pal.text, scope.border_width_px.max(2)),
            SurfaceStyle::Pixel => (pal.line_strong, 2),
            SurfaceStyle::Outlined | SurfaceStyle::Flat => (pal.line_strong, scope.border_width_px),
            _ => (pal.line, scope.border_width_px),
        };
        let (border_color, border_width_px) =
            if appearance.forced_colors || appearance.high_contrast {
                (pal.text, base_bw.max(2))
            } else {
                (border_color, base_bw)
            };
        AssembledSurfaceStyle {
            environment_revision: appearance.revision,
            archetype: scope.archetype,
            surface_style: effective_surface,
            canvas_background: pal.paper,
            surface_background: pal.surface,
            subtle_background: pal.surface_subtle,
            raised_background: pal.surface_raised,
            text: pal.text,
            subtext: pal.sub,
            border: border_color,
            border_width_px,
            radius_px,
            pad_px: scope.spacing.pad,
            gap_px: scope.spacing.gap,
            shadow_offset_px: if appearance.forced_colors {
                0
            } else {
                scope.shadow_offset_px
            },
            glow_intensity_pct: if appearance.forced_colors {
                0
            } else {
                scope.glow_intensity_pct
            },
        }
    }

    /// <summary>熱路徑 0GC 互動控制項樣式查詢（Switch、Checkbox、Radio、Segmented、Slider、Progress、OTP、SeatMap 共用）。</summary>
    pub fn control(
        self,
        selected: bool,
        disabled: bool,
        focus_visible: bool,
    ) -> AssembledControlStyle {
        let Self { scope, appearance } = self;
        let pal = scope.palette(appearance.mode);
        let strong_contrast = appearance.forced_colors || appearance.high_contrast;
        AssembledControlStyle {
            environment_revision: appearance.revision,
            track_background: if disabled {
                pal.neutral
            } else if selected {
                pal.accent
            } else {
                pal.neutral_strong
            },
            active_fill: if disabled { pal.sub } else { pal.accent },
            thumb_background: if disabled {
                pal.surface_subtle
            } else {
                pal.surface
            },
            thumb_border: if disabled {
                pal.line
            } else if strong_contrast {
                pal.text
            } else {
                pal.edge
            },
            selected_tint: pal.chosen,
            selected_foreground: pal.marked,
            focus_ring: if focus_visible {
                Some(if strong_contrast {
                    pal.text
                } else {
                    pal.accent
                })
            } else {
                None
            },
            radius_px: scope.radius.sm,
            min_tap_px: scope.spacing.min_tap,
        }
    }

    /// <summary>熱路徑 0GC 彈層／浮動面板樣式查詢（Dialog、Drawer、Popover、Tooltip、Menu、CommandPalette、Sonner 共用）。</summary>
    pub fn overlay(self) -> AssembledOverlayStyle {
        let Self { scope, appearance } = self;
        let pal = scope.palette(appearance.mode);
        let backdrop = match appearance.mode {
            ThemeMode::Light => Color::rgba(16, 26, 48, 115),
            ThemeMode::Dark => Color::rgba(4, 7, 15, 165),
        };
        AssembledOverlayStyle {
            environment_revision: appearance.revision,
            backdrop,
            panel_background: pal.surface_raised,
            panel_foreground: pal.text,
            border: pal.edge,
            arrow_fill: pal.surface_raised,
            arrow_border: pal.edge,
            radius_px: scope.radius.lg,
            pad_px: scope.spacing.pad,
            shadow_offset_px: if appearance.forced_colors {
                0
            } else {
                scope.shadow_offset_px.max(4)
            },
        }
    }

    /// <summary>熱路徑 0GC 語義徽章／標籤／Callout 樣式查詢（六種語義色調皆嚴格通過 WCAG ≥ 4.5:1）。</summary>
    pub fn badge(self, tone: SemanticTone) -> AssembledBadgeStyle {
        let Self { scope, appearance } = self;
        let pal = scope.palette(appearance.mode);
        let (background, foreground, border) = if appearance.forced_colors {
            (pal.surface, pal.text, pal.text)
        } else {
            match tone {
                SemanticTone::Neutral => (pal.neutral, pal.sub, pal.edge),
                SemanticTone::Accent => (pal.chosen, pal.marked, pal.accent),
                SemanticTone::Info => (pal.info_bg, pal.info, pal.info),
                SemanticTone::Success => (pal.ok_bg, pal.ok, pal.ok),
                SemanticTone::Warning => (pal.warn_bg, pal.warn, pal.warn),
                SemanticTone::Danger => (pal.danger_bg, pal.danger, pal.danger),
            }
        };
        AssembledBadgeStyle {
            environment_revision: appearance.revision,
            tone,
            background,
            foreground,
            border,
            radius_px: scope.radius.sm,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WidgetKind {
    Button,
    TextField,
    Combobox,
    Switch,
    Checkbox,
    Tabs,
    Dialog,
    Drawer,
    Popover,
    Menu,
    Tooltip,
    DataList,
    Slider,
    SplitPane,
    Select,
    RangeSlider,
    SegmentedControl,
    OtpInput,
    Card,
    Badge,
    Callout,
    Toast,
    DataTable,
    Calendar,
    Carousel,
    Dropzone,
    SeatMap,
    Hud,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ComponentPart {
    Root,
    Label,
    Icon,
    FocusRing,
    Backdrop,
    Panel,
    Indicator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ComponentVariant {
    Primary,
    Soft,
    Secondary,
    Quiet,
    Danger,
}

/// <summary>熱路徑樣式查詢輸入，全為 Copy 整數／列舉／布林，零配置。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StyleQuery {
    pub widget: WidgetKind,
    pub part: ComponentPart,
    pub variant: ComponentVariant,
    pub scope: Option<ScopeId>,
    pub disabled: bool,
    pub busy: bool,
    pub pressed: bool,
    pub hovered: bool,
    pub focus_visible: bool,
    pub invalid: bool,
    pub selected: bool,
}

impl StyleQuery {
    pub const fn button(variant: ComponentVariant) -> Self {
        Self {
            widget: WidgetKind::Button,
            part: ComponentPart::Root,
            variant,
            scope: None,
            disabled: false,
            busy: false,
            pressed: false,
            hovered: false,
            focus_visible: false,
            invalid: false,
            selected: false,
        }
    }

    pub const fn text_field() -> Self {
        Self {
            widget: WidgetKind::TextField,
            part: ComponentPart::Root,
            variant: ComponentVariant::Secondary,
            scope: None,
            disabled: false,
            busy: false,
            pressed: false,
            hovered: false,
            focus_visible: false,
            invalid: false,
            selected: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssembledButtonStyle {
    pub background: Color,
    pub foreground: Color,
    pub border: Option<Color>,
    pub focus_ring: Option<Color>,
    pub radius_px: u16,
    pub min_height_px: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssembledFieldStyle {
    pub background: Color,
    pub foreground: Color,
    pub border: Color,
    pub error_inner_border: Option<Color>,
    pub focus_ring: Option<Color>,
    pub radius_px: u16,
    pub min_height_px: u16,
}

/// <summary>卡片、Bento 與一般表面容器之 0GC 解析樣式。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssembledSurfaceStyle {
    pub environment_revision: bricks_tokens::EnvironmentRevision,
    pub archetype: StyleArchetype,
    pub surface_style: SurfaceStyle,
    pub canvas_background: Color,
    pub surface_background: Color,
    pub subtle_background: Color,
    pub raised_background: Color,
    pub text: Color,
    pub subtext: Color,
    pub border: Color,
    pub border_width_px: u8,
    pub radius_px: u16,
    pub pad_px: u16,
    pub gap_px: u16,
    pub shadow_offset_px: u8,
    pub glow_intensity_pct: u8,
}

/// <summary>開關、滑桿、核取、分段器、OTP 與進度條之 0GC 解析樣式。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssembledControlStyle {
    pub environment_revision: bricks_tokens::EnvironmentRevision,
    pub track_background: Color,
    pub active_fill: Color,
    pub thumb_background: Color,
    pub thumb_border: Color,
    pub selected_tint: Color,
    pub selected_foreground: Color,
    pub focus_ring: Option<Color>,
    pub radius_px: u16,
    pub min_tap_px: u16,
}

/// <summary>彈層、抽屜、氣泡與命令面板之 0GC 解析樣式。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssembledOverlayStyle {
    pub environment_revision: bricks_tokens::EnvironmentRevision,
    pub backdrop: Color,
    pub panel_background: Color,
    pub panel_foreground: Color,
    pub border: Color,
    pub arrow_fill: Color,
    pub arrow_border: Color,
    pub radius_px: u16,
    pub pad_px: u16,
    pub shadow_offset_px: u8,
}

/// <summary>語義徽章、標籤與 Callout 橫幅之 0GC 解析樣式（保證 WCAG ≥ 4.5:1）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssembledBadgeStyle {
    pub environment_revision: bricks_tokens::EnvironmentRevision,
    pub tone: SemanticTone,
    pub background: Color,
    pub foreground: Color,
    pub border: Color,
    pub radius_px: u16,
}

/// <summary>同一快照產出的元件樣式集合，含環境版次供一致性核對（INV-24）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssembledStyle {
    pub environment_revision: bricks_tokens::EnvironmentRevision,
    pub archetype: StyleArchetype,
    pub surface_style: SurfaceStyle,
    pub background: Option<BackgroundSpec>,
    pub border_width_px: u8,
    pub shadow_offset_px: u8,
    pub glow_intensity_pct: u8,
    pub palette: SemanticPalette,
    pub radius: RadiusTokens,
    pub spacing: SpacingTokens,
    pub button: AssembledButtonStyle,
    pub field: AssembledFieldStyle,
}
