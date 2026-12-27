//! Rust UI Bricks（鏽磚）原生向量編譯器。建置與執行期共享相同的來源驗證、取樣及軌道資料。
#![forbid(unsafe_code)]
mod css;
mod smil;
pub use css::Track;
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg,
};
use roxmltree::{Document, Node};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Read, path::Path};
pub const MAX_BYTES: usize = 256 * 1024;

/// <summary>只擁有已驗證的 CPU 圖層。不建立視窗紋理，亦不引用來源字串。</summary>
pub struct Prepared {
    pub view_box: [f32; 4],
    pub sha256: String,
    pub layers: Vec<Layer>,
    pub tracks: Vec<Track>,
}
/// <summary>預乘透明度的 RGBA 像素。掃光的取樣格和動畫索引皆由同一個編譯步驟產生。</summary>
pub struct Layer {
    pub pixels: Pixmap,
    pub tracks: Vec<usize>,
    pub side: u32,
    pub sweep: [f32; 2],
}
/// <summary>先檢查檔案類型，再限制實際讀入的位元組。檔案在檢查後變長也不會突破預算。</summary>
pub fn from_file(path: &Path, side: u32) -> std::result::Result<Prepared, String> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("svg"))
    {
        return Err("請選擇 SVG 檔案".into());
    }
    let meta = path.symlink_metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MAX_BYTES as u64 {
        return Err("請使用 256 KiB 內的一般本地 SVG 檔案".into());
    }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err("無法讀取一般檔案".into());
    }
    let mut data = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    decode(&data, side)
}
/// <summary>從記憶體讀取向量來源。長邊決定靜態圖的取樣品質，動態圖集另受整體像素上限約束。</summary>
pub fn decode(data: &[u8], side: u32) -> std::result::Result<Prepared, String> {
    if data.len() > MAX_BYTES || !(1..=2048).contains(&side) {
        return Err("SVG 需在 256 KiB 內，取樣長邊為 1 到 2048 像素".into());
    }
    let text = std::str::from_utf8(data).map_err(|_| "SVG 必須使用 UTF-8")?;
    compile(text, side).map_err(|e| e.to_string())
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// <summary>拒絕非有限數與超大座標，確保每一條軌道可插值。</summary>
fn number(v: &str) -> Result<f32> {
    let n = v.trim().parse::<f32>()?;
    if !n.is_finite() || n.abs() > 65536. {
        return Err("非有限數或座標超限".into());
    }
    Ok(n)
}

/// <summary>採用封閉元素集並禁止外部引用。解析器預設也拒絕文件類型定義。</summary>
fn validate(doc: &Document<'_>) -> Result<()> {
    for node in doc.descendants().filter(Node::is_element) {
        if node.ancestors().count() > 32
            || !matches!(
                node.tag_name().name(),
                "svg"
                    | "style"
                    | "title"
                    | "desc"
                    | "g"
                    | "defs"
                    | "linearGradient"
                    | "radialGradient"
                    | "stop"
                    | "path"
                    | "rect"
                    | "circle"
                    | "ellipse"
                    | "polygon"
                    | "polyline"
                    | "line"
                    | "clipPath"
                    | "filter"
                    | "feDropShadow"
                    | "feGaussianBlur"
            )
        {
            return Err(format!("不支援的 SVG 元素或巢狀深度 {}", node.tag_name().name()).into());
        }
        if (node.has_tag_name("style") || node.has_tag_name("defs"))
            && node.parent_element() != Some(doc.root_element())
        {
            return Err("樣式與定義必須位於根圖形下".into());
        }
        if node.has_tag_name("style") && node.children().filter(|c| c.is_text()).count() != 1 {
            return Err("動畫樣式必須為單一文字區段".into());
        }
        if let Some(v) = node.attribute("stdDeviation") {
            let blur = css::numbers(v)?;
            if !(1..=2).contains(&blur.len()) || blur.iter().any(|v| !(0.0..=64.0).contains(v)) {
                return Err("模糊範圍超出限制".into());
            }
        }
        for a in node.attributes() {
            let v = a.value().to_ascii_lowercase();
            if a.name().to_ascii_lowercase().starts_with("on")
                || matches!(a.name(), "href" | "style" | "src")
                || v.contains("://")
                || v.contains("data:")
                || v.contains("javascript:")
                || (v.contains("url")
                    && !(v.starts_with("url(#") && v.ends_with(')') && v.matches('(').count() == 1))
            {
                return Err(format!("不安全的向量屬性 {}", a.name()).into());
            }
        }
    }
    Ok(())
}

/// <summary>建立獨立的繪製層。相鄰且共用相同軌道的路徑會合併，只在動畫邊界分層。</summary>
struct Scene<'a> {
    xml: &'a str,
    header: String,
    tracks: BTreeMap<&'a str, css::Track>,
    size: [u32; 2],
    layers: Vec<Layer>,
    area: u64,
}
impl Scene<'_> {
    /// <summary>靜態圖形保留完整子樹。動態父群組保留在子層的軌道鏈，先套用最內層。</summary>
    fn visit(
        &mut self,
        node: Node<'_, '_>,
        chain: &[usize],
        prefix: &str,
        suffix: &str,
        clip: bool,
    ) -> Result<()> {
        let mut shapes = String::new();
        for child in node.children().filter(Node::is_element) {
            let kind = child.tag_name().name();
            if matches!(kind, "style" | "defs" | "title" | "desc") {
                continue;
            }
            let raw = &self.xml[child.range()];
            let active = child.descendants().any(|n| {
                n.attribute("class")
                    .is_some_and(|k| self.tracks.contains_key(k))
            });
            if !active {
                shapes.push_str(raw);
                continue;
            }
            self.push(&shapes, chain, prefix, suffix, None)?;
            shapes.clear();
            let mut path = chain.to_vec();
            let track = child
                .attribute("class")
                .and_then(|name| self.tracks.keys().position(|k| *k == name));
            if let Some(id) = track {
                path.push(id);
            }
            if path.len() > 8 {
                return Err("動畫巢狀超限".into());
            }
            if kind == "g" {
                if child.has_attribute("transform") {
                    return Err("動態群組請直接使用關鍵幀變換".into());
                }
                let group = raw.split_once('>').ok_or("無效的群組")?.0;
                self.visit(
                    child,
                    &path,
                    &format!("{prefix}{group}>"),
                    &format!("</g>{suffix}"),
                    clip || child.has_attribute("clip-path"),
                )?;
            } else {
                let mut source = raw.to_owned();
                // CSS transform 優先於 SVG 的同名呈現屬性。裁剪遮罩仍在父層原座標中。
                if let Some(a) = child.attribute_node("transform") {
                    let offset = child.range().start;
                    source.replace_range(a.range().start - offset..a.range().end - offset, "");
                }
                let sweep = if clip {
                    Some(track.ok_or("缺少裁剪軌道")?)
                } else {
                    None
                };
                self.push(&source, &path, prefix, suffix, sweep)?;
            }
        }
        self.push(&shapes, chain, prefix, suffix, None)
    }

    /// <summary>原生向量渲染在載入時執行。掃光與外框的交集採等距圖集，時間和透明度仍由連續軌道決定。</summary>
    fn push(
        &mut self,
        raw: &str,
        chain: &[usize],
        prefix: &str,
        suffix: &str,
        sweep: Option<usize>,
    ) -> Result<()> {
        if raw.is_empty() {
            return Ok(());
        }
        let [w, h] = self.size;
        let mut range = [0f32; 2];
        let side = if let Some(id) = sweep {
            let track = self.tracks.values().nth(id).ok_or("無效軌道")?;
            for (_, [x, y, s, r]) in &track.movement {
                if *y != 0. || *s != 1. || *r != 0. {
                    return Err("裁剪中的動畫只接受水平掃光".into());
                }
                range = [range[0].min(*x), range[1].max(*x)];
            }
            if range[0] == range[1] {
                return Err("缺少水平位移".into());
            }
            7u32
        } else {
            1
        };
        if w * side > 2048 || h * side > 2048 {
            return Err("圖集長邊超出 2048 像素，請降低取樣尺寸".into());
        }
        self.area += u64::from(w * h * side * side);
        if self.layers.len() >= 32 || self.area > 8_388_608 {
            return Err("向量圖層或紋理預算超限".into());
        }
        let mut pixels = Pixmap::new(w * side, h * side).ok_or("紋理大小錯誤")?;
        for i in 0..side * side {
            let amount =
                range[0] + (range[1] - range[0]) * i as f32 / (side * side - 1).max(1) as f32;
            let xml = format!(
                "{}{prefix}<g transform=\"translate({amount},0)\">{raw}</g>{suffix}</svg>",
                self.header
            );
            let tree = usvg::Tree::from_str(&xml, &usvg::Options::default())?;
            let mut tile = Pixmap::new(w, h).ok_or("分層大小錯誤")?;
            let scale = Transform::from_scale(
                w as f32 / tree.size().width(),
                h as f32 / tree.size().height(),
            );
            resvg::render(&tree, scale, &mut tile.as_mut());
            for (y, row) in tile.pixels().chunks_exact(w as usize).enumerate() {
                let base = (((i / side * h + y as u32) * side + i % side) * w) as usize;
                pixels.pixels_mut()[base..base + w as usize].copy_from_slice(row);
            }
        }
        self.layers.push(Layer {
            pixels,
            tracks: chain.to_vec(),
            side,
            sweep: range,
        });
        Ok(())
    }
}

/// <summary>將向量來源摘要、視野框和受限的動畫配方封裝成唯讀資料。</summary>
fn compile(xml: &str, side: u32) -> Result<Prepared> {
    let doc = Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            nodes_limit: 4096,
            ..Default::default()
        },
    )?;
    let source = xml;
    let converted = smil::normalize(&doc, xml)?;
    let xml = converted.as_deref().unwrap_or(source);
    let normalized;
    let doc = if converted.is_some() {
        normalized = Document::parse_with_options(
            xml,
            roxmltree::ParsingOptions {
                nodes_limit: 4096,
                ..Default::default()
            },
        )?;
        &normalized
    } else {
        &doc
    };
    validate(doc)?;
    let root = doc.root_element();
    if !root.has_tag_name("svg") {
        return Err("缺少 SVG 根元素".into());
    }
    // 無視野框的固定尺寸圖示依寬高建立座標系。不能依賴外部視窗的百分比長度。
    let view: [f32; 4] = if let Some(value) = root.attribute("viewBox") {
        css::numbers(value)?
            .try_into()
            .map_err(|_| "視野框需要四個數字")?
    } else {
        let dimension = |name: &str| -> Result<f32> {
            let value = root
                .attribute(name)
                .ok_or("缺少 viewBox 或固定寬高")?
                .trim();
            number(value.strip_suffix("px").unwrap_or(value))
        };
        [0., 0., dimension("width")?, dimension("height")?]
    };
    let [x, y, w, h] = view;
    if !(1.0..=4096.).contains(&w) || !(1.0..=4096.).contains(&h) {
        return Err("視野框超限".into());
    }
    let mut header = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{x} {y} {w} {h}">"#
    );
    // 保留根層樣式繼承。直接取回原屬性的 XML 範圍，避免將已解除跳脫的引號拼進標籤。
    header.pop();
    for a in root.attributes().filter(|a| {
        a.namespace().is_none()
            && matches!(
                a.name(),
                "fill"
                    | "fill-rule"
                    | "fill-opacity"
                    | "stroke"
                    | "stroke-width"
                    | "stroke-opacity"
                    | "stroke-linecap"
                    | "stroke-linejoin"
                    | "stroke-dasharray"
                    | "stroke-dashoffset"
                    | "stroke-miterlimit"
                    | "color"
                    | "opacity"
                    | "transform"
                    | "shape-rendering"
                    | "clip-rule"
            )
    }) {
        header.push(' ');
        header.push_str(&xml[a.range()]);
    }
    header.push('>');
    let mut style = None;
    for node in root.children().filter(Node::is_element) {
        if node.has_tag_name("defs") {
            header.push_str(&xml[node.range()]);
        }
        if node.has_tag_name("style") && style.replace(node.text().unwrap_or("")).is_some() {
            return Err("重複的樣式表".into());
        }
    }
    let tracks = css::parse(style.unwrap_or(""))?;
    if root.has_attribute("transform") && !tracks.is_empty() {
        return Err("動態圖形不支援根層變換".into());
    }
    for name in tracks.keys() {
        if !root.descendants().any(|n| {
            n.attribute("class") == Some(*name)
                && n != root
                && !n.ancestors().any(|a| a.has_tag_name("defs"))
        }) {
            return Err(format!("找不到動畫目標 {name}").into());
        }
    }
    let factor = side as f32 / w.max(h);
    let size = [
        (w * factor).round().max(1.) as u32,
        (h * factor).round().max(1.) as u32,
    ];
    let mut scene = Scene {
        xml,
        header,
        tracks,
        size,
        layers: vec![],
        area: 0,
    };
    scene.visit(root, &[], "", "", false)?;
    if scene.layers.is_empty()
        || !scene
            .layers
            .iter()
            .any(|l| l.pixels.pixels().iter().any(|p| p.alpha() != 0))
    {
        return Err("空的向量資源".into());
    }
    let layers = scene.layers;
    let tracks = scene.tracks.into_values().collect();
    let mut digest = String::with_capacity(64);
    for byte in Sha256::digest(source.as_bytes()) {
        use std::fmt::Write;
        write!(digest, "{byte:02x}")?;
    }
    Ok(Prepared {
        sha256: digest,
        view_box: view,
        layers,
        tracks,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    /// <summary>執行內容、外部依賴、失控尺寸及不支援的動畫皆須明確回報。</summary>
    #[test]
    fn reject_invalid() {
        for element in [
            "<script/>",
            "<image href='file:///abc'/>",
            "<g onclick='run()'/>",
            "<use/>",
            "<animate/>",
            "<style>.a { animation: missing 0s linear infinite; }</style>",
            "<rect fill='url(http://example.com)'/>",
        ] {
            assert!(compile(&format!("<svg viewBox='0 0 16 16'>{element}</svg>"), 256).is_err());
        }
        for v in ["0 0 NaN 1", "0 0 1 -1", "0 0 8000 1"] {
            assert!(compile(&format!("<svg viewBox='{v}'><circle r='1'/></svg>"), 256).is_err());
        }
    }
    /// <summary>來源可能來自拖曳或記憶體。針對檔案預算、座標、繼承與無效圖層逐一核對。</summary>
    #[test]
    fn imported_geometry() -> Result<()> {
        let xml = br##"<svg width="40px" height="20" fill="none" stroke="#00ff00" stroke-width="2"><rect x="4" y="4" width="32" height="12"/></svg>"##;
        let art = decode(xml, 80)?;
        let pixels = &art.layers[0].pixels;
        assert_eq!([pixels.width(), pixels.height()], [80, 40]);
        assert_eq!(pixels.pixel(40, 20).map(|p| p.alpha()), Some(0));
        assert_eq!(pixels.pixel(8, 10).map(|p| p.green()), Some(255));
        for edge in [0, 2049, u32::MAX] {
            assert!(decode(xml, edge).is_err());
        }
        assert!(decode(&vec![b' '; MAX_BYTES + 1], 16).is_err());
        assert!(decode(&[0xff], 16).is_err());
        for body in [
            "<g><style>rect{fill:red}</style></g>",
            "<rect width='0'/>",
            "<defs><filter id='b'><feGaussianBlur stdDeviation='1e10'/></filter></defs><circle r='3'/>",
            "<g><animate attributeName='opacity' from='0' to='1' dur='0s' repeatCount='indefinite'/></g>",
        ] {
            assert!(
                decode(
                    format!("<svg viewBox='0 0 20 20'>{body}</svg>").as_bytes(),
                    64
                )
                .is_err()
            );
        }
        Ok(())
    }

    /// <summary>驗證獨立屬性插值、毫秒及非品牌圖示。</summary>
    #[test]
    fn independent_properties() -> Result<()> {
        let code = ".a { animation: move 800ms linear infinite; } @keyframes move { from { transform:translateX(0px);opacity:0; } 50% { opacity:1; } to { transform:translateX(5px);opacity:0; } }";
        let tracks = css::parse(code)?;
        assert_eq!(tracks["a"].movement.len(), 2);
        compile(
            &format!(
                "<svg viewBox='0 0 20 20'><style>{code}</style><circle class='a' cx='5' cy='5' r='2'/></svg>"
            ),
            256,
        )?;
        Ok(())
    }
}
