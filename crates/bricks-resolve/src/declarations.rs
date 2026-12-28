//! 分層主題只在載入時解析。繪製端保留每個作用域固定大小的最終配色。
use crate::json::{JsonVal, is_valid_theme_id, parse_opaque_hex};
use crate::{
    AssembledButtonStyle, ComponentVariant as Variant, MAX_SCOPES, OverrideOp, ResolvedScope,
    ScopeNode, StyleQuery, WidgetKind,
};
use bricks_tokens::{
    AppearanceInput, BrandPreset, BricksError, Color, ContrastThreshold, EnvironmentRevision,
    ScopeId, SemanticPalette, ThemeMode, auto_foreground,
};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, BricksError>;
pub(crate) type Object = [(String, JsonVal)];

/// <summary>以借用方式檢查物件與合法鍵，禁止把未識別的欄位當成有效宣告。</summary>
pub(crate) fn object<'a>(v: &'a JsonVal, allowed: &[&str]) -> Result<&'a Object> {
    let JsonVal::Object(fields) = v else {
        return Err(BricksError::format("theme.object"));
    };
    if fields.iter().any(|(k, _)| !allowed.contains(&k.as_str())) {
        return Err(BricksError::format("theme.unknown_field"));
    }
    Ok(fields)
}
/// <summary>取得已通過重複鍵檢查的欄位。</summary>
pub(crate) fn get<'a>(obj: &'a Object, k: &str) -> Option<&'a JsonVal> {
    obj.iter().find(|(name, _)| name == k).map(|(_, v)| v)
}
/// <summary>必要欄位不得省略或由其他模式猜值。</summary>
pub(crate) fn require<'a>(obj: &'a Object, k: &str) -> Result<&'a JsonVal> {
    get(obj, k).ok_or_else(|| BricksError::format("theme.missing_field"))
}
/// <summary>嚴格區分字串與其他型別。</summary>
pub(crate) fn string(v: &JsonVal) -> Result<&str> {
    match v {
        JsonVal::Str(s) => Ok(s),
        _ => Err(BricksError::format("theme.string")),
    }
}
/// <summary>只接受陣列，保留後備順序。</summary>
pub(crate) fn array(v: &JsonVal) -> Result<&[JsonVal]> {
    match v {
        JsonVal::Array(a) => Ok(a),
        _ => Err(BricksError::format("theme.array")),
    }
}

const VARIANTS: [Variant; 5] = [
    Variant::Primary,
    Variant::Soft,
    Variant::Secondary,
    Variant::Quiet,
    Variant::Danger,
];

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Paint {
    background: Option<Color>,
    foreground: Option<Color>,
}

/// <summary>文字和背景以模式、變體、懸停索引，查詢不複製或配置宣告樹。</summary>
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct ButtonPaints([[[Paint; 2]; 5]; 2]);

impl ButtonPaints {
    /// <summary>強制色與停用狀態保留宿主配方。一般按鈕只取編譯時驗證過的顏色。</summary>
    pub(crate) fn paint(
        &self,
        appearance: AppearanceInput,
        q: StyleQuery,
        mut result: AssembledButtonStyle,
    ) -> AssembledButtonStyle {
        if q.widget == WidgetKind::Button && !q.disabled && !appearance.forced_colors {
            let paint = self.0[usize::from(appearance.mode == ThemeMode::Dark)][q.variant as usize]
                [usize::from(q.hovered)];
            if let Some(bg) = paint.background {
                result.background = bg;
            }
            if let Some(fg) = paint.foreground {
                result.foreground = fg;
            }
        }
        result
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    Seed,
    Background,
    Foreground,
    Hover,
    Press,
}
impl Role {
    /// <summary>僅允許已登記的同模式基礎值及語義值。</summary>
    fn parse(layer: &str, key: &str) -> Result<Self> {
        match (layer, key) {
            ("base", "brand.primary") => Ok(Self::Seed),
            ("semantic", "primary.background") => Ok(Self::Background),
            ("semantic", "primary.foreground") => Ok(Self::Foreground),
            ("semantic", "primary.hover") => Ok(Self::Hover),
            ("semantic", "primary.press") => Ok(Self::Press),
            _ => Err(BricksError::format("theme.reference_target")),
        }
    }

    /// <summary>在目標模式取預設值，不得借用另一模式的結果。</summary>
    fn color(self, p: &SemanticPalette) -> Color {
        match self {
            Self::Seed | Self::Background => p.accent,
            Self::Foreground => p.on_accent,
            Self::Hover => p.accent_hover,
            Self::Press => p.accent_press,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Value {
    Literal(Color),
    Ref(Role),
}
type Rule = OverrideOp<Value>;

/// <summary>依變體、狀態特異度排序，未指定條件的樣式先套用。</summary>
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Selector {
    variant: Option<usize>,
    hover: bool,
}

impl Selector {
    /// <summary>尚未登記的選擇條件必須拒絕，避免意外套用成無條件樣式。</summary>
    fn parse(v: &JsonVal) -> Result<Self> {
        let fields = object(v, &["variant", "states"])?;
        let variant = match get(fields, "variant") {
            Some(v) => Some(match string(v)? {
                "primary" => Variant::Primary,
                "secondary" => Variant::Secondary,
                "soft" => Variant::Soft,
                "quiet" => Variant::Quiet,
                "danger" => Variant::Danger,
                _ => return Err(BricksError::format("theme.variant")),
            } as usize),
            None => None,
        };
        let hover = match get(fields, "states") {
            Some(v) => match array(v)? {
                [] => false,
                [JsonVal::Str(s)] if s == "hover" => true,
                _ => return Err(BricksError::format("theme.states")),
            },
            None => false,
        };
        Ok(Self { variant, hover })
    }
}

/// <summary>每條宣告只能有一個操作。基礎值不得建立反向引用。</summary>
fn declaration(v: &JsonVal, root: bool, layer: &str) -> Result<(Selector, Rule)> {
    let fields = object(v, &["when", "set", "inherit", "reset"])?;
    let when = get(fields, "when");
    if fields.len() != 1 + usize::from(when.is_some()) {
        return Err(BricksError::format("theme.operation"));
    }
    let selector = match when {
        Some(w) if matches!(layer, "parts" | "components") => Selector::parse(w)?,
        Some(_) => return Err(BricksError::format("theme.selector_layer")),
        None => Selector::default(),
    };
    let op = if let Some(set) = get(fields, "set") {
        let typed = object(set, &["color", "ref"])?;
        let [(key, value)] = typed else {
            return Err(BricksError::format("theme.typed_value"));
        };
        let s = string(value)?;
        OverrideOp::Set(if key == "color" {
            Value::Literal(parse_opaque_hex(s)?)
        } else {
            if layer == "base" {
                return Err(BricksError::format("theme.reference_target"));
            }
            let (l, k) = s
                .split_once('.')
                .ok_or_else(|| BricksError::format("theme.reference_target"))?;
            Value::Ref(Role::parse(l, k)?)
        })
    } else if let Some(reset) = get(fields, "reset") {
        object(reset, &[])?;
        OverrideOp::Reset
    } else {
        object(require(fields, "inherit")?, &[])?;
        if root {
            return Err(BricksError::format("theme.root_inherit"));
        }
        OverrideOp::Inherit
    };
    Ok((selector, op))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Channel {
    Background,
    Foreground,
}
type PaintRules = BTreeMap<(Channel, Selector), Rule>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Layer {
    roles: BTreeMap<Role, Rule>,
    components: PaintRules,
    parts: PaintRules,
}
impl Layer {
    /// <summary>在每個模式獨立檢查位址與選擇器。相同規則即使文字順序不同也只能出現一次。</summary>
    fn parse(value: &JsonVal, root: bool, total: &mut usize) -> Result<Self> {
        let mut layer = Self::default();
        for (name, table) in object(value, &["base", "semantic", "components", "parts"])? {
            let JsonVal::Object(entries) = table else {
                return Err(BricksError::format("theme.table"));
            };
            for (addr, v) in entries {
                let items = match v {
                    JsonVal::Array(a) if !a.is_empty() => a.as_slice(),
                    _ => std::slice::from_ref(v),
                };
                *total += items.len();
                if *total > 65536 {
                    return Err(BricksError::limit_exceeded("theme.declaration_limit"));
                }
                for item in items {
                    let (sel, op) = declaration(item, root, name)?;
                    let old = match name.as_str() {
                        "base" | "semantic" => layer.roles.insert(Role::parse(name, addr)?, op),
                        target => {
                            let (rules, channel) = match (target, addr.as_str()) {
                                ("components", "button.background") => {
                                    (&mut layer.components, Channel::Background)
                                }
                                ("components", "button.foreground") => {
                                    (&mut layer.components, Channel::Foreground)
                                }
                                ("parts", "button.root.background") => {
                                    (&mut layer.parts, Channel::Background)
                                }
                                ("parts", "button.root.foreground") => {
                                    (&mut layer.parts, Channel::Foreground)
                                }
                                _ => return Err(BricksError::capability("theme.part_address")),
                            };
                            rules.insert((channel, sel), op)
                        }
                    };
                    if old.is_some() {
                        return Err(BricksError::format("theme.duplicate_selector"));
                    }
                }
            }
        }
        Ok(layer)
    }
    /// <summary>兩個模式一併編譯，避免切換才出現錯誤。</summary>
    fn pair(v: &JsonVal, root: bool, count: &mut usize) -> Result<[Self; 2]> {
        let obj = object(v, &["light", "dark"])?;
        Ok([
            Self::parse(require(obj, "light")?, root, count)?,
            Self::parse(require(obj, "dark")?, root, count)?,
        ])
    }
}

/// <summary>保留正規來源及型別化規則，按識別排序分配穩定的數字作用域。</summary>
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeDeclarations {
    fields: String,
    names: BTreeMap<String, ScopeId>,
    nodes: Vec<ScopeNode>,
    layers: Vec<[Layer; 2]>,
    pub(crate) assets: Option<std::sync::Arc<crate::AssetCatalog>>,
}

impl ThemeDeclarations {
    /// <summary>讓使用端透過檔內名稱取得查詢識別。隱含根使用 None。</summary>
    pub fn scope_id(&self, name: &str) -> Option<ScopeId> {
        self.names.get(name).copied()
    }

    /// <summary>只輸出已驗證的擴充欄位，主題識別仍由呼叫端指定。</summary>
    pub(crate) fn fields(&self) -> &str {
        &self.fields
    }

    /// <summary>先登記全部識別再連接父鏈，允許先寫子層。作用域循環交給共用編譯器檢查。</summary>
    pub(crate) fn parse(
        source: JsonVal,
        nodes: &mut Vec<ScopeNode>,
        catalog: &crate::AssetCatalog,
    ) -> Result<Self> {
        let top = object(&source, &["modes", "scopes", "resources"])?;
        let assets = get(top, "resources")
            .map(|value| catalog.select(value).map(std::sync::Arc::new))
            .transpose()?;
        let mut count = 0;
        let mut layers = vec![Layer::pair(require(top, "modes")?, true, &mut count)?];
        let mut sorted = BTreeMap::new();
        if let Some(v) = get(top, "scopes") {
            let scopes = array(v)?;
            if scopes.len() >= MAX_SCOPES {
                return Err(BricksError::limit_exceeded("scope.limit_exceeded"));
            }
            for node in scopes {
                let record = object(node, &["id", "parent", "modes"])?;
                let id = string(require(record, "id")?)?;
                if !is_valid_theme_id(id) || id == "root" {
                    return Err(BricksError::format("scope.invalid_id"));
                }
                if sorted.insert(id, record).is_some() {
                    return Err(BricksError::invalid("scope.duplicate_id"));
                }
            }
        }
        let mut names = BTreeMap::new();
        for (index, &name) in sorted.keys().enumerate() {
            names.insert(name.to_string(), ScopeId::try_from(index as u64 + 1)?);
        }
        for (name, node) in sorted {
            let parent = match string(require(node, "parent")?)? {
                "root" => None,
                other => Some(
                    *names
                        .get(other)
                        .ok_or_else(|| BricksError::invalid("scope.missing_parent"))?,
                ),
            };
            nodes.push(ScopeNode {
                id: names[name],
                parent,
                overrides: Default::default(),
            });
            layers.push(Layer::pair(require(node, "modes")?, false, &mut count)?);
        }
        let canonical = crate::snapshot::canonicalize_json(&source);
        let fields = canonical
            .trim()
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .ok_or_else(|| BricksError::format("theme.object"))?
            .to_owned();
        Ok(Self {
            fields,
            assets,
            names,
            nodes: nodes.clone(),
            layers,
        })
    }

    /// <summary>先驗證公開規格的作用域未被呼叫端移除或改號，才能按已驗證的父鏈索引取值。</summary>
    pub(crate) fn apply(
        &self,
        nodes: &[ScopeNode],
        root: &mut ResolvedScope,
        children: &mut [ResolvedScope],
    ) -> Result<()> {
        if nodes != self.nodes {
            return Err(BricksError::invalid("theme.scope_graph_changed"));
        }
        let mut chain = Vec::with_capacity(33);
        for (i, scope) in std::iter::once(root).chain(children).enumerate() {
            chain.clear();
            let mut index = i;
            while index > 0 {
                chain.push(&self.layers[index]);
                index = nodes[index - 1].parent.map_or(0, |id| id.raw() as usize);
            }
            chain.push(&self.layers[0]);
            chain.reverse();
            for (m, mode) in [ThemeMode::Light, ThemeMode::Dark].into_iter().enumerate() {
                let mut effective = BTreeMap::new();
                for layer in &chain {
                    for (&role, &op) in &layer[m].roles {
                        if op != OverrideOp::Inherit {
                            effective.insert(role, op);
                        }
                    }
                }
                let defaults = SemanticPalette::preset(BrandPreset::Blue, mode);
                let base = scope.palette(mode);
                let resolver = Resolver {
                    rules: &effective,
                    base,
                    defaults: &defaults,
                };
                let palette = SemanticPalette {
                    accent: resolver.role(Role::Background)?,
                    on_accent: resolver.role(Role::Foreground)?,
                    accent_hover: resolver.role(Role::Hover)?,
                    accent_press: resolver.role(Role::Press)?,
                    ..*base
                };
                palette.validate_contrast()?;
                let mut paints = [[Paint::default(); 2]; 5];
                // 在目標作用域重新解開父層的引用。部位覆寫的優先順序高於元件共用設定。
                for parts in [false, true] {
                    for layer in &chain {
                        let rules = if parts {
                            &layer[m].parts
                        } else {
                            &layer[m].components
                        };
                        for (&(channel, selector), &op) in rules {
                            let value = match op {
                                OverrideOp::Inherit => continue,
                                OverrideOp::Reset => None,
                                OverrideOp::Set(Value::Literal(color)) => Some(color),
                                OverrideOp::Set(Value::Ref(role)) => Some(resolver.role(role)?),
                            };
                            for (v, pair) in paints.iter_mut().enumerate() {
                                if selector.variant.is_some_and(|var| var != v) {
                                    continue;
                                }
                                for paint in &mut pair[usize::from(selector.hover)..] {
                                    match channel {
                                        Channel::Background => paint.background = value,
                                        Channel::Foreground => paint.foreground = value,
                                    }
                                }
                            }
                        }
                    }
                }
                match mode {
                    ThemeMode::Light => scope.light = palette,
                    ThemeMode::Dark => scope.dark = palette,
                }
                for pair in &mut paints {
                    for paint in pair {
                        if let Some(bg) = paint.background
                            && paint.foreground.is_none()
                        {
                            paint.foreground = auto_foreground(bg, ContrastThreshold::Text);
                        }
                    }
                }
                scope.button_parts.0[m] = paints;
                validate_buttons(scope, mode, m)?;
            }
        }
        Ok(())
    }
}

struct Resolver<'a> {
    rules: &'a BTreeMap<Role, Rule>,
    base: &'a SemanticPalette,
    defaults: &'a SemanticPalette,
}
impl Resolver<'_> {
    /// <summary>以位元集合追蹤本鏈已見角色。鏈長依邊數計算，沒有外部資料控制的遞迴。</summary>
    fn role(&self, mut role: Role) -> Result<Color> {
        let mut seen = 0u32;
        for _ in 0..=16 {
            let bit = 1u32 << (role as u8);
            if seen & bit != 0 {
                return Err(BricksError::format("theme.reference_cycle"));
            }
            seen |= bit;
            match self.rules.get(&role).copied().unwrap_or_default() {
                OverrideOp::Set(Value::Literal(c)) => return Ok(c),
                OverrideOp::Set(Value::Ref(next)) => role = next,
                OverrideOp::Reset => return Ok(role.color(self.defaults)),
                OverrideOp::Inherit
                    if role == Role::Background && self.rules.contains_key(&Role::Seed) =>
                {
                    role = Role::Seed
                }
                OverrideOp::Inherit => return Ok(role.color(self.base)),
            }
        }
        Err(BricksError::limit_exceeded("theme.reference_depth"))
    }
}

/// <summary>按實際組裝配方檢查每個受影響的前景／背景配對。忙碌與按下共用按鈕背景。</summary>
fn validate_buttons(scope: &ResolvedScope, mode: ThemeMode, m: usize) -> Result<()> {
    let mut appearance = AppearanceInput::default_light(EnvironmentRevision::try_from(1)?);
    appearance.mode = mode;
    for variant in VARIANTS {
        for hovered in [false, true] {
            let paint = scope.button_parts.0[m][variant as usize][usize::from(hovered)];
            if paint == Paint::default() {
                continue;
            }
            for mask in 0..8 {
                let mut q = StyleQuery::button(variant);
                q.hovered = hovered;
                q.pressed = mask & 1 != 0;
                q.selected = mask & 2 != 0;
                q.busy = mask & 4 != 0;
                let style = scope.styles(appearance).button(q);
                if style
                    .foreground
                    .meets_contrast_on(style.background, ContrastThreshold::Text)
                    != Some(true)
                {
                    return Err(BricksError::contrast("contrast.button_part"));
                }
            }
        }
    }
    Ok(())
}
