//! Rust UI Bricks（鏽磚）原生向量編譯器。僅在建置時接觸來源 XML。
#![forbid(unsafe_code)]
mod css;
mod smil;
use proc_macro2::{Literal, TokenStream};
use quote::quote;
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg,
};
use roxmltree::{Document, Node};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::PathBuf};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// <summary>引入相對於套件根目錄的 SVG。額外的編譯期相依讓檔案變更能觸發重建。</summary>
#[proc_macro]
pub fn include_svg(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let file = syn::parse_macro_input!(input as syn::LitStr);
    match read(&file.value()) {
        Ok(model) => quote! {{
            const _: &[u8]=include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/",#file));
            use ::rust_ui_bricks::svg::{Asset,Layer,Track};
            #model
        }}
        .into(),
        Err(e) => syn::Error::new(file.span(), e.to_string())
            .to_compile_error()
            .into(),
    }
}

/// <summary>只接受大小可控的本地檔案，不載入外部圖片、樣式或字型。</summary>
fn read(file: &str) -> Result<TokenStream> {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").ok_or("無套件根目錄")?);
    let path = root.join(file);
    let meta = path.symlink_metadata()?;
    if !file.ends_with(".svg")
        || !meta.is_file()
        || meta.len() > 256 * 1024
        || std::path::Path::new(file).is_absolute()
    {
        return Err("請使用 256 KiB 內的本地 SVG".into());
    }
    compile(file, &std::fs::read_to_string(path)?)
}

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
    layers: Vec<TokenStream>,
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

    /// <summary>原生向量渲染在建置時執行。掃光與外框的交集採等距圖集，時間和透明度仍由連續軌道決定。</summary>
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
        let png = Literal::byte_string(&pixels.encode_png()?);
        self.layers
            .push(quote! {Layer{png:#png,tracks:&[#(#chain),*],side:#side,sweep:[#(#range),*]}});
        Ok(())
    }
}

/// <summary>將向量來源摘要、視野框和受限的動畫配方一併嵌入套件，執行期只讀。</summary>
fn compile(file: &str, xml: &str) -> Result<TokenStream> {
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
    let view: [f32; 4] = css::numbers(root.attribute("viewBox").ok_or("缺少 viewBox")?)?
        .try_into()
        .map_err(|_| "視野框需要四個數字")?;
    let [x, y, w, h] = view;
    if !(1.0..=4096.).contains(&w) || !(1.0..=4096.).contains(&h) {
        return Err("視野框超限".into());
    }
    let mut header = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{x} {y} {w} {h}">"#
    );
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
    for name in tracks.keys() {
        if !root
            .descendants()
            .any(|n| n.attribute("class") == Some(*name))
        {
            return Err(format!("找不到動畫目標 {name}").into());
        }
    }
    let factor = 256. / w.max(h);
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
    if scene.layers.is_empty() {
        return Err("空的向量資源".into());
    }
    let layers = scene.layers;
    let tracks = scene.tracks.values().map(css::Track::tokens);
    let mut digest = String::with_capacity(64);
    for byte in Sha256::digest(source.as_bytes()) {
        use std::fmt::Write;
        write!(digest, "{byte:02x}")?;
    }
    Ok(
        quote! {Asset{source:#file,sha256:#digest,view_box:[#(#view),*],layers:&[#(#layers),*],tracks:&[#(#tracks),*]}},
    )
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
            assert!(compile("test", &format!("<svg viewBox='0 0 16 16'>{element}</svg>")).is_err());
        }
        for v in ["0 0 NaN 1", "0 0 1 -1", "0 0 8000 1"] {
            assert!(compile("test", &format!("<svg viewBox='{v}'><circle r='1'/></svg>")).is_err());
        }
    }
    /// <summary>驗證獨立屬性插值、毫秒及非品牌圖示。</summary>
    #[test]
    fn independent_properties() -> Result<()> {
        let code = ".a { animation: move 800ms linear infinite; } @keyframes move { from { transform:translateX(0px);opacity:0; } 50% { opacity:1; } to { transform:translateX(5px);opacity:0; } }";
        let tracks = css::parse(code)?;
        assert_eq!(tracks["a"].movement.len(), 2);
        compile(
            "test",
            &format!(
                "<svg viewBox='0 0 20 20'><style>{code}</style><circle class='a' cx='5' cy='5' r='2'/></svg>"
            ),
        )?;
        Ok(())
    }
}
