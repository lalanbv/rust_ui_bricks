//! 將循環式 SVG 宣告動畫轉成同一份軌道資料，不需在應用內加入另一個播放器。
use super::{Result, css, number};
use roxmltree::{Document, Node};
use std::fmt::Write;

/// <summary>只允許連續、無延遲的線性序列。所有外來數字先正規化，再由共用編譯器核對界限。</summary>
fn animation(node: Node<'_, '_>, class: &str) -> Result<String> {
    if node.children().any(|child| child.is_element())
        || node.attributes().any(|a| {
            !matches!(
                a.name(),
                "attributeName"
                    | "type"
                    | "repeatCount"
                    | "dur"
                    | "values"
                    | "keyTimes"
                    | "calcMode"
                    | "from"
                    | "to"
                    | "begin"
            )
        })
        || node.attribute("repeatCount") != Some("indefinite")
        || node.attribute("calcMode").is_some_and(|v| v != "linear")
        || node
            .attribute("begin")
            .is_some_and(|v| !matches!(v, "0" | "0s" | "0ms"))
    {
        return Err("僅支援無延遲的線性無限循環".into());
    }
    let duration = node.attribute("dur").ok_or("未指定 dur")?;
    let seconds = if let Some(ms) = duration.strip_suffix("ms") {
        number(ms)? / 1000.
    } else {
        number(duration.strip_suffix('s').ok_or("時間單位無效")?)?
    };
    let values = match (
        node.attribute("values"),
        node.attribute("from"),
        node.attribute("to"),
    ) {
        (Some(list), None, None) => list.split(';').map(str::trim).collect::<Vec<_>>(),
        (None, Some(a), Some(b)) => vec![a, b],
        _ => return Err("請指定 values 或 from 和 to".into()),
    };
    if !(2..=64).contains(&values.len()) {
        return Err("動畫長度超限".into());
    }
    let times = if let Some(t) = node.attribute("keyTimes") {
        t.split(';').map(number).collect::<Result<Vec<_>>>()?
    } else {
        (0..values.len())
            .map(|n| n as f32 / (values.len() - 1) as f32)
            .collect()
    };
    if times.len() != values.len() || times.windows(2).any(|w| w[0] >= w[1]) {
        return Err("時間節點數量或順序不符".into());
    }
    let mut origin = None;
    let mut frames = String::new();
    for (v, t) in values.iter().zip(times) {
        let value = match (
            node.tag_name().name(),
            node.attribute("attributeName"),
            node.attribute("type"),
            css::numbers(v)?.as_slice(),
        ) {
            ("animate", Some("opacity"), None, [a]) => format!("opacity:{a}"),
            ("animateTransform", Some("transform"), Some("translate"), [x, y]) => {
                format!("transform:translate({x},{y})")
            }
            ("animateTransform", Some("transform"), Some("translate"), [x]) => {
                format!("transform:translateX({x})")
            }
            ("animateTransform", Some("transform"), Some("scale"), [s]) => {
                format!("transform:scale({s})")
            }
            ("animateTransform", Some("transform"), Some("rotate"), [angle, center @ ..]) => {
                let pivot = match center {
                    [] => [0., 0.],
                    [x, y] => [*x, *y],
                    _ => return Err("旋轉中心參數不符".into()),
                };
                if origin.replace(pivot).is_some_and(|o| o != pivot) {
                    return Err("只支援固定的旋轉中心".into());
                }
                format!("transform:rotate({angle}deg)")
            }
            _ => return Err("不支援的 SVG 宣告動畫".into()),
        };
        write!(frames, "{}% {{{value}}}", 100. * t)?;
    }
    let [x, y] = origin.unwrap_or_default();
    Ok(format!(
        ".{class} {{animation:{class} {seconds}s linear infinite;transform-origin:{x} {y};}} @keyframes {class} {{{frames}}}"
    ))
}

/// <summary>把每個動畫綁到直接父元素。由後往前套用互不重疊的範圍，原稿與摘要保持原樣。</summary>
pub fn normalize(doc: &Document<'_>, xml: &str) -> Result<Option<String>> {
    let mut changes = vec![];
    let mut rules = String::new();
    for node in doc
        .descendants()
        .filter(|v| matches!(v.tag_name().name(), "animate" | "animateTransform"))
    {
        let parent = node.parent_element().ok_or("找不到動畫圖形")?;
        if !matches!(
            parent.tag_name().name(),
            "g" | "path" | "rect" | "circle" | "ellipse" | "line" | "polygon" | "polyline"
        ) || parent.has_attribute("class")
            || parent.has_attribute("transform")
            || parent.ancestors().any(|n| n.has_tag_name("defs"))
            || parent
                .children()
                .filter(|n| matches!(n.tag_name().name(), "animate" | "animateTransform"))
                .count()
                != 1
            || changes.len() >= 32
        {
            return Err("每個圖形最多一條獨立動畫，複合變換請使用父群組".into());
        }
        let class = format!("bricksSmil{}", changes.len());
        let start = parent.range().start + 1 + parent.tag_name().name().len();
        if !xml.is_char_boundary(start) {
            return Err("圖形標籤異常".into());
        }
        rules.push_str(&animation(node, &class)?);
        changes.push((start..start, format!(" class=\"{class}\"")));
        changes.push((node.range(), String::new()));
    }
    if changes.is_empty() {
        return Ok(None);
    }
    if doc.descendants().any(|n| {
        n.has_tag_name("style")
            || n.attribute("class")
                .is_some_and(|s| s.starts_with("bricksSmil"))
    }) {
        return Err("同一檔案請選 CSS 或 SVG 宣告動畫".into());
    }
    let root = doc.root_element();
    let start = root.first_element_child().ok_or("缺少圖形")?.range().start;
    changes.push((start..start, format!("<style>{rules}</style>")));
    changes.sort_by_key(|(range, _)| range.start);
    let mut output = xml.to_owned();
    for (range, replacement) in changes.into_iter().rev() {
        output.replace_range(range, &replacement);
    }
    Ok(Some(output))
}
