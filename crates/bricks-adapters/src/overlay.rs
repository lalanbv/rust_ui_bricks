//! 跨容器呈現只讀取來源作用域的已發布樣式。允許的選項無法表示事件、層級或焦點屬性。
use bricks_behavior::{
    OverlayKind,
    overlay::dialog::{DialogTicket, OverlayStack, Route},
};
pub use bricks_resolve::{AssembledOverlayStyle, ResolvedScope};
use bricks_tokens::{
    AppearanceInput, BricksError, Color, GeometryRevision, LayoutRevision, MotionPreset, MotionSpec,
};

#[derive(Clone, Copy, Debug, Default)]
struct Recipe {
    surface: bool,
    padding: Option<u16>,
    arrow: bool,
    focus: bool,
    hover: bool,
    shadow: Option<u8>,
    motion: Option<u16>,
}

/// <summary>每個來源各持有一組獨立配方。修改內距後，宿主應推進對應元件的幾何版次。</summary>
#[derive(Clone, Copy, Debug, Default)]
pub struct OverlayRecipes {
    entries: [Recipe; 5],
}

impl OverlayRecipes {
    /// <summary>外觀輸入嚴格採用語義表面和有界內距。返回是否確實改變尺寸，拒絕項不影響原值。</summary>
    pub fn set(&mut self, kind: OverlayKind, name: &str, value: u16) -> Result<bool, BricksError> {
        let recipe = &mut self.entries[kind as usize];
        match name {
            "surface" if value <= 1 => {
                recipe.surface = value == 1;
                Ok(false)
            }
            "padding" if (2..=48).contains(&value) => {
                Ok(recipe.padding.replace(value) != Some(value))
            }
            "arrow" | "focus-ring" | "hover" if value <= 1 => {
                match name {
                    "arrow" => recipe.arrow = value == 1,
                    "focus-ring" => recipe.focus = value == 1,
                    _ => recipe.hover = value == 1,
                }
                Ok(false)
            }
            "shadow" if value <= 32 => {
                recipe.shadow = Some(value as u8);
                Ok(false)
            }
            "motion-percent" if value <= 200 => {
                recipe.motion = Some(value);
                Ok(false)
            }
            _ => Err(BricksError::invalid("overlay.appearance")),
        }
    }

    /// <summary>拒絕借用掛載容器的品牌。箭頭、底色和文字由同一份色盤組裝。</summary>
    pub fn resolve(
        &self,
        route: Route,
        scope: &ResolvedScope,
        appearance: AppearanceInput,
    ) -> Result<AssembledOverlayStyle, BricksError> {
        if scope.scope_id != route.scope || !appearance.revision.is_valid() {
            return Err(BricksError::stale("overlay.scope"));
        }
        let recipe = self.entries[route.kind as usize];
        let mut style = scope.styles(appearance).overlay();
        if recipe.surface {
            style.panel_background = scope.palette(appearance.mode).surface;
            style.arrow_fill = style.panel_background;
        }
        if let Some(pad) = recipe.padding {
            style.pad_px = pad;
        }
        let palette = scope.palette(appearance.mode);
        if recipe.arrow {
            style.arrow_fill = palette.accent;
            style.arrow_border = palette.accent;
        }
        if let Some(shadow) = recipe.shadow.filter(|_| !appearance.forced_colors) {
            style.shadow_offset_px = shadow;
        }
        if appearance.high_contrast || appearance.forced_colors {
            style.border = palette.text;
            style.arrow_border = palette.text;
        }
        Ok(style)
    }
}

pub use crate::RecipeError;

/// <summary>同一輪環境。實際字型或替代字型度量改變時，由宿主推進字型版次。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayEnvironment {
    pub appearance: AppearanceInput,
    pub font: LayoutRevision,
    pub hovered: bool,
}

/// <summary>每個開啟世代保留一份，繪製和量測沿用同一個來源。舊世代不可更新重開後的視窗。</summary>
#[derive(Debug, PartialEq, Eq)]
pub struct OverlayFrame {
    ticket: DialogTicket,
    environment: OverlayEnvironment,
    panel: AssembledOverlayStyle,
    focus_ring: Color,
    duration_ms: u16,
}

impl OverlayRecipes {
    /// <summary>整批驗證完才公布，八個欄位以上直接拒絕。拒絕時保留先前已生效的樣式。</summary>
    pub fn apply(&mut self, kind: OverlayKind, fields: &[(&str, u16)]) -> Result<(), RecipeError> {
        crate::apply_recipe(self, fields, 7, |next, name, value| {
            next.set(kind, name, value).map(|_| ())
        })
    }

    /// <summary>僅從仍有效的來源路由取得樣式。外觀可選擇色盤角色，沒有能寫入操作政策的欄位。</summary>
    pub fn frame<T: Copy, const N: usize>(
        &self,
        stack: &OverlayStack<T, N>,
        ticket: DialogTicket,
        scope: &ResolvedScope,
        environment: OverlayEnvironment,
    ) -> Result<OverlayFrame, BricksError> {
        if !environment.font.is_valid() || stack.geometry(ticket).is_none() {
            return Err(BricksError::stale("overlay.frame"));
        }
        let route = stack
            .route(ticket)
            .ok_or_else(|| BricksError::stale("overlay.route"))?;
        let recipe = self.entries[route.kind as usize];
        let appearance = environment.appearance;
        let mut panel = self.resolve(route, scope, appearance)?;
        let palette = scope.palette(appearance.mode);
        if recipe.hover && environment.hovered && !appearance.forced_colors {
            panel.panel_background = palette.chosen_subtle;
            if !recipe.arrow {
                panel.arrow_fill = panel.panel_background;
            }
        }
        let focus_ring = if recipe.focus || appearance.high_contrast || appearance.forced_colors {
            palette.text
        } else {
            palette.accent
        };
        let duration = MotionSpec::for_preset(MotionPreset::Overlay)
            .effective_duration_ms(appearance.reduced_motion);
        let duration_ms =
            (u32::from(duration) * u32::from(recipe.motion.unwrap_or(100)) / 100) as u16;
        Ok(OverlayFrame {
            ticket,
            environment,
            panel,
            focus_ring,
            duration_ms,
        })
    }
}

impl OverlayFrame {
    /// <summary>同一筆公用樣式供面板、箭頭與透明遮罩使用。</summary>
    pub const fn panel(&self) -> AssembledOverlayStyle {
        self.panel
    }
    /// <summary>只提供焦點環顏色，是否繪出仍以宿主的鍵盤焦點為準。</summary>
    pub const fn focus_ring(&self) -> Color {
        self.focus_ring
    }
    /// <summary>減少動效時不等待非必要動畫。</summary>
    pub const fn duration_ms(&self) -> u16 {
        self.duration_ms
    }

    /// <summary>只在尺寸相關輸入改變時推進一次幾何。更新失敗既不替換外觀，也不放行舊定位。</summary>
    pub fn refresh<T: Copy, const N: usize>(
        &mut self,
        stack: &mut OverlayStack<T, N>,
        recipes: &OverlayRecipes,
        scope: &ResolvedScope,
        environment: OverlayEnvironment,
    ) -> Result<GeometryRevision, BricksError> {
        let previous = self.environment.appearance;
        let incoming = environment.appearance;
        if incoming.revision < previous.revision
            || environment.font < self.environment.font
            || (incoming.revision == previous.revision && incoming != previous)
        {
            return Err(BricksError::stale("overlay.environment"));
        }
        let next = recipes.frame(stack, self.ticket, scope, environment)?;
        let mut revision = stack
            .geometry(self.ticket)
            .ok_or_else(|| BricksError::stale("overlay.closed"))?;
        if next.panel.pad_px != self.panel.pad_px
            || environment.font != self.environment.font
            || previous.direction != incoming.direction
            || previous.normalized_scale_percent() != incoming.normalized_scale_percent()
        {
            // 有效版次至多為 u64::MAX - 1。保留值不核發，亦不將溢位重置成第一版。
            revision = GeometryRevision::from_raw(revision.raw() + 1)
                .ok_or_else(|| BricksError::quota("overlay.geometry"))?;
            if !stack.advance_geometry(self.ticket, revision) {
                return Err(BricksError::stale("overlay.closed"));
            }
        }
        *self = next;
        Ok(revision)
    }
}
