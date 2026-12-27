//! 跨容器呈現只讀取來源作用域的已發布樣式。允許的選項無法表示事件、層級或焦點屬性。
use bricks_behavior::{OverlayKind, overlay::dialog::Route};
use bricks_resolve::{AssembledOverlayStyle, ResolvedScope};
use bricks_tokens::{AppearanceInput, BricksError};

#[derive(Clone, Copy, Debug, Default)]
struct Recipe {
    surface: bool,
    padding: Option<u16>,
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
        Ok(style)
    }
}
