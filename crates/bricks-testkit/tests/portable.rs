//! 輕量元件的行為、樣式等價與自訂宿主擴充。獨立相依測試另見 hosts/verify_features.py。
use bricks_components::{
    BadgeSpec, ButtonSize, ButtonSpec, CardSpec, ChoiceSpec, Component, Interaction, SwitchSpec,
    TextFieldSpec, find_by_id,
    style::{AssembledBadgeStyle, ComponentVariant, ResolvedScope, StyleQuery, Styles},
    tokens::{
        ActionId, AppearanceInput, BrandPreset, BricksError, EnvironmentRevision, IdAllocator,
        MountId, SemanticTone, SurfaceStyle, ThemeMode,
    },
};
use bricks_resolve::{ResolvedSnapshot, ThemeSpec};

/// <summary>API-14。逐一比對全部品牌和明暗環境。直接取用內建色盤和完整主題的查詢結果必須相同。</summary>
#[test]
fn presets_match_published_styles() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut button = ButtonSpec::new(ids.next_id()?, ids.next_id()?, "儲存");
    let mut toggle = SwitchSpec::new(ids.next_id()?, "提醒", false);
    for brand in BrandPreset::ALL {
        let scope = ResolvedScope::preset(brand);
        let snapshot = ResolvedSnapshot::compile(&ThemeSpec {
            default_brand: brand,
            ..Default::default()
        })?;
        assert_eq!(scope, snapshot.root);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            for (high_contrast, forced_colors) in [(false, false), (true, false), (false, true)] {
                let env = AppearanceInput {
                    mode,
                    high_contrast,
                    forced_colors,
                    ..AppearanceInput::default_light(ids.next_id()?)
                };
                let styles = scope.styles(env);
                assert_eq!(styles.surface(), snapshot.query_surface(None, env));
                assert_eq!(styles.overlay(), snapshot.query_overlay(None, env));
                for tone in SemanticTone::ALL {
                    let badge = BadgeSpec::new("提示", tone);
                    assert_eq!(
                        badge.style(styles, Interaction::default()),
                        snapshot.query_badge(None, tone, env)
                    );
                }
                for checked in [true, false] {
                    toggle.checked = checked;
                    let plan = toggle.plan(styles, Interaction::default());
                    let control = snapshot.query_control(None, checked, false, false, env);
                    assert_eq!(plan.track, control.track_background);
                    assert!(
                        plan.thumb
                            .contrast_ratio(plan.track)
                            .is_some_and(|value| value >= 3.0),
                        "{brand:?} {mode:?} {checked}"
                    );
                    assert!(plan.change.is_some_and(|change| change.desired != checked
                        && ChoiceSpec::from(toggle).accepts(change)));
                }
                for variant in [
                    ComponentVariant::Primary,
                    ComponentVariant::Soft,
                    ComponentVariant::Secondary,
                    ComponentVariant::Quiet,
                    ComponentVariant::Danger,
                ] {
                    button.variant = variant;
                    for bits in 0u8..64 {
                        let state = Interaction {
                            hovered: bits & 1 != 0,
                            pressed: bits & 2 != 0,
                            focus_visible: bits & 4 != 0,
                            selected: bits & 8 != 0,
                            disabled: bits & 16 != 0,
                            busy: bits & 32 != 0,
                            ..Default::default()
                        };
                        let expected = snapshot.query_button(state.query(variant), env);
                        assert_eq!(button.style(styles, state), expected);
                    }
                }
            }
        }
    }
    Ok(())
}

/// <summary>父層停用、過期選擇、保留識別和忙碌狀態不得交付命令。</summary>
#[test]
fn actions_require_valid_current_state() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let scope = ResolvedScope::preset(BrandPreset::Frost);
    let styles = scope.styles(AppearanceInput::default_light(ids.next_id()?));
    let spec = ButtonSpec::new(ids.next_id()?, ids.next_id()?, "儲存");
    assert_eq!(spec.activation(), Some(spec.action));
    let focused = Interaction {
        focus_visible: true,
        hovered: true,
        ..Default::default()
    };
    for invalid in [
        ButtonSpec {
            mount: MountId::SENTINEL,
            ..spec
        },
        ButtonSpec {
            action: ActionId::INVALID,
            ..spec
        },
        ButtonSpec {
            disabled: true,
            ..spec
        },
        ButtonSpec {
            label: "　",
            ..spec
        },
    ] {
        assert!(invalid.activation().is_none());
        assert!(invalid.style(styles, focused).focus_ring.is_none());
    }
    let busy = ButtonSpec { busy: true, ..spec };
    assert!(busy.activation().is_none());
    assert!(busy.style(styles, focused).focus_ring.is_some());
    let heights = [ButtonSize::Sm, ButtonSize::Md, ButtonSize::Lg].map(|size| {
        ButtonSpec { size, ..spec }
            .style(styles, focused)
            .min_height_px
    });
    assert!(heights[0] < heights[1] && heights[1] < heights[2]);
    let mut toggle = SwitchSpec::new(ids.next_id()?, "提醒", false);
    let event = toggle
        .plan(styles, focused)
        .change
        .ok_or(BricksError::invalid("missing.intent"))?;
    let mut other = SwitchSpec::new(ids.next_id()?, "其他", false);
    assert!(!other.apply(event) && !other.checked);
    toggle.disabled = true;
    assert!(!toggle.apply(event) && !toggle.checked);
    toggle.disabled = false;
    assert!(toggle.apply(event) && toggle.checked);
    assert!(!toggle.apply(event) && toggle.checked);
    assert!(!ChoiceSpec::from(toggle).accepts(event));
    let blocked = toggle.plan(
        styles,
        Interaction {
            disabled: true,
            ..focused
        },
    );
    assert!(blocked.change.is_none() && blocked.focus.is_none());
    let waiting = Interaction {
        busy: true,
        ..focused
    };
    assert!(toggle.plan(styles, waiting).change.is_none());
    assert!(toggle.style(styles, waiting).focus_ring.is_none());
    for invalid in [
        SwitchSpec {
            mount: MountId::INVALID,
            ..toggle
        },
        SwitchSpec {
            label: "",
            ..toggle
        },
    ] {
        assert!(invalid.plan(styles, focused).change.is_none());
        assert!(invalid.style(styles, focused).focus_ring.is_none());
        assert!(ChoiceSpec::from(invalid).activate().is_none());
    }
    Ok(())
}

/// <summary>自訂元件只依賴公開介面，不必擴充內建列舉或安裝登錄器。</summary>
struct Status(bool);
impl Component for Status {
    const ID: &'static str = "example.status";
    type Style = AssembledBadgeStyle;
    /// <summary>自訂工作狀態沿用相同語義色。</summary>
    fn style(&self, styles: Styles<'_>, _: Interaction) -> Self::Style {
        styles.badge(if self.0 {
            SemanticTone::Success
        } else {
            SemanticTone::Warning
        })
    }
}

/// <summary>材質覆寫、錯誤與自訂狀態均只在作用域內生效。</summary>
#[test]
fn extensions_preserve_scope_and_accessibility() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let scope = ResolvedScope::preset(BrandPreset::Nordic);
    let revision: EnvironmentRevision = ids.next_id()?;
    let env = AppearanceInput::default_light(revision);
    let styles = scope.styles(env);
    let card = CardSpec {
        title: None,
        subtitle: None,
        scope: None,
        surface_override: Some(SurfaceStyle::Bento),
        interactive: false,
    };
    let idle = Interaction::default();
    assert_eq!(card.style(styles, idle).surface_style, SurfaceStyle::Bento);
    let forced = scope.styles(AppearanceInput {
        forced_colors: true,
        ..env
    });
    assert_eq!(card.style(forced, idle).surface_style, SurfaceStyle::Flat);
    assert_eq!(styles.surface().surface_style, SurfaceStyle::Clean);
    let field = TextFieldSpec {
        mount: ids.next_id()?,
        field: ids.next_id()?,
        label: "名稱",
        value: "",
        placeholder: "",
        error: Some("不可空白"),
        max_chars: None,
        readonly: false,
        disabled: false,
    };
    assert_eq!(
        field.style(styles, idle),
        styles.field(StyleQuery {
            invalid: true,
            ..StyleQuery::text_field()
        })
    );
    let badge = BadgeSpec {
        count: Some(0),
        dot_only: true,
        ..BadgeSpec::new("完成", SemanticTone::Success)
    };
    assert_eq!(badge.to_string(), "完成 0");
    assert_eq!(Status(true).style(styles, idle), badge.style(styles, idle));
    assert!(find_by_id(Status::ID).is_none());
    assert!(find_by_id(BadgeSpec::ID).is_some());
    Ok(())
}
