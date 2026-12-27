//! Design Tokens Community Group (DTCG) 2025.10 嚴格匯入器（規格 §13、TH-13）。
//!
//! 支援規則：
//! - 接受 `srgb` 色彩（`#RRGGBB`/`#RRGGBBAA`）與 `px` 長度（直接十進位文字轉 `Decimal`，不經 `f32`/`f64`）。
//! - 支援同檔同情境完整權杖引用 `{a.b.c}` 與最近父群組 `$type` 繼承。
//! - 嚴格拒絕 `rem`、`$extends`、跨檔 `$ref`、屬性引用、循環引用、不支援型別與目標衝突。

use std::collections::BTreeMap;

use bricks_tokens::{BricksError, Color};

use crate::decimal::Decimal;
use crate::json::{JsonVal, parse_strict_json_value};

const MAX_DTCG_BYTES: usize = 2 * 1024 * 1024;
const MAX_DTCG_DEPTH: usize = 64;
const MAX_REF_DEPTH: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DtcgValue {
    Color(Color),
    LengthPx(Decimal),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedDtcgTokens {
    pub tokens: BTreeMap<String, DtcgValue>,
}

#[derive(Clone, Debug)]
enum RawToken {
    Literal(DtcgValue),
    Ref {
        target: String,
        expected_type: Option<String>,
    },
}

/// <summary>嚴格匯入單一 DTCG 2025.10 JSON 檔並解析所有同檔引用。</summary>
pub fn import_dtcg_2025_10(raw: &[u8]) -> Result<ImportedDtcgTokens, BricksError> {
    let root = parse_strict_json_value(raw, MAX_DTCG_BYTES, MAX_DTCG_DEPTH)?;
    let JsonVal::Object(entries) = root else {
        return Err(BricksError::format("dtcg.root_must_be_object"));
    };

    struct WalkFrame {
        prefix: String,
        inherited_type: Option<String>,
        entries: Vec<(String, JsonVal)>,
    }
    let mut raw_tokens: BTreeMap<String, RawToken> = BTreeMap::new();
    let mut stack: Vec<WalkFrame> = vec![WalkFrame {
        prefix: String::new(),
        inherited_type: None,
        entries,
    }];

    while let Some(WalkFrame {
        prefix,
        inherited_type,
        entries: obj,
    }) = stack.pop()
    {
        let mut group_type = inherited_type.clone();
        let mut has_value = false;
        let mut token_val: Option<JsonVal> = None;
        let mut has_non_dollar_child = false;

        for (k, v) in &obj {
            match k.as_str() {
                "$extends" => return Err(BricksError::format("dtcg.extends_forbidden")),
                "$ref" => return Err(BricksError::format("dtcg.cross_file_ref_forbidden")),
                "$type" => {
                    let JsonVal::Str(t) = v else {
                        return Err(BricksError::format("dtcg.invalid_type_decl"));
                    };
                    if t != "color" && t != "dimension" {
                        return Err(BricksError::format("dtcg.unsupported_type"));
                    }
                    group_type = Some(t.clone());
                }
                "$value" => {
                    has_value = true;
                    token_val = Some(v.clone());
                }
                "$description" => {
                    if !matches!(v, JsonVal::Str(_)) {
                        return Err(BricksError::format("dtcg.invalid_description"));
                    }
                }
                other if other.starts_with('$') => {
                    return Err(BricksError::format("dtcg.unknown_dollar_field"));
                }
                _ => {
                    has_non_dollar_child = true;
                }
            }
        }

        if has_value {
            if prefix.is_empty() {
                return Err(BricksError::format("dtcg.root_cannot_be_token"));
            }
            if has_non_dollar_child {
                return Err(BricksError::format("dtcg.token_cannot_have_children"));
            }
            let val = token_val.ok_or_else(|| BricksError::format("dtcg.missing_value"))?;
            let parsed = parse_raw_token(&val, group_type.as_deref())?;
            if raw_tokens.insert(prefix.clone(), parsed).is_some() {
                return Err(BricksError::format("dtcg.duplicate_target"));
            }
            continue;
        }

        for (k, v) in obj {
            if k.starts_with('$') {
                continue;
            }
            if k.is_empty() || k.contains('.') || k.contains('{') || k.contains('}') {
                return Err(BricksError::format("dtcg.invalid_token_name"));
            }
            let JsonVal::Object(child_entries) = v else {
                return Err(BricksError::format("dtcg.non_object_group"));
            };
            let next_prefix = if prefix.is_empty() {
                k
            } else {
                format!("{prefix}.{k}")
            };
            stack.push(WalkFrame {
                prefix: next_prefix,
                inherited_type: group_type.clone(),
                entries: child_entries,
            });
        }
    }

    // 解析引用並檢查循環與型別相容
    let mut resolved = BTreeMap::new();
    for key in raw_tokens.keys() {
        let val = resolve_token(key, &raw_tokens)?;
        resolved.insert(key.clone(), val);
    }
    Ok(ImportedDtcgTokens { tokens: resolved })
}

fn parse_raw_token(val: &JsonVal, ty: Option<&str>) -> Result<RawToken, BricksError> {
    if let JsonVal::Str(s) = val
        && s.starts_with('{')
        && s.ends_with('}')
    {
        let inner = &s[1..s.len() - 1];
        if inner.is_empty()
            || inner.starts_with('.')
            || inner.ends_with('.')
            || inner.contains("..")
            || inner.contains('{')
            || inner.contains('}')
            || inner.contains('/')
            || inner.bytes().any(|b| b.is_ascii_whitespace())
        {
            return Err(BricksError::format("dtcg.invalid_reference"));
        }
        return Ok(RawToken::Ref {
            target: inner.to_owned(),
            expected_type: ty.map(ToOwned::to_owned),
        });
    }

    let Some(effective_ty) = ty else {
        return Err(BricksError::format("dtcg.missing_type"));
    };

    match effective_ty {
        "color" => match val {
            JsonVal::Str(hex) => {
                let c = Color::parse_hex(hex)
                    .ok_or_else(|| BricksError::format("dtcg.invalid_srgb_color"))?;
                Ok(RawToken::Literal(DtcgValue::Color(c)))
            }
            _ => Err(BricksError::format("dtcg.color_must_be_hex_string")),
        },
        "dimension" => match val {
            JsonVal::Str(s) => {
                if s.ends_with("rem") {
                    return Err(BricksError::format("dtcg.rem_forbidden"));
                }
                let Some(num_part) = s.strip_suffix("px") else {
                    return Err(BricksError::format("dtcg.dimension_must_be_px"));
                };
                let dec = Decimal::parse_decimal_str(num_part)?;
                Ok(RawToken::Literal(DtcgValue::LengthPx(dec)))
            }
            _ => Err(BricksError::format("dtcg.dimension_must_be_string")),
        },
        _ => Err(BricksError::format("dtcg.unsupported_type")),
    }
}

fn resolve_token(start: &str, map: &BTreeMap<String, RawToken>) -> Result<DtcgValue, BricksError> {
    let mut current = start;
    let mut expected: Option<&str> = None;
    let mut visited: Vec<&str> = Vec::with_capacity(MAX_REF_DEPTH + 1);

    loop {
        if visited.len() > MAX_REF_DEPTH {
            return Err(BricksError::format("dtcg.ref_chain_too_deep"));
        }
        if visited.contains(&current) {
            return Err(BricksError::format("dtcg.ref_cycle"));
        }
        visited.push(current);

        let tok = map
            .get(current)
            .ok_or_else(|| BricksError::format("dtcg.missing_ref_target"))?;
        match tok {
            RawToken::Literal(val) => {
                if let Some(exp) = expected {
                    let ok = matches!(
                        (exp, val),
                        ("color", DtcgValue::Color(_)) | ("dimension", DtcgValue::LengthPx(_))
                    );
                    if !ok {
                        return Err(BricksError::format("dtcg.ref_type_mismatch"));
                    }
                }
                return Ok(*val);
            }
            RawToken::Ref {
                target,
                expected_type,
            } => {
                if expected.is_none() {
                    expected = expected_type.as_deref();
                }
                current = target.as_str();
            }
        }
    }
}
