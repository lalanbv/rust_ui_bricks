//! 本機文字只在匯入階段排版。圖層與圖集共用同一份字庫，完成取樣即釋放。
use super::{Document, FontSource, Node, Result, usvg};
use std::collections::BTreeSet;

/// <summary>逐字核對實際字面，避免字庫空白或缺少中文字時只顯示圖案就回報成功。</summary>
pub(super) fn options(source: FontSource, doc: &Document<'_>) -> Result<usvg::Options<'static>> {
    let mut required = BTreeSet::new();
    for node in doc.descendants().filter(Node::is_text) {
        if node
            .parent_element()
            .is_some_and(|p| p.has_tag_name("text") || p.has_tag_name("tspan"))
        {
            required.extend(
                node.text()
                    .unwrap_or("")
                    .chars()
                    .filter(|c| !c.is_whitespace()),
            );
        }
    }
    let mut options = usvg::Options::default();
    let db = options.fontdb_mut();
    let mut total = 0usize;
    for (index, bytes) in (source.load)().into_iter().enumerate() {
        total = total.saturating_add(bytes.len());
        if index >= 4 || total > 128 * 1024 * 1024 {
            return Err("向量字型超過四份或合計 128 MiB".into());
        }
        db.load_font_data(bytes);
    }
    let family = db
        .faces()
        .find_map(|f| f.families.first().map(|(name, _)| name.clone()))
        .ok_or("沒有可用的本機字型，請指定 BRICKS_FONT 或將文字轉為輪廓")?;
    // 預設字體跟隨宿主提供的順序，原稿指定的已知字族與字重仍由排版器優先比對。
    for face in db.faces() {
        if required.is_empty() {
            break;
        }
        db.with_face_data(face.id, |bytes, index| {
            if let Ok(font) = ttf_parser::Face::parse(bytes, index) {
                required.retain(|c| font.glyph_index(*c).is_none());
            }
        });
    }
    if !required.is_empty() {
        return Err("本機字型缺少向量圖所需字形，請指定 BRICKS_FONT 或將文字轉為輪廓".into());
    }
    db.set_sans_serif_family(family.clone());
    db.set_serif_family(family.clone());
    options.font_family = family;
    Ok(options)
}
