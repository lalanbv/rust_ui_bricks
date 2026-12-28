//! 字型與圖示的本機核准索引。呼叫端先完成解碼與授權審查，主題檔只含識別和摘要。
use crate::{
    Decimal, Sha256,
    declarations::{Object, array, get, object, require, string},
    json::{JsonVal, parse_asset_index},
};
use bricks_tokens::BricksError;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::Arc,
};

type Result<T> = std::result::Result<T, BricksError>;
const INDEX_LIMIT: usize = 16384;
const PAYLOAD_LIMIT: usize = 32 * 1024 * 1024;
const KINDS: [(AssetKind, &str); 2] = [(AssetKind::Font, "fonts"), (AssetKind::Icon, "icons")];

/// <summary>同名圖示與字型不得互換。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetKind {
    Font,
    Icon,
}

/// <summary>宿主明確核准且已驗證格式的位元組。此表必須獨立於待驗證的索引。</summary>
#[derive(Clone)]
pub struct AssetInput<'a> {
    pub kind: AssetKind,
    pub key: &'a str,
    pub format: &'a str,
    pub license: &'a str,
    pub source: &'a str,
    pub bytes: Arc<[u8]>,
}
impl fmt::Debug for AssetInput<'_> {
    /// <summary>診斷不輸出字型、圖片位元組或來源。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AssetInput")
            .field("kind", &self.kind)
            .field("length", &self.bytes.len())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Reference {
    key: String,
    hash: String,
}
#[derive(Clone, PartialEq, Eq)]
struct Entry {
    hash: String,
    bytes: Arc<[u8]>,
    fallback: Vec<Reference>,
    metadata: String,
}

/// <summary>只讀資源表，查詢不讀檔、不解碼、不複製內容，部署時由宿主設定總位元組預算。</summary>
#[derive(Clone, Default, PartialEq, Eq)]
pub struct AssetCatalog {
    entries: [BTreeMap<String, Entry>; 2],
}
impl fmt::Debug for AssetCatalog {
    /// <summary>只報告筆數，不外洩位元組或內部資源鍵。</summary>
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AssetCatalog")
            .field("fonts", &self.entries[0].len())
            .field("icons", &self.entries[1].len())
            .finish()
    }
}

/// <summary>標籤只允許專案內的簡短識別，拒絕網址、路徑和內嵌內容。</summary>
fn tag(v: &JsonVal) -> Result<&str> {
    let s = string(v)?;
    if s.is_empty()
        || s.len() > 128
        || !s.as_bytes()[0].is_ascii_alphanumeric()
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
    {
        return Err(BricksError::resource("assets.tag"));
    }
    Ok(s)
}

/// <summary>摘要必須是完整小寫十六進位字串，不接受前綴。</summary>
fn reference(obj: &Object) -> Result<Reference> {
    let key = tag(require(obj, "key")?)?;
    let hash = string(require(obj, "sha256")?)?;
    if hash.len() != 64
        || !hash
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    {
        return Err(BricksError::resource("assets.digest"));
    }
    Ok(Reference {
        key: key.to_owned(),
        hash: hash.to_owned(),
    })
}
/// <summary>同一清單不接受重複鍵，保留後備順序。</summary>
fn references(value: &JsonVal, max: usize) -> Result<Vec<Reference>> {
    let list = array(value)?;
    if list.len() > max {
        return Err(BricksError::limit_exceeded("assets.references"));
    }
    let mut seen = BTreeSet::new();
    let mut refs = Vec::with_capacity(list.len());
    for v in list {
        let item = reference(object(v, &["key", "sha256"])?)?;
        if !seen.insert(item.key.clone()) {
            return Err(BricksError::resource("assets.duplicate"));
        }
        refs.push(item);
    }
    Ok(refs)
}

/// <summary>圖示座標使用與主題共用的十進位規則，寬高必須為正。</summary>
fn dimension(v: &JsonVal, positive: bool) -> Result<()> {
    let fields = object(v, &["mantissa", "scale"])?;
    let (JsonVal::Int(n), JsonVal::Int(scale)) =
        (require(fields, "mantissa")?, require(fields, "scale")?)
    else {
        return Err(BricksError::resource("assets.decimal"));
    };
    let value = Decimal::new(
        *n,
        u8::try_from(*scale).map_err(|_| BricksError::resource("assets.decimal"))?,
    )?;
    if positive && value.mantissa() <= 0 {
        return Err(BricksError::resource("assets.size"));
    }
    Ok(())
}

/// <summary>圖示只收已核准的點陣結果，向量須先由宿主原生解碼器驗證。字型能力標籤不可重複。</summary>
fn validate_metadata(kind: AssetKind, obj: &Object, format: &str) -> Result<()> {
    match kind {
        AssetKind::Font if matches!(format, "ttf" | "otf") => {
            for name in ["scripts", "features"] {
                if let Some(v) = get(obj, name) {
                    let items = array(v)?;
                    if items.len() > 64 {
                        return Err(BricksError::limit_exceeded("assets.tags"));
                    }
                    let mut seen = BTreeSet::new();
                    for item in items {
                        let t = tag(item)?;
                        if t.len() != 4
                            || !t.bytes().all(|b| b.is_ascii_alphanumeric())
                            || !seen.insert(t)
                        {
                            return Err(BricksError::resource("assets.font_tag"));
                        }
                    }
                }
            }
        }
        AssetKind::Icon if format == "png" => {
            let bounds = object(require(obj, "viewBox")?, &["x", "y", "width", "height"])?;
            for key in ["x", "y", "width", "height"] {
                dimension(require(bounds, key)?, matches!(key, "width" | "height"))?;
            }
            if !matches!(string(require(obj, "direction")?)?, "fixed" | "mirror-rtl") {
                return Err(BricksError::resource("assets.direction"));
            }
            if let Some(n) = get(obj, "logicalSize") {
                dimension(n, true)?;
            }
        }
        _ => return Err(BricksError::capability("assets.format")),
    }
    Ok(())
}

/// <summary>每次命中都重新比對引用摘要，包含已被另一條鏈走訪的目標。</summary>
fn checked<'a>(map: &'a BTreeMap<String, Entry>, r: &Reference) -> Result<&'a Entry> {
    let entry = map
        .get(&r.key)
        .ok_or_else(|| BricksError::resource("assets.approval"))?;
    if r.hash != entry.hash {
        return Err(BricksError::resource("assets.digest"));
    }
    Ok(entry)
}

/// <summary>用明確上限與已算出的最長距離驗證所有後備邊，避免共享子樹重複展開。</summary>
fn height<'a>(
    key: &'a str,
    map: &'a BTreeMap<String, Entry>,
    done: &mut BTreeMap<&'a str, usize>,
    visiting: &mut BTreeSet<&'a str>,
) -> Result<usize> {
    if let Some(&distance) = done.get(key) {
        return Ok(distance);
    }
    if !visiting.insert(key) {
        return Err(BricksError::resource("assets.cycle"));
    }
    if visiting.len() > 9 {
        return Err(BricksError::limit_exceeded("assets.depth"));
    }
    let mut depth = 0;
    for edge in &map[key].fallback {
        checked(map, edge)?;
        depth = depth.max(1 + height(&edge.key, map, done, visiting)?);
    }
    if depth > 8 {
        return Err(BricksError::limit_exceeded("assets.depth"));
    }
    visiting.remove(key);
    done.insert(key, depth);
    Ok(depth)
}

impl AssetCatalog {
    /// <summary>依種類、鍵、格式、來源、授權及實際內容核對獨立核准清單，完整成功才回傳。</summary>
    pub fn verify(raw: &[u8], approved: &[AssetInput<'_>], budget: usize) -> Result<Self> {
        if approved.len() > INDEX_LIMIT {
            return Err(BricksError::limit_exceeded("assets.count"));
        }
        let root = parse_asset_index(raw)?;
        let top = object(
            &root,
            &["format", "formatVersion", "fonts", "icons", "options"],
        )?;
        if string(require(top, "format")?)? != "bricks-assets"
            || require(top, "formatVersion")? != &JsonVal::Int(1)
            || get(top, "options").is_some_and(|v| !matches!(v, JsonVal::Object(_)))
        {
            return Err(BricksError::format("assets.header"));
        }
        let mut trusted = BTreeMap::new();
        for input in approved {
            if trusted.insert((input.kind, input.key), input).is_some() {
                return Err(BricksError::resource("assets.duplicate"));
            }
        }
        let mut result = Self::default();
        let mut remaining = budget;
        let mut count = 0;
        for (kind, field) in KINDS {
            let entries = array(require(top, field)?)?;
            count += entries.len();
            if count > INDEX_LIMIT {
                return Err(BricksError::limit_exceeded("assets.count"));
            }
            let map = &mut result.entries[kind as usize];
            for v in entries {
                let obj = object(
                    v,
                    match kind {
                        AssetKind::Font => &[
                            "key",
                            "sha256",
                            "format",
                            "license",
                            "source",
                            "substitutionAllowed",
                            "fallback",
                            "scripts",
                            "features",
                        ],
                        AssetKind::Icon => &[
                            "key",
                            "sha256",
                            "format",
                            "license",
                            "source",
                            "substitutionAllowed",
                            "fallback",
                            "direction",
                            "viewBox",
                            "logicalSize",
                        ],
                    },
                )?;
                let r = reference(obj)?;
                if map.contains_key(&r.key) {
                    return Err(BricksError::resource("assets.duplicate"));
                }
                let input = trusted
                    .get(&(kind, r.key.as_str()))
                    .ok_or_else(|| BricksError::resource("assets.approval"))?;
                if tag(require(obj, "license")?)? != input.license
                    || tag(require(obj, "source")?)? != input.source
                    || tag(require(obj, "format")?)? != input.format
                {
                    return Err(BricksError::resource("assets.approval"));
                }
                validate_metadata(kind, obj, input.format)?;
                let fallback = references(require(obj, "fallback")?, 8)?;
                let JsonVal::Bool(allow) = require(obj, "substitutionAllowed")? else {
                    return Err(BricksError::resource("assets.substitution"));
                };
                if !*allow && !fallback.is_empty() {
                    return Err(BricksError::resource("assets.substitution"));
                }
                let len = input.bytes.len();
                if len == 0 || len > PAYLOAD_LIMIT || len > remaining {
                    return Err(BricksError::limit_exceeded("assets.budget"));
                }
                remaining -= len;
                if Sha256::to_hex(&Sha256::digest(&input.bytes)) != r.hash {
                    return Err(BricksError::resource("assets.digest"));
                }
                let bytes = input.bytes.clone();
                map.insert(
                    r.key,
                    Entry {
                        hash: r.hash,
                        bytes,
                        fallback,
                        metadata: crate::snapshot::canonicalize_json(v),
                    },
                );
            }
            let mut done = BTreeMap::new();
            let mut visiting = BTreeSet::new();
            for key in map.keys() {
                height(key, map, &mut done, &mut visiting)?;
            }
        }
        Ok(result)
    }

    /// <summary>保存主題直接引用和可達後備資產。拒絕未核准引用，快照不保留整個來源套件。</summary>
    pub(crate) fn select(&self, value: &JsonVal) -> Result<Self> {
        let fields = object(value, &["fonts", "icons"])?;
        let mut selected = Self::default();
        let mut count = 0;
        let mut remaining = 512;
        for (kind, field) in KINDS {
            let Some(list) = get(fields, field) else {
                continue;
            };
            let roots = references(list, remaining)?;
            remaining -= roots.len();
            let mut pending = roots.iter().collect::<Vec<_>>();
            let map = &self.entries[kind as usize];
            let out = &mut selected.entries[kind as usize];
            while let Some(r) = pending.pop() {
                let entry = checked(map, r)?;
                if out.contains_key(&r.key) {
                    continue;
                }
                count += 1;
                if count > 4096 {
                    return Err(BricksError::limit_exceeded("assets.closure"));
                }
                out.insert(r.key.clone(), entry.clone());
                pending.extend(&entry.fallback);
            }
        }
        Ok(selected)
    }
    /// <summary>直接借用已核准的位元組，生命週期與快照相同。</summary>
    pub fn bytes(&self, kind: AssetKind, key: &str) -> Option<&[u8]> {
        self.entries[kind as usize]
            .get(key)
            .map(|e| e.bytes.as_ref())
    }
    /// <summary>保留明示的後備順序，由宿主回報是否實際替代。</summary>
    pub fn fallbacks(&self, kind: AssetKind, key: &str) -> impl Iterator<Item = &str> {
        self.entries[kind as usize]
            .get(key)
            .into_iter()
            .flat_map(|e| e.fallback.iter().map(|r| r.key.as_str()))
    }
}
